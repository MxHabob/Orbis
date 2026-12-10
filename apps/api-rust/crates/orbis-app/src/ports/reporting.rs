//! Reporting ports — trait contracts for the reporting system.
//!
//! These are the Application-layer ports (hexagonal architecture).
//! Infrastructure adapters implement these traits.

use async_trait::async_trait;
use orbis_domain::entities::report::*;
use orbis_domain::errors::DomainError;
use std::collections::HashMap;
use uuid::Uuid;

// ═══════════════════════════════════════════════════════════════
// REPOSITORY PORTS
// ═══════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ReportRepairSummary {
    pub inserted_codes: Vec<String>,
    pub repaired_codes: Vec<String>,
    pub already_healthy_count: usize,
}

#[async_trait]
pub trait ReportDefinitionRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ReportDefinition>, DomainError>;
    async fn find_by_code(
        &self,
        org_id: Uuid,
        code: &str,
    ) -> Result<Option<ReportDefinition>, DomainError>;
    async fn list_by_org(
        &self,
        org_id: Uuid,
        domain: Option<&str>,
        category: Option<&str>,
    ) -> Result<Vec<ReportDefinition>, DomainError>;
    async fn save(&self, definition: &ReportDefinition) -> Result<(), DomainError>;
    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;

    /// Idempotently provision the master report catalog for a new organization.
    /// Implementations should insert all system report definitions where they don't already exist.
    async fn provision_catalog(&self, org_id: Uuid) -> Result<u32, DomainError>;

    /// Repair missing, inactive, or drifted system report definitions from the master catalog.
    async fn repair_catalog(
        &self,
        _org_id: Uuid,
        _report_code: Option<&str>,
    ) -> Result<ReportRepairSummary, DomainError> {
        Ok(ReportRepairSummary::default())
    }
}

#[async_trait]
pub trait ReportTemplateRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ReportTemplate>, DomainError>;
    async fn list_by_org(
        &self,
        org_id: Uuid,
        status: Option<&str>,
        document_type: Option<&str>,
        entity_type: Option<&str>,
    ) -> Result<Vec<ReportTemplate>, DomainError>;
    async fn set_default(&self, org_id: Uuid, template_id: Uuid) -> Result<(), DomainError>;
    async fn save(&self, template: &ReportTemplate) -> Result<(), DomainError>;
    async fn update_status(
        &self,
        id: Uuid,
        status: &TemplateStatus,
        published_by: Option<Uuid>,
    ) -> Result<(), DomainError>;
    async fn soft_delete(&self, id: Uuid) -> Result<(), DomainError>;

    // Version management
    async fn save_version(&self, version: &ReportTemplateVersion) -> Result<(), DomainError>;
    async fn find_versions(
        &self,
        template_id: Uuid,
    ) -> Result<Vec<ReportTemplateVersion>, DomainError>;
    async fn find_version(
        &self,
        template_id: Uuid,
        version: i32,
    ) -> Result<Option<ReportTemplateVersion>, DomainError>;

    // Binding management
    async fn find_binding(
        &self,
        definition_id: Uuid,
        locale: &str,
        format: &OutputFormat,
    ) -> Result<Option<ReportTemplateBinding>, DomainError>;
    async fn save_binding(&self, binding: &ReportTemplateBinding) -> Result<(), DomainError>;
    async fn find_bindings_by_definition(
        &self,
        definition_id: Uuid,
    ) -> Result<Vec<ReportTemplateBinding>, DomainError>;

    /// Idempotently provision master visual document templates for a new organization.
    /// Implementations should insert all system templates where they don't already exist.
    async fn provision_system_templates(
        &self,
        org_id: Uuid,
        admin_id: Uuid,
    ) -> Result<u32, DomainError>;
}

#[async_trait]
pub trait ReportJobRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ReportJob>, DomainError>;
    async fn save(&self, job: &ReportJob) -> Result<(), DomainError>;
    async fn update_status(
        &self,
        job_id: Uuid,
        status: &JobStatus,
        output_path: Option<String>,
        output_size: Option<i64>,
        error: Option<String>,
    ) -> Result<(), DomainError>;
    async fn list_by_org(&self, org_id: Uuid, limit: u32) -> Result<Vec<ReportJob>, DomainError>;
    async fn list_pending(&self, limit: u32) -> Result<Vec<ReportJob>, DomainError>;
    /// Fail stale processing reports after a worker/process interruption.
    /// Active workers remain protected by their heartbeat lease.
    async fn fail_stale_processing_before(
        &self,
        cutoff: chrono::DateTime<chrono::Utc>,
    ) -> Result<u32, DomainError>;
    async fn heartbeat(&self, job_id: Uuid) -> Result<(), DomainError>;
    async fn find_expired_completed_before(
        &self,
        cutoff: chrono::DateTime<chrono::Utc>,
        limit: u32,
    ) -> Result<Vec<(Uuid, String)>, DomainError>;
}

