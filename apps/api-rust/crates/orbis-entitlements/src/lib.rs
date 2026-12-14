//! Orbis Module Registry & Feature Entitlements.
//!
//! Provides compile-time module descriptors and runtime per-organization
//! feature entitlement evaluation without coupling `orbis-domain` to optional modules.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;
use uuid::Uuid;

/// Canonical identifiers for Orbis core and optional modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModuleId {
    /// Mandatory ERP kernel (students, finance, academic, attendance, exams, HR, IAM).
    Core,
    /// Automated rules & background workflow engine.
    Autopilot,
    /// Native integrated LMS (courses, lessons, assignments, quizzes).
    Learning,
    /// Live virtual classrooms & WebRTC sidecar integration.
    Live,
}

impl ModuleId {
    /// Stable string key used in databases, API payloads, and route guards.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Autopilot => "autopilot",
            Self::Learning => "learning",
            Self::Live => "live",
        }
    }

    /// Whether this module is mandatory for every organization.
    pub const fn is_mandatory(self) -> bool {
        matches!(self, Self::Core)
    }
}

/// Metadata describing a registered module compiled into the binary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleDescriptor {
    pub id: ModuleId,
    pub display_name: &'static str,
    pub route_prefix: &'static str,
    pub mandatory: bool,
}

/// Per-organization module entitlement state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationEntitlements {
    pub organization_id: Uuid,
    pub enabled_modules: BTreeSet<ModuleId>,
    pub metadata: BTreeMap<ModuleId, serde_json::Value>,
}

impl OrganizationEntitlements {
    /// Create a baseline entitlement set containing only mandatory modules.
    pub fn core_only(organization_id: Uuid) -> Self {
        let mut enabled_modules = BTreeSet::new();
        enabled_modules.insert(ModuleId::Core);
        Self {
            organization_id,
            enabled_modules,
            metadata: BTreeMap::new(),
        }
    }

    /// Enable an optional module for this organization.
    pub fn enable(&mut self, module: ModuleId) {
        self.enabled_modules.insert(module);
    }

    /// Disable an optional module (mandatory modules cannot be disabled).
    pub fn disable(&mut self, module: ModuleId) -> Result<(), EntitlementError> {
        if module.is_mandatory() {
            return Err(EntitlementError::CannotDisableMandatory(module));
        }
        self.enabled_modules.remove(&module);
        Ok(())
    }

    /// Check if a module is enabled for this organization.
    pub fn is_enabled(&self, module: ModuleId) -> bool {
        module.is_mandatory() || self.enabled_modules.contains(&module)
    }
}

/// Registry of modules compiled into the current binary via Cargo features.
#[derive(Debug, Default, Clone)]
pub struct ModuleRegistry {
    modules: BTreeMap<ModuleId, ModuleDescriptor>,
}

impl ModuleRegistry {
    /// Create an empty registry and register the mandatory `Core` module.
    pub fn new() -> Self {
        let mut registry = Self::default();
        registry.register(ModuleDescriptor {
            id: ModuleId::Core,
            display_name: "Orbis Core",
            route_prefix: "/api/v1",
            mandatory: true,
        });
        registry
    }

    /// Register a compiled module descriptor.
    pub fn register(&mut self, descriptor: ModuleDescriptor) {
        self.modules.insert(descriptor.id, descriptor);
    }

    /// Check if a module is compiled into this binary.
    pub fn is_compiled(&self, module: ModuleId) -> bool {
        self.modules.contains_key(&module)
    }

    /// Return all compiled module descriptors.
    pub fn list(&self) -> Vec<&ModuleDescriptor> {
        self.modules.values().collect()
    }

    /// Verify that a module is both compiled into the binary and enabled for the organization.
    pub fn check_access(
        &self,
        entitlements: &OrganizationEntitlements,
        module: ModuleId,
    ) -> Result<(), EntitlementError> {
        if !self.is_compiled(module) {
            return Err(EntitlementError::ModuleNotCompiled(module));
        }
        if !entitlements.is_enabled(module) {
            return Err(EntitlementError::ModuleDisabledForOrganization {
                organization_id: entitlements.organization_id,
                module,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum EntitlementError {
    #[error("mandatory module '{0:?}' cannot be disabled")]
    CannotDisableMandatory(ModuleId),
    #[error("module '{0:?}' is not compiled in this build")]
    ModuleNotCompiled(ModuleId),
    #[error("module '{module:?}' is not enabled for organization {organization_id}")]
    ModuleDisabledForOrganization {
        organization_id: Uuid,
        module: ModuleId,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_is_always_enabled_and_cannot_be_disabled() {
        let org_id = Uuid::new_v4();
        let mut ent = OrganizationEntitlements::core_only(org_id);
        assert!(ent.is_enabled(ModuleId::Core));
        assert!(!ent.is_enabled(ModuleId::Learning));
        assert!(matches!(
            ent.disable(ModuleId::Core),
            Err(EntitlementError::CannotDisableMandatory(ModuleId::Core))
        ));
    }

    #[test]
    fn registry_enforces_compile_and_tenant_gates() {
        let org_id = Uuid::new_v4();
        let mut registry = ModuleRegistry::new();
        let mut ent = OrganizationEntitlements::core_only(org_id);

        assert!(matches!(
            registry.check_access(&ent, ModuleId::Learning),
            Err(EntitlementError::ModuleNotCompiled(ModuleId::Learning))
        ));

        registry.register(ModuleDescriptor {
            id: ModuleId::Learning,
            display_name: "Orbis Learning",
            route_prefix: "/api/v1/learning",
            mandatory: false,
        });

        assert!(matches!(
            registry.check_access(&ent, ModuleId::Learning),
            Err(EntitlementError::ModuleDisabledForOrganization { .. })
        ));

        ent.enable(ModuleId::Learning);
        assert!(registry.check_access(&ent, ModuleId::Learning).is_ok());
    }
}
