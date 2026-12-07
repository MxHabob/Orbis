/**
 * Effective Context Store — Centralized Context-Aware state for the unified Desktop App.
 *
 * Implements:
 * 1. Active Academic Context (Academic Year + Period)
 * 2. Active Effective Scope (Org / Branch / Class / Teacher Assignment)
 * 3. Permission & Role Checking
 */

import { authStore } from "./auth.svelte";
import { academicContext } from "./academic-context.svelte";
import { sessionLifecycle } from "$lib/core/session/session-lifecycle";
import { getConnectionScope } from "$lib/api";
import type {
  UserDto,
  OrgUnitDto,
  EffectiveContextDto,
  LinkedDependentDto,
} from "$lib/api/types";

export type ScopeLevel = "organization" | "branch" | "section" | "self";

export interface ScopeFilter {
  orgId: string;
  orgUnitId?: string | null;
  sectionId?: string | null;
  periodId?: string | null;
}

class EffectiveContextStore {
  // ── State ───────────────────────────────────────────────────
  activeOrgUnitId = $state<string | null>(null);
  activeSectionId = $state<string | null>(
    typeof localStorage !== "undefined"
      ? localStorage.getItem("orbis_active_section_id") ||
          localStorage.getItem("orbis_active_class_id") ||
          null
      : null,
  );
  effectiveRole = $state<string>("student");
  roles = $state<string[]>([]);
  dependents = $state<LinkedDependentDto[]>([]);
  selectedDependentId = $state<string | null>(
    typeof localStorage !== "undefined"
      ? localStorage.getItem("orbis_selected_dependent_id") || null
      : null,
  );
  userPermissions = $state<Set<string>>(new Set());
  permissionsLoaded = $state<boolean>(false);

  // ── Derived ─────────────────────────────────────────────────
  currentUser = $derived<UserDto | null>(authStore.user);
  currentOrgId = $derived<string>(authStore.orgId);
  currentPeriodId = $derived<string>(academicContext.effectivePeriodId);
  currentYearId = $derived<string>(academicContext.currentYear?.id || "");
  isAdmin = $derived<boolean>(
    this.hasPermission("*") ||
      this.effectiveRole === "super_admin" ||
      this.effectiveRole === "org_admin",
  );

  selectedDependent = $derived<LinkedDependentDto | null>(
    this.dependents.find((d) => d.student_id === this.selectedDependentId) ||
      this.dependents[0] ||
      null,
  );

  /** Computes the active scope level */
  scopeLevel = $derived.by<ScopeLevel>(() => {
    if (this.activeSectionId) return "section";
    if (this.activeOrgUnitId) return "branch";
    return "organization";
  });

  /** Returns full filter parameters for queries based on effective scope */
  effectiveScopeFilter = $derived.by<ScopeFilter>(() => ({
    orgId: this.currentOrgId,
    orgUnitId: this.activeOrgUnitId,
    sectionId: this.activeSectionId,
    periodId: this.currentPeriodId || null,
  }));

  // ── Methods ─────────────────────────────────────────────────
  setEffectiveContext(ctx?: EffectiveContextDto | null) {
    if (!ctx) return;
    sessionLifecycle.bindSession(authStore.userId, this.currentOrgId, {
      onOrgSwitch: () => {
        academicContext.reset();
      },
    });
    const branchKey = this.branchPreferenceKey();
    this.activeOrgUnitId =
      branchKey && typeof localStorage !== "undefined"
        ? localStorage.getItem(branchKey)
        : null;
    if (ctx.effective_role) {
      this.effectiveRole = ctx.effective_role;
    }
    if (ctx.roles) {
      this.roles = ctx.roles;
    }
    if (ctx.permissions) {
      this.setPermissions(ctx.permissions);
    }
    if (ctx.dependents) {
      this.dependents = ctx.dependents;
      if (
        !this.selectedDependentId &&
        ctx.dependents.length > 0 &&
        ctx.dependents[0]?.student_id
      ) {
        this.setSelectedDependent(ctx.dependents[0].student_id);
      }
    }
    if (ctx.active_period_id) {
      academicContext.selectedPeriodId = ctx.active_period_id;
    }
  }

  setSelectedDependent(dependentId: string | null) {
    this.selectedDependentId = dependentId;
    if (dependentId) {
      localStorage.setItem("orbis_selected_dependent_id", dependentId);
    } else {
      localStorage.removeItem("orbis_selected_dependent_id");
    }
  }

  setOrgUnit(unitId: string | null) {
    this.activeOrgUnitId = unitId;
    const key = this.branchPreferenceKey();
    if (!key) return;
    if (unitId) {
      localStorage.setItem(key, unitId);
    } else {
      localStorage.removeItem(key);
    }
  }

  private branchPreferenceKey(): string | null {
    if (!authStore.orgId || !authStore.userId) return null;
    return `orbis_dashboard_unit:${JSON.stringify([getConnectionScope(), authStore.orgId, authStore.userId])}`;
  }

  setSection(sectionId: string | null) {
    this.activeSectionId = sectionId;
    if (sectionId) {
      localStorage.setItem("orbis_active_section_id", sectionId);
    } else {
      localStorage.removeItem("orbis_active_section_id");
    }
    localStorage.removeItem("orbis_active_class_id");
  }

  setPermissions(perms: string[]) {
    this.userPermissions = new Set(perms);
    this.permissionsLoaded = true;
  }

  /** Checks if the user has a specific permission */
  hasPermission(permission: string): boolean {
    if (this.userPermissions.has("*")) {
      return true;
    }
    return this.userPermissions.has(permission);
  }

  /** Checks if the user has at least one of the specified permissions */
  hasAnyPermission(...permissions: string[]): boolean {
    if (permissions.length === 0) return true;
    if (this.userPermissions.has("*")) {
      return true;
    }
    for (const perm of permissions) {
      if (this.userPermissions.has(perm)) {
        return true;
      }
    }
    return false;
  }

  /** Checks if the user has all of the specified permissions */
  hasAllPermissions(...permissions: string[]): boolean {
    if (this.userPermissions.has("*")) {
      return true;
    }
    for (const perm of permissions) {
      if (!this.userPermissions.has(perm)) {
        return false;
      }
    }
    return true;
  }

  /** Check if a resource belongs to the current effective scope */
  matchesScope(resource: {
    orgId?: string;
    orgUnitId?: string | null;
    sectionId?: string | null;
  }): boolean {
    if (resource.orgId && resource.orgId !== this.currentOrgId) {
      return false;
    }
    if (
      this.activeOrgUnitId &&
      resource.orgUnitId &&
      resource.orgUnitId !== this.activeOrgUnitId
    ) {
      return false;
    }
    if (
      this.activeSectionId &&
      resource.sectionId &&
      resource.sectionId !== this.activeSectionId
    ) {
      return false;
    }
    return true;
  }

  reset() {
    this.activeOrgUnitId = null;
    this.activeSectionId = null;
    this.effectiveRole = "student";
    this.roles = [];
    this.dependents = [];
    this.selectedDependentId = null;
    this.userPermissions = new Set();
    localStorage.removeItem("orbis_active_section_id");
    localStorage.removeItem("orbis_active_class_id");
    localStorage.removeItem("orbis_selected_dependent_id");
  }
}

export const effectiveContext = new EffectiveContextStore();