// ═══════════════════════════════════════════════════════════════
// DATA PROVIDER PORT
// ═══════════════════════════════════════════════════════════════

/// Trait for fetching report data. Each domain area (finance, academic, etc.)
/// provides its own implementation. Resolved by `data_provider_key` in the
/// report definition, NOT by a central match statement.
#[async_trait]
pub trait ReportDataProvider: Send + Sync {
    /// The unique key this provider handles (e.g., "finance.fee_collection").
    fn provider_key(&self) -> &str;

    /// Whether this provider can produce the semantics promised by a definition.
    /// Providers with a generic fallback should narrow this to their supported codes.
    fn supports_report_code(&self, _report_code: &str) -> bool {
        true
    }

    /// Resolve the actual print contexts from the same provider used for tabular reports.
    async fn fetch_documents(
        &self,
        _ctx: &crate::context::RequestContext,
        scope: &ResolvedScope,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<Vec<PrintDocumentData>, DomainError> {
        let dataset = self
            .fetch_data(scope.org_id, org_context, parameters, locale)
            .await?;
        Ok(project_report_documents(dataset, locale))
    }

    /// Fetch data and return a fully populated ReportDataset.
    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError>;
}

pub fn project_report_documents(
    dataset: ReportDataset,
    locale: &ReportLocale,
) -> Vec<PrintDocumentData> {
    let title = if locale.is_rtl() {
        dataset.report_name_ar
    } else {
        dataset.report_name
    };
    dataset
        .rows
        .into_iter()
        .map(|row| {
            let mut context = row.as_object().cloned().unwrap_or_default();
            context.insert("row".into(), row);
            PrintDocumentData {
                folder: String::new(),
                filename_stem: dataset.report_code.clone(),
                title: title.clone(),
                subtitle: String::new(),
                headers: Vec::new(),
                rows: Vec::new(),
                context_data: context.into(),
            }
        })
        .collect()
}

// ═══════════════════════════════════════════════════════════════
// DOCUMENT RENDERER PORT
// ═══════════════════════════════════════════════════════════════

/// Trait for rendering a ReportDataset into a specific output format.
/// Each output format has its own adapter. Resolved by OutputFormat,
/// NOT by a central match in the domain/application layer.
#[async_trait]
pub trait DocumentRenderer: Send + Sync {
    /// Which output format this renderer handles.
    fn supported_format(&self) -> OutputFormat;

    /// Render the dataset, optionally using a template document.
    async fn render(
        &self,
        dataset: &ReportDataset,
        locale: &ReportLocale,
        template: Option<&ReportTemplate>,
        master_template: Option<&ReportTemplate>,
    ) -> Result<ExportResult, DomainError>;
}

// ═══════════════════════════════════════════════════════════════
// JOB EXECUTOR PORT
// ═══════════════════════════════════════════════════════════════

/// Port for async job execution. The initial adapter uses `tokio::spawn`,
/// but the contract allows swapping in a proper job queue.
#[async_trait]
pub trait ReportJobExecutor: Send + Sync {
    /// Submit a job for async execution. Returns immediately.
    async fn submit(&self, job_id: Uuid) -> Result<(), DomainError>;
}

// ═══════════════════════════════════════════════════════════════
// PROVIDER/RENDERER REGISTRIES
// ═══════════════════════════════════════════════════════════════

/// Registry for resolving data providers by key.
/// Extensible: new providers are registered without modifying existing code.
pub trait DataProviderRegistry: Send + Sync {
    fn get_provider(&self, key: &str) -> Option<&dyn ReportDataProvider>;
    fn register_provider(&mut self, provider: Box<dyn ReportDataProvider>);
    fn list_provider_keys(&self) -> Vec<&str>;
}

/// Registry for resolving document renderers by output format.
/// Extensible: new renderers are registered without modifying existing code.
pub trait RendererRegistry: Send + Sync {
    fn get_renderer(&self, format: &OutputFormat) -> Option<&dyn DocumentRenderer>;
    fn register_renderer(&mut self, renderer: Box<dyn DocumentRenderer>);
}

// ═══════════════════════════════════════════════════════════════
// UNIFIED EXTRACTION SCOPE & BATCH EXECUTION PORTS
// ═══════════════════════════════════════════════════════════════

/// Tenant- and branch-isolated resolved extraction scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedScope {
    pub org_id: Uuid,
    pub org_unit_path_prefix: Option<String>,
    pub scope: orbis_domain::entities::report::ExtractionScope,
    pub section_ids: Vec<Uuid>,
    pub student_ids: Vec<Uuid>,
}

/// Resolves an `ExtractionScope` into concrete tenant/branch-scoped entity IDs
/// while enforcing tenant and organizational-unit isolation.
#[async_trait]
pub trait ScopeResolverPort: Send + Sync {
    async fn resolve_scope(
        &self,
        ctx: &crate::context::RequestContext,
        scope: &orbis_domain::entities::report::ExtractionScope,
    ) -> Result<ResolvedScope, DomainError>;
}
