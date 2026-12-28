use chrono::Utc;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::{Mutex, Semaphore, oneshot};
use uuid::Uuid;

use crate::context::{ActionSource, RequestContext};
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::reporting::{
    DataProviderRegistry, RendererRegistry, ReportDefinitionRepository, ReportJobRepository,
    ReportTemplateRepository,
};
use crate::ports::repositories::AuditEventRepository;
use orbis_domain::entities::audit::AuditEvent;
use orbis_domain::entities::report::{
    ExportResult, JobStatus, OrgReportContext, OutputFormat, ParamType, ParamValue, ParameterDef,
    ReportDataset, ReportDefinition, ReportJob, ReportLocale, ReportTemplate,
    ReportTemplateVersion, TemplateStatus,
};
use orbis_domain::errors::DomainError;
use orbis_domain::iam::actor::Actor;
use orbis_domain::iam::permission::Permission;

const REPORT_PROVIDER_ROW_LIMIT: usize = 5_000;

enum ReportExecutionOutcome<T> {
    Cancelled,
    Finished(Result<T, DomainError>),
}

async fn await_report_execution<T>(
    cancel_rx: oneshot::Receiver<()>,
    execution: impl std::future::Future<Output = Result<T, DomainError>>,
) -> ReportExecutionOutcome<T> {
    tokio::select! {
        biased;
        _ = cancel_rx => ReportExecutionOutcome::Cancelled,
        result = execution => ReportExecutionOutcome::Finished(result),
    }
}

async fn store_report_file(
    directory: &Path,
    file_path: &Path,
    data: &[u8],
) -> Result<(), DomainError> {
    if data.len() > 50 * 1024 * 1024 {
        return Err(DomainError::Internal(
            "Report exceeds the 50 MiB output limit".into(),
        ));
    }

    let staging_path = file_path.with_extension(format!(
        "{}.part",
        file_path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
    ));
    let storage_result = async {
        tokio::fs::create_dir_all(directory)
            .await
            .map_err(|error| DomainError::Internal(format!("Report storage failed: {error}")))?;
        #[cfg(unix)]
        tokio::fs::set_permissions(
            directory,
            std::os::unix::fs::PermissionsExt::from_mode(0o700),
        )
        .await
        .map_err(|error| DomainError::Internal(format!("Report storage failed: {error}")))?;
        tokio::fs::write(&staging_path, data)
            .await
            .map_err(|error| DomainError::Internal(format!("Report storage failed: {error}")))?;
        tokio::fs::rename(&staging_path, file_path)
            .await
            .map_err(|error| DomainError::Internal(format!("Report storage failed: {error}")))?;
        Ok::<_, DomainError>(())
    }
    .await;

    if let Err(error) = storage_result {
        if let Err(cleanup_error) = tokio::fs::remove_file(&staging_path).await {
            if cleanup_error.kind() != std::io::ErrorKind::NotFound {
                tracing::error!(path = %staging_path.display(), error = %cleanup_error, "Unable to remove incomplete report output");
            }
        }
        return Err(error);
    }
    Ok(())
}

async fn remove_report_file(file_path: &Path) -> Result<(), DomainError> {
    let extension = file_path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    let staging_path = file_path.with_extension(format!("{extension}.part"));
    for path in [file_path, staging_path.as_path()] {
        match tokio::fs::remove_file(path).await {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(DomainError::Internal(format!(
                    "Report file cleanup failed: {error}"
                )));
            }
        }
    }
    Ok(())
}

/// Port for resolving organization branding context.
#[async_trait::async_trait]
pub trait OrgContextResolver: Send + Sync {
    async fn resolve(&self, org_id: Uuid) -> Result<OrgReportContext, DomainError>;
}

#[derive(Debug, Clone)]
pub struct GenerateReportInput {
    pub report_code: String,
    pub parameters: HashMap<String, ParamValue>,
    pub output_format: OutputFormat,
    pub locale: ReportLocale,
    pub title: Option<String>,
    pub selected_columns: Option<Vec<String>>,
    pub template_id: Option<Uuid>,
}

#[derive(Clone)]
pub struct ReportService {
    pub definition_repo: Arc<dyn ReportDefinitionRepository>,
    pub template_repo: Arc<dyn ReportTemplateRepository>,
    pub job_repo: Arc<dyn ReportJobRepository>,
    pub audit_event_repo: Arc<dyn AuditEventRepository>,
    pub provider_registry: Arc<dyn DataProviderRegistry>,
    pub renderer_registry: Arc<dyn RendererRegistry>,
    pub org_context_resolver: Arc<dyn OrgContextResolver>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
    active_report_jobs: Arc<Mutex<HashMap<Uuid, oneshot::Sender<()>>>>,
    report_worker_slots: Arc<Semaphore>,
}

impl ReportService {
    pub fn new(
        definition_repo: Arc<dyn ReportDefinitionRepository>,
        template_repo: Arc<dyn ReportTemplateRepository>,
        job_repo: Arc<dyn ReportJobRepository>,
        audit_event_repo: Arc<dyn AuditEventRepository>,
        provider_registry: Arc<dyn DataProviderRegistry>,
        renderer_registry: Arc<dyn RendererRegistry>,
        org_context_resolver: Arc<dyn OrgContextResolver>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            definition_repo,
            template_repo,
            job_repo,
            audit_event_repo,
            provider_registry,
            renderer_registry,
            org_context_resolver,
            permission_checker,
            active_report_jobs: Arc::new(Mutex::new(HashMap::new())),
            report_worker_slots: Arc::new(Semaphore::new(4)),
        }
    }

    /// List active report definitions for the tenant organization
    pub async fn list_reports(
        &self,
        ctx: &RequestContext,
        domain: Option<&str>,
        category: Option<&str>,
    ) -> Result<Vec<ReportDefinition>, DomainError> {
        let definitions = self
            .definition_repo
            .list_by_org(ctx.tenant_id, domain, category)
            .await?;

        let active: Vec<ReportDefinition> = definitions
            .into_iter()
            .filter(|definition| {
                definition.is_active
                    && self
                        .provider_registry
                        .get_provider(&definition.data_provider_key)
                        .is_some_and(|provider| provider.supports_report_code(&definition.code))
            })
            .collect();

        Ok(active)
    }

    /// Diagnose report definitions in the organization for inactive or unsupported provider entries
    pub async fn diagnose_report_definitions(
        &self,
        org_id: Uuid,
        report_code: Option<&str>,
    ) -> Result<Vec<serde_json::Value>, DomainError> {
        let target = report_code.map(str::trim).filter(|s| !s.is_empty());
        let defs = self.definition_repo.list_by_org(org_id, None, None).await?;
        let mut issues = Vec::new();
        let mut found_target = false;

        for def in defs {
            if let Some(code) = target {
                if def.code != code {
                    continue;
                }
                found_target = true;
            }
            if !def.is_active {
                issues.push(serde_json::json!({
                    "code": def.code,
                    "name": def.name,
                    "name_ar": def.name_ar,
                    "issue": "inactive",
                    "data_provider_key": def.data_provider_key,
                    "is_system": def.is_system
                }));
                continue;
            }
            let supported = self
                .provider_registry
                .get_provider(&def.data_provider_key)
                .is_some_and(|p| p.supports_report_code(&def.code));
            if !supported {
                issues.push(serde_json::json!({
                    "code": def.code,
                    "name": def.name,
                    "name_ar": def.name_ar,
                    "issue": "unsupported_provider",
                    "data_provider_key": def.data_provider_key,
                    "is_system": def.is_system
                }));
            }
        }

        if let Some(code) = target {
            if !found_target {
                issues.push(serde_json::json!({
                    "code": code,
                    "issue": "missing",
                    "is_system": true
                }));
            }
        }

        Ok(issues)
    }

    /// Repair missing, inactive, or drifted system report definitions from the master catalog
    pub async fn repair_report_definitions(
        &self,
        ctx: &RequestContext,
        report_code: Option<&str>,
    ) -> Result<crate::ports::reporting::ReportRepairSummary, DomainError> {
        let target = report_code.map(str::trim).filter(|s| !s.is_empty());
        self.definition_repo
            .repair_catalog(ctx.tenant_id, target)
            .await
    }

    /// Get report definition by code
    pub async fn get_report_by_code(
        &self,
        org_id: Uuid,
        code: &str,
    ) -> Result<Option<ReportDefinition>, DomainError> {
        let definition = self.definition_repo.find_by_code(org_id, code).await?;
        Ok(definition.filter(|definition| {
            self.provider_registry
                .get_provider(&definition.data_provider_key)
                .is_some_and(|provider| provider.supports_report_code(&definition.code))
        }))
    }

    pub async fn inspect_report_source(
        &self,
        ctx: &RequestContext,
        report_code: &str,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<(ReportDefinition, ReportDataset, Vec<ReportTemplate>), DomainError> {
        let definition = self
            .definition_repo
            .find_by_code(ctx.tenant_id, report_code)
            .await?
            .ok_or_else(|| DomainError::NotFound("Report definition not found".into()))?;
        if !definition.is_active {
            return Err(DomainError::Validation(
                "Report definition is inactive".into(),
            ));
        }
        if !self
            .provider_registry
            .get_provider(&definition.data_provider_key)
            .is_some_and(|provider| provider.supports_report_code(&definition.code))
        {
            return Err(DomainError::Validation(
                "No report provider supports this report definition".into(),
            ));
        }
        validate_parameters(parameters, &definition.parameters)?;

        let dataset = self
            .fetch_report_dataset(ctx, &definition, parameters, locale)
            .await?;
        let templates = self
            .template_repo
            .list_by_org(ctx.tenant_id, Some("published"), None, None)
            .await?
            .into_iter()
            .filter(|template| template.deleted_at.is_none())
            .collect();

        Ok((definition, dataset, templates))
    }

    /// Generate report pipeline
    pub async fn generate_report(
        &self,
        ctx: &RequestContext,
        input: GenerateReportInput,
    ) -> Result<(ReportJob, ExportResult), DomainError> {
        self.generate_report_with_job_id(ctx, input, Uuid::new_v4(), false)
            .await
    }

    pub async fn create_pending_job(
        &self,
        ctx: &RequestContext,
        input: &GenerateReportInput,
        job_id: Uuid,
    ) -> Result<ReportJob, DomainError> {
        let definition = self
            .definition_repo
            .find_by_code(ctx.tenant_id, &input.report_code)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "Report definition not found: {}",
                    input.report_code
                ))
            })?;
        if !definition.is_active {
            return Err(DomainError::Validation(
                "Report definition is inactive".into(),
            ));
        }
        if !definition.supported_formats.contains(&input.output_format) {
            return Err(DomainError::Validation(format!(
                "Output format '{}' is not supported for report '{}'",
                input.output_format, input.report_code
            )));
        }
        validate_parameters(&input.parameters, &definition.parameters)?;
        let mut template = self
            .resolve_report_template(ctx, &definition, &input)
            .await?;
        if let Some(tpl) = template.as_mut() {
            apply_paper_overrides(tpl, &input.parameters);
        }

        let job = ReportJob {
            id: job_id,
            org_id: ctx.tenant_id,
            report_definition_id: definition.id,
            template_id: template.map(|template| template.id),
            requested_by: ctx.actor.id().unwrap_or_default(),
            report_code: input.report_code.clone(),
            parameters: serde_json::to_value(&input.parameters)
                .map_err(|error| DomainError::Internal(error.to_string()))?,
            title: input.title.clone(),
            selected_columns: input.selected_columns.clone(),
            output_format: input.output_format.clone(),
            locale: input.locale.clone(),
            status: JobStatus::Pending,
            output_path: None,
            output_size_bytes: None,
            error_message: None,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
        };
        self.job_repo.save(&job).await?;
        Ok(job)
    }

    pub async fn enqueue_report(
        &self,
        ctx: &RequestContext,
        input: GenerateReportInput,
    ) -> Result<ReportJob, DomainError> {
        let worker_slot = self
            .report_worker_slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| {
                DomainError::Validation("Report worker is busy; try again shortly".into())
            })?;
        let job = self.create_pending_job(ctx, &input, Uuid::new_v4()).await?;
        self.spawn_report_worker(ctx, input, job.id, worker_slot)
            .await?;
        Ok(job)
    }

    /// Resume durable report requests after process restart. Requeueing uses a
    /// heartbeat lease, so another live server instance will keep ownership.
    pub async fn recover_pending_jobs(&self) -> Result<u32, DomainError> {
        let cutoff = Utc::now() - chrono::Duration::minutes(2);
        let failed_stale = self.job_repo.fail_stale_processing_before(cutoff).await?;
        if failed_stale > 0 {
            tracing::warn!(
                failed_stale,
                "Failed stale report jobs after worker heartbeat expiration"
            );
        }

        let mut recovered = 0u32;
        loop {
            let pending = self.job_repo.list_pending(100).await?;
            if pending.is_empty() {
                break;
            }
            let batch_size = pending.len();
            for job in pending {
                let actor = if job.requested_by.is_nil() {
                    Actor::Autopilot
                } else {
                    Actor::User(job.requested_by)
                };
                let source = if job.requested_by.is_nil() {
                    ActionSource::Autopilot
                } else {
                    ActionSource::System
                };
                let ctx = RequestContext {
                    tenant_id: job.org_id,
                    actor,
                    request_id: format!("report-recovery:{}", job.id),
                    source,
                    org_unit_path: None,
                };

                if let Err(error) = self.authorize_recovered_job(&ctx, &job).await {
                    self.job_repo
                        .update_status(
                            job.id,
                            &JobStatus::Failed,
                            None,
                            None,
                            Some(format!("Report request was not resumed: {error}")),
                        )
                        .await?;
                    continue;
                }
                let parameters = match serde_json::from_value::<HashMap<String, ParamValue>>(
                    job.parameters.clone(),
                ) {
                    Ok(parameters) => parameters,
                    Err(error) => {
                        self.job_repo
                            .update_status(
                                job.id,
                                &JobStatus::Failed,
                                None,
                                None,
                                Some(format!("Saved report parameters are invalid: {error}")),
                            )
                            .await?;
                        continue;
                    }
                };
                let input = GenerateReportInput {
                    report_code: job.report_code.clone(),
                    parameters,
                    output_format: job.output_format.clone(),
                    locale: job.locale.clone(),
                    title: job.title.clone(),
                    selected_columns: job.selected_columns.clone(),
                    template_id: job.template_id,
                };
                let worker_slot = self
                    .report_worker_slots
                    .clone()
                    .acquire_owned()
                    .await
                    .map_err(|_| DomainError::Internal("Report worker pool is closed".into()))?;
                self.spawn_report_worker(&ctx, input, job.id, worker_slot)
                    .await?;
                recovered += 1;
            }
            if batch_size < 100 {
                break;
            }
        }
        Ok(recovered)
    }

    async fn authorize_recovered_job(
        &self,
        ctx: &RequestContext,
        job: &ReportJob,
    ) -> Result<(), DomainError> {
        if let Some(user_id) = ctx.actor.id() {
            if self
                .permission_checker
                .get_org_unit_scope(user_id, ctx.tenant_id)
                .await?
                .is_some()
            {
                return Err(DomainError::Unauthorized(
                    "Report export is unavailable for users restricted to organizational units"
                        .into(),
                ));
            }
        }
        self.permission_checker
            .check(ctx, Permission::ExportData)
            .await?;
        let definition = self
            .definition_repo
            .find_by_code(ctx.tenant_id, &job.report_code)
            .await?
            .ok_or_else(|| DomainError::NotFound("Report definition no longer exists".into()))?;
        if matches!(
            definition.domain,
            orbis_domain::entities::report::ReportDomain::Finance
        ) {
            self.permission_checker
                .check(ctx, Permission::FinanceRead)
                .await?;
        }
        Ok(())
    }

    async fn spawn_report_worker(
        &self,
        worker_ctx: &RequestContext,
        input: GenerateReportInput,
        job_id: Uuid,
        worker_slot: tokio::sync::OwnedSemaphorePermit,
    ) -> Result<(), DomainError> {
        let mut active = self.active_report_jobs.lock().await;
        if active.contains_key(&job_id) {
            return Ok(());
        }
        // Claim the persisted pending job before starting work. Recovery can run
        // on more than one server instance, so this compare-and-set is the
        // ownership boundary that prevents two workers from generating it.
        match self
            .job_repo
            .update_status(job_id, &JobStatus::Processing, None, None, None)
            .await
        {
            Ok(()) => {}
            Err(DomainError::ConcurrencyConflict(_)) => return Ok(()),
            Err(error) => return Err(error),
        }
        let service = self.clone();
        let worker_ctx = worker_ctx.clone();
        let output_extension = input.output_format.extension().to_string();
        let (cancel_tx, cancel_rx) = oneshot::channel();
        active.insert(job_id, cancel_tx);
        drop(active);

        tokio::spawn(async move {
            let _worker_slot = worker_slot;
            let heartbeat_service = service.clone();
            let heartbeat = tokio::spawn(async move {
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
                interval.tick().await;
                loop {
                    interval.tick().await;
                    if let Err(error) = heartbeat_service.job_repo.heartbeat(job_id).await {
                        tracing::debug!(report_id = %job_id, error = %error, "Report heartbeat stopped");
                        break;
                    }
                }
            });
            let execution = async {
                let export = service
                    .generate_report_for_job(&worker_ctx, input, job_id)
                    .await?;
                let temp_dir = std::env::temp_dir()
                    .join("orbis_reports")
                    .join(worker_ctx.tenant_id.to_string());
                let file_path = temp_dir.join(format!("{job_id}.{output_extension}"));
                let storage_result = async {
                    store_report_file(&temp_dir, &file_path, &export.data).await?;
                    service
                        .job_repo
                        .update_status(
                            job_id,
                            &JobStatus::Completed,
                            Some(file_path.to_string_lossy().into_owned()),
                            Some(export.data.len() as i64),
                            None,
                        )
                        .await
                }
                .await;
                if let Err(error) = storage_result {
                    if let Err(cleanup_error) = remove_report_file(&file_path).await {
                        tracing::error!(report_id = %job_id, error = %cleanup_error, "Unable to remove incomplete report output");
                    }
                    return Err(error);
                }
                Ok::<_, DomainError>(file_path)
            };

            let outcome = await_report_execution(cancel_rx, execution).await;
            heartbeat.abort();
            match outcome {
                ReportExecutionOutcome::Cancelled => {
                    let file_path = std::env::temp_dir()
                        .join("orbis_reports")
                        .join(worker_ctx.tenant_id.to_string())
                        .join(format!("{job_id}.{output_extension}"));
                    if let Err(error) = remove_report_file(&file_path).await {
                        tracing::error!(report_id = %job_id, error = %error, "Unable to remove cancelled report output");
                    }
                    if let Err(error) = service
                        .job_repo
                        .update_status(job_id, &JobStatus::Cancelled, None, None, None)
                        .await
                    {
                        tracing::error!(report_id = %job_id, error = %error, "Unable to persist report cancellation");
                    }
                }
                ReportExecutionOutcome::Finished(result) => match result {
                    Ok(_) => {}
                    Err(error) => {
                        if let Err(update_error) = service
                            .job_repo
                            .update_status(
                                job_id,
                                &JobStatus::Failed,
                                None,
                                None,
                                Some(error.to_string()),
                            )
                            .await
                        {
                            tracing::error!(report_id = %job_id, error = %update_error, "Unable to persist report failure");
                        }
                    }
                },
            }
            service.active_report_jobs.lock().await.remove(&job_id);
        });
        Ok(())
    }

    pub async fn cancel_report(&self, job_id: Uuid) -> Result<bool, DomainError> {
        let cancel = self.active_report_jobs.lock().await.remove(&job_id);
        match cancel {
            Some(cancel) => cancel.send(()).map(|()| true).map_err(|_| {
                DomainError::Internal("Report worker stopped before cancellation".into())
            }),
            None => Ok(false),
        }
    }

    pub async fn cleanup_expired_reports(&self) -> Result<usize, DomainError> {
        let cutoff = Utc::now() - chrono::Duration::hours(24);
        let mut removed = 0;
        loop {
            let expired = self
                .job_repo
                .find_expired_completed_before(cutoff, 100)
                .await?;
            if expired.is_empty() {
                break;
            }
            let batch_size = expired.len();
            for (job_id, file_path) in expired {
                match tokio::fs::remove_file(&file_path).await {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        return Err(DomainError::Internal(format!(
                            "Expired report cleanup failed for {job_id}: {error}"
                        )));
                    }
                }
                self.job_repo
                    .update_status(
                        job_id,
                        &JobStatus::Expired,
                        None,
                        None,
                        Some("Report download has expired".into()),
                    )
                    .await?;
                removed += 1;
            }
            if batch_size < 100 {
                break;
            }
        }
        Ok(removed)
    }

    pub async fn generate_report_for_job(
        &self,
        ctx: &RequestContext,
        input: GenerateReportInput,
        job_id: Uuid,
    ) -> Result<ExportResult, DomainError> {
        let (_, export) = self
            .generate_report_with_job_id(ctx, input, job_id, true)
            .await?;
        Ok(export)
    }

    async fn generate_report_with_job_id(
        &self,
        ctx: &RequestContext,
        input: GenerateReportInput,
        job_id: Uuid,
        defer_completion: bool,
    ) -> Result<(ReportJob, ExportResult), DomainError> {
        // 1. Look up definition
        let definition = self
            .definition_repo
            .find_by_code(ctx.tenant_id, &input.report_code)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "Report definition not found: {}",
                    input.report_code
                ))
            })?;

        if !definition.is_active {
            return Err(DomainError::Validation(
                "Report definition is inactive".into(),
            ));
        }

        // 2. Check output format is supported
        if !definition.supported_formats.contains(&input.output_format) {
            return Err(DomainError::Validation(format!(
                "Output format '{}' is not supported for report '{}'",
                input.output_format, input.report_code
            )));
        }

        // 3. Validate parameters against schema
        validate_parameters(&input.parameters, &definition.parameters)?;

        // 4. Create job record
        let mut job = ReportJob {
            id: job_id,
            org_id: ctx.tenant_id,
            report_definition_id: definition.id,
            template_id: None,
            requested_by: ctx.actor.id().unwrap_or_default(),
            report_code: input.report_code.clone(),
            parameters: serde_json::to_value(&input.parameters).unwrap_or_default(),
            title: input.title.clone(),
            selected_columns: input.selected_columns.clone(),
            output_format: input.output_format.clone(),
            locale: input.locale.clone(),
            status: JobStatus::Pending,
            output_path: None,
            output_size_bytes: None,
            error_message: None,
            created_at: Utc::now(),
            started_at: Some(Utc::now()),
            completed_at: None,
        };
        // 5. Synchronous jobs start directly in Processing; deferred jobs were already claimed atomically.
        job.status = JobStatus::Processing;
        if !defer_completion {
            self.job_repo.save(&job).await?;
        }

        let start_time = Utc::now();

        // 6. Fetch data and apply only server-validated report fields.
        let mut dataset = match self
            .fetch_report_dataset(ctx, &definition, &input.parameters, &input.locale)
            .await
        {
            Ok(dataset) => dataset,
            Err(error) => {
                self.job_repo
                    .update_status(
                        job.id,
                        &JobStatus::Failed,
                        None,
                        None,
                        Some(format!("Data provider failed: {error}")),
                    )
                    .await?;
                return Err(error);
            }
        };
        if let Some(title) = input
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            dataset.report_name = title.to_string();
            dataset.report_name_ar = title.to_string();
        }
        if let Some(columns) = input.selected_columns.as_deref() {
            select_report_columns(&mut dataset, columns)?;
        }

        let (template, master_template) = self.print_templates(ctx, &definition, &input).await?;
        job.template_id = template.as_ref().map(|template| template.id);

        // 9. Render output.
        let renderer = self
            .renderer_registry
            .get_renderer(&input.output_format)
            .ok_or_else(|| {
                DomainError::Internal(format!(
                    "No renderer registered for format: {}",
                    input.output_format
                ))
            })?;

        let export_result = match renderer
            .render(
                &dataset,
                &input.locale,
                template.as_ref(),
                master_template.as_ref(),
            )
            .await
        {
            Ok(res) => res,
            Err(e) => {
                let err_msg = format!("Renderer failed: {}", e);
                self.job_repo
                    .update_status(
                        job.id,
                        &JobStatus::Failed,
                        None,
                        None,
                        Some(err_msg.clone()),
                    )
                    .await?;
                job.status = JobStatus::Failed;
                job.error_message = Some(err_msg);
                return Err(e);
            }
        };

        // 10. Mark job completed
        let duration_ms = (Utc::now() - start_time).num_milliseconds();
        let size_bytes = export_result.data.len() as i64;

        if !defer_completion {
            job.status = JobStatus::Completed;
            job.output_path = Some(export_result.filename.clone());
            job.output_size_bytes = Some(size_bytes);
            job.completed_at = Some(Utc::now());

            self.job_repo
                .update_status(
                    job.id,
                    &JobStatus::Completed,
                    Some(export_result.filename.clone()),
                    Some(size_bytes),
                    None,
                )
                .await?;
        }

        // 11. Audit log
        let audit = AuditEvent {
            id: Uuid::new_v4(),
            org_id: ctx.tenant_id,
            actor_id: ctx.actor.id(),
            actor_type: if ctx.actor.id().is_some() {
                "user"
            } else {
                "system"
            }
            .into(),
            action: "report.generated".into(),
            entity_type: "report_job".into(),
            entity_id: job.id,
            org_unit_id: None,
            request_id: None,
            source: "reports".into(),
            changes: None,
            metadata: Some(serde_json::json!({
                "report_code": input.report_code,
                "format": input.output_format.to_string(),
                "record_count": dataset.rows.len(),
                "duration_ms": duration_ms,
            })),
            created_at: Utc::now(),
        };
        self.audit_event_repo.save(&audit).await?;

        Ok((job, export_result))
    }

    // Archive members share one authorized dataset across formats. Never persist
    // the individual files as independently downloadable jobs.
    pub async fn render_exam_archive_member(
        &self,
        ctx: &RequestContext,
        input: GenerateReportInput,
        excel: bool,
    ) -> Result<Vec<ExportResult>, DomainError> {
        if !input.report_code.starts_with("rep.exam.")
            || input.template_id.is_some()
            || input.selected_columns.is_some()
        {
            return Err(DomainError::Validation(
                "Invalid exam archive member".into(),
            ));
        }
        let definition = self
            .definition_repo
            .find_by_code(ctx.tenant_id, &input.report_code)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!("Missing report {}", input.report_code))
            })?;
        if !definition.is_active
            || !definition.supported_formats.contains(&OutputFormat::Pdf)
            || (excel && !definition.supported_formats.contains(&OutputFormat::Xlsx))
        {
            return Err(DomainError::Validation(format!(
                "Unavailable exam report: {}",
                input.report_code
            )));
        }
        validate_parameters(&input.parameters, &definition.parameters)?;
        let dataset = self
            .fetch_report_dataset(ctx, &definition, &input.parameters, &input.locale)
            .await?;
        if dataset.rows.is_empty() {
            return Ok(Vec::new());
        }
        let (template, master) = self.print_templates(ctx, &definition, &input).await?;
        let mut files = Vec::with_capacity(2);
        for format in [OutputFormat::Pdf, OutputFormat::Xlsx] {
            if format == OutputFormat::Xlsx && !excel {
                continue;
            }
            let renderer = self
                .renderer_registry
                .get_renderer(&format)
                .ok_or_else(|| DomainError::Internal(format!("Missing {format} renderer")))?;
            let file = renderer
                .render(&dataset, &input.locale, template.as_ref(), master.as_ref())
                .await?;
            files.push(file);
        }
        Ok(files)
    }

    async fn print_templates(
        &self,
        ctx: &RequestContext,
        definition: &ReportDefinition,
        input: &GenerateReportInput,
    ) -> Result<(Option<ReportTemplate>, Option<ReportTemplate>), DomainError> {
        // 8. Resolve the explicitly selected or report-bound published template.
        let mut template = self.resolve_report_template(ctx, definition, input).await?;
        if let Some(tpl) = template.as_mut() {
            apply_paper_overrides(tpl, &input.parameters);
        }
        let master_template = if let Some(master_id) = template
            .as_ref()
            .and_then(|template| template.master_template_id)
        {
            let master = self
                .template_repo
                .find_by_id(master_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Master template not found".into()))?;
            ensure_published_template(&master, ctx.tenant_id)?;
            Some(master)
        } else {
            None
        };
        Ok((template, master_template))
    }

    async fn fetch_report_dataset(
        &self,
        ctx: &RequestContext,
        definition: &ReportDefinition,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        let org_context = self.org_context_resolver.resolve(ctx.tenant_id).await?;
        let provider = self
            .provider_registry
            .get_provider(&definition.data_provider_key)
            .ok_or_else(|| {
                DomainError::Internal(format!(
                    "Data provider not registered: {}",
                    definition.data_provider_key
                ))
            })?;
        if !provider.supports_report_code(&definition.code) {
            return Err(DomainError::Validation(
                "No report provider supports this report definition".into(),
            ));
        }
        let mut dataset = provider
            .fetch_data(ctx.tenant_id, &org_context, parameters, locale)
            .await?;
        if dataset.rows.len() >= REPORT_PROVIDER_ROW_LIMIT {
            return Err(DomainError::Validation(format!(
                "Report reached the {}-row provider limit; narrow the filters to avoid an incomplete export",
                REPORT_PROVIDER_ROW_LIMIT
            )));
        }
        // Provider keys select implementations; the definition owns the public identity.
        // This keeps exported files and audit metadata aligned with the requested report.
        dataset.report_code = definition.code.clone();
        dataset.report_name = definition.name.clone();
        dataset.report_name_ar = definition.name_ar.clone();
        Ok(dataset)
    }

    async fn resolve_report_template(
        &self,
        ctx: &RequestContext,
        definition: &ReportDefinition,
        input: &GenerateReportInput,
    ) -> Result<Option<ReportTemplate>, DomainError> {
        let mut template = if let Some(template_id) = input.template_id {
            Some(
                self.template_repo
                    .find_by_id(template_id)
                    .await?
                    .ok_or_else(|| DomainError::NotFound("Report template not found".into()))?,
            )
        } else if let Some(binding) = self
            .template_repo
            .find_binding(
                definition.id,
                input.locale.primary_lang(),
                &input.output_format,
            )
            .await?
        {
            self.template_repo.find_by_id(binding.template_id).await?
        } else {
            None
        };

        if template.is_none() && input.output_format == OutputFormat::Pdf {
            let published_report_templates = self
                .template_repo
                .list_by_org(ctx.tenant_id, Some("published"), None, None)
                .await?;
            template = select_default_report_template(
                published_report_templates,
                ctx.tenant_id,
                input.locale.primary_lang(),
                &definition.code,
            );
        }

        if let Some(template) = &template {
            ensure_published_template(template, ctx.tenant_id)?;
            if !orbis_domain::entities::report::is_report_template_document_type(
                &template.document_type,
            ) {
                return Err(DomainError::Validation(
                    "Selected template is not a report template".into(),
                ));
            }
            if input.output_format == OutputFormat::Html
                && serde_json::from_str::<serde_json::Value>(&template.document_json).is_ok()
            {
                return Err(DomainError::Validation(
                    "A DocForge template cannot be used for HTML output".into(),
                ));
            }
        }
        Ok(template)
    }

    /// List templates for organization
    pub async fn list_templates(&self, org_id: Uuid) -> Result<Vec<ReportTemplate>, DomainError> {
        self.template_repo
            .list_by_org(org_id, None, None, None)
            .await
    }

    /// Save or update report template
    pub async fn save_template(&self, template: &ReportTemplate) -> Result<(), DomainError> {
        self.template_repo.save(template).await
    }

    /// Get template by ID
    pub async fn get_template(&self, id: Uuid) -> Result<Option<ReportTemplate>, DomainError> {
        self.template_repo.find_by_id(id).await
    }

    pub async fn set_default_template(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<ReportTemplate, DomainError> {
        let template = self
            .template_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Template not found".into()))?;

        if template.org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Template belongs to another organization".into(),
            ));
        }
        if template.status != TemplateStatus::Published {
            return Err(DomainError::Validation(
                "Only published templates can be set as default".into(),
            ));
        }

        self.template_repo.set_default(ctx.tenant_id, id).await?;
        self.template_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Template not found".into()))
    }

    /// Delete (soft delete) a template
    pub async fn delete_template(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let template = self
            .template_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Template not found".into()))?;

        if template.org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Template belongs to another organization".into(),
            ));
        }

        self.template_repo.soft_delete(id).await
    }

    /// Publish a template
    pub async fn publish_template(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<ReportTemplate, DomainError> {
        let mut template = self
            .template_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Template not found".into()))?;

        if template.org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Template belongs to another organization".into(),
            ));
        }

        let existing_versions = self.template_repo.find_versions(template.id).await?;
        let latest = existing_versions.iter().max_by_key(|v| v.version);

        let needs_snapshot = match latest {
            None => true,
            Some(prev) => {
                prev.document_json != template.document_json
                    || prev.page_size.as_deref() != Some(template.page_size.as_str())
                    || prev.orientation.as_deref() != Some(template.orientation.as_str())
                    || prev.margins_json.as_deref() != Some(template.margins_json.as_str())
            }
        };

        if let Some(prev) = latest {
            if needs_snapshot {
                template.version = prev.version.max(template.version) + 1;
            }
        }

        template.status = TemplateStatus::Published;
        template.published_version = Some(template.version);
        template.published_at = Some(Utc::now());
        template.published_by = ctx.actor.id();
        template.updated_at = Utc::now();

        self.template_repo.save(&template).await?;
        if needs_snapshot
            || self
                .template_repo
                .find_version(template.id, template.version)
                .await?
                .is_none()
        {
            let version_snapshot = ReportTemplateVersion {
                id: Uuid::new_v4(),
                template_id: template.id,
                version: template.version,
                document_json: template.document_json.clone(),
                page_size: Some(template.page_size.clone()),
                page_width_mm: template.page_width_mm,
                page_height_mm: template.page_height_mm,
                orientation: Some(template.orientation.clone()),
                margins_json: Some(template.margins_json.clone()),
                change_summary: Some(format!("Published v{}", template.version)),
                created_by: ctx.actor.id().unwrap_or(template.created_by),
                created_at: Utc::now(),
            };
            self.template_repo.save_version(&version_snapshot).await?;
        }
        Ok(template)
    }

    /// Archive a template
    pub async fn archive_template(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<ReportTemplate, DomainError> {
        let mut template = self
            .template_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Template not found".into()))?;

        if template.org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Template belongs to another organization".into(),
            ));
        }

        template.status = TemplateStatus::Archived;
        template.updated_at = Utc::now();

        self.template_repo.save(&template).await?;
        Ok(template)
    }

    /// Revert template to a previous version
    pub async fn revert_template_version(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        version: i32,
    ) -> Result<ReportTemplate, DomainError> {
        let mut template = self
            .template_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Template not found".into()))?;

        if template.org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Template belongs to another organization".into(),
            ));
        }

        let ver = self
            .template_repo
            .find_version(id, version)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Version {} not found", version)))?;

        template.document_json = ver.document_json;
        if let Some(ps) = ver.page_size {
            template.page_size = ps;
        }
        if let Some(ori) = ver.orientation {
            template.orientation = ori;
        }
        if let Some(mar) = ver.margins_json {
            template.margins_json = mar;
        }
        template.version += 1;
        template.updated_at = Utc::now();

        self.template_repo.save(&template).await?;
        Ok(template)
    }
}

fn ensure_published_template(
    template: &ReportTemplate,
    tenant_id: Uuid,
) -> Result<(), DomainError> {
    if template.org_id != tenant_id
        || template.status != TemplateStatus::Published
        || template.deleted_at.is_some()
    {
        return Err(DomainError::NotFound(
            "Published report template not found".into(),
        ));
    }
    Ok(())
}

fn select_default_report_template(
    templates: Vec<ReportTemplate>,
    tenant_id: Uuid,
    locale: &str,
    report_code: &str,
) -> Option<ReportTemplate> {
    let template_code = orbis_domain::entities::report::exam_template_code(report_code)
        .unwrap_or_else(|| report_code.strip_prefix("rep.").unwrap_or(report_code));
    let candidates: Vec<_> = templates
        .into_iter()
        .filter(|template| {
            template.org_id == tenant_id
                && template.status == TemplateStatus::Published
                && template.deleted_at.is_none()
                && orbis_domain::entities::report::is_report_template_document_type(
                    &template.document_type,
                )
                && (template.code.as_deref() == Some(template_code)
                    || (template.entity_type == "report"
                        && template.is_default
                        && template.document_type.eq_ignore_ascii_case("report")))
                && template.document_json.trim_start().starts_with('{')
        })
        .collect();
    let has_specific = candidates
        .iter()
        .any(|template| template.code.as_deref() == Some(template_code));
    let candidates: Vec<_> = candidates
        .into_iter()
        .filter(|template| !has_specific || template.code.as_deref() == Some(template_code))
        .collect();
    let locale_candidates: Vec<_> = candidates
        .iter()
        .filter(|template| template.locale.eq_ignore_ascii_case(locale))
        .cloned()
        .collect();

    let locale_defaults: Vec<_> = locale_candidates
        .iter()
        .filter(|template| template.is_default)
        .cloned()
        .collect();
    if locale_defaults.len() == 1 {
        return locale_defaults.into_iter().next();
    }
    if locale_candidates.len() == 1 {
        return locale_candidates.into_iter().next();
    }

    let defaults: Vec<_> = candidates
        .iter()
        .filter(|template| template.is_default)
        .cloned()
        .collect();
    if defaults.len() == 1 {
        return defaults.into_iter().next();
    }
    if candidates.len() == 1 {
        return candidates.into_iter().next();
    }

    None
}

fn select_report_columns(
    dataset: &mut ReportDataset,
    selected_columns: &[String],
) -> Result<(), DomainError> {
    if selected_columns.is_empty() {
        return Err(DomainError::Validation(
            "At least one report column must be selected".into(),
        ));
    }

    let mut seen = std::collections::HashSet::new();
    if selected_columns
        .iter()
        .any(|column| !seen.insert(column.as_str()))
    {
        return Err(DomainError::Validation(
            "Duplicate report columns are not allowed".into(),
        ));
    }

    let available: HashMap<_, _> = dataset
        .columns
        .iter()
        .filter(|column| column.visible)
        .map(|column| (column.key.as_str(), column))
        .collect();
    if selected_columns
        .iter()
        .any(|column| !available.contains_key(column.as_str()))
    {
        return Err(DomainError::Validation(
            "A selected report column is not available".into(),
        ));
    }

    let selected = selected_columns
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    dataset.columns.sort_by_key(|column| {
        selected
            .iter()
            .position(|key| *key == column.key)
            .unwrap_or(usize::MAX)
    });
    dataset
        .columns
        .retain(|column| selected.contains(&column.key.as_str()));
    for row in &mut dataset.rows {
        if let Some(values) = row.as_object_mut() {
            values.retain(|key, _| selected.contains(&key.as_str()));
        }
    }
    if let Some(aggregations) = &mut dataset.aggregations {
        if let Some(totals) = aggregations.totals.as_object_mut() {
            totals.retain(|key, _| selected.contains(&key.as_str()));
        }
    }
    Ok(())
}

fn validate_parameters(
    provided: &HashMap<String, ParamValue>,
    defs: &[ParameterDef],
) -> Result<(), DomainError> {
    for def in defs {
        match provided.get(&def.key) {
            Some(val) => {
                validate_param_type(val, &def.param_type, &def.key)?;
            }
            None => {
                if def.required && def.default_value.is_none() {
                    return Err(DomainError::Validation(format!(
                        "Missing required parameter: {}",
                        def.key
                    )));
                }
            }
        }
    }
    Ok(())
}

fn validate_param_type(
    val: &ParamValue,
    expected_type: &ParamType,
    param_name: &str,
) -> Result<(), DomainError> {
    let matches = match (val, expected_type) {
        (ParamValue::Text(_), ParamType::Text) => true,
        (ParamValue::Integer(_), ParamType::Integer) => true,
        (ParamValue::Decimal(_), ParamType::Decimal) => true,
        (ParamValue::Boolean(_), ParamType::Boolean) => true,
        (ParamValue::Date(_), ParamType::Date) => true,
        (ParamValue::DateRange { .. }, ParamType::DateRange) => true,
        (ParamValue::Id(_), ParamType::Id) => true,
        (ParamValue::IdList(_), ParamType::IdList) => true,
        (ParamValue::Enum(_), ParamType::Enum) => true,
        (ParamValue::Period(_), ParamType::Period) => true,
        // Also allow Integer as Decimal
        (ParamValue::Integer(_), ParamType::Decimal) => true,
        // Also allow Text for Id / Period / Enum
        (ParamValue::Text(_), ParamType::Id | ParamType::Period | ParamType::Enum) => true,
        _ => false,
    };

    if !matches {
        return Err(DomainError::Validation(format!(
            "Parameter '{}' has invalid type, expected {:?}",
            param_name, expected_type
        )));
    }
    Ok(())
}

fn apply_paper_overrides(tpl: &mut ReportTemplate, params: &HashMap<String, ParamValue>) {
    let orientation = params
        .get("paper_orientation")
        .and_then(ParamValue::as_str)
        .map(str::trim)
        .filter(|value| matches!(*value, "portrait" | "landscape"));
    let page_size = params
        .get("paper_size")
        .and_then(ParamValue::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let custom_width = params
        .get("paper_width_mm")
        .and_then(ParamValue::as_str)
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0);
    let custom_height = params
        .get("paper_height_mm")
        .and_then(ParamValue::as_str)
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0);

    if orientation.is_none()
        && page_size.is_none()
        && custom_width.is_none()
        && custom_height.is_none()
    {
        return;
    }
    if let Some(value) = orientation {
        tpl.orientation = value.to_string();
    }
    if let Some(value) = page_size {
        tpl.page_size = value.to_string();
    }
    if let Some(width) = custom_width {
        tpl.page_width_mm = Some(width);
    }
    if let Some(height) = custom_height {
        tpl.page_height_mm = Some(height);
    }
    if let Ok(mut doc) = serde_json::from_str::<serde_json::Value>(&tpl.document_json) {
        if let Some(setup) = doc
            .pointer_mut("/meta/pageSetup")
            .and_then(|v| v.as_object_mut())
        {
            if let Some(value) = orientation {
                setup.insert("orientation".into(), serde_json::json!(value));
            }
            if let Some(value) = page_size {
                setup.insert("size".into(), serde_json::json!(value));
            }
            if let Some(width) = custom_width {
                setup.insert("customWidth".into(), serde_json::json!(width));
            }
            if let Some(height) = custom_height {
                setup.insert("customHeight".into(), serde_json::json!(height));
            }
            if let Ok(updated) = serde_json::to_string(&doc) {
                tpl.document_json = updated;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn report_worker_cancellation_interrupts_pending_generation() {
        let (cancel_tx, cancel_rx) = oneshot::channel();
        let worker = tokio::spawn(await_report_execution(
            cancel_rx,
            std::future::pending::<Result<(), DomainError>>(),
        ));
        cancel_tx
            .send(())
            .expect("worker cancellation receiver exists");

        let outcome = tokio::time::timeout(Duration::from_millis(100), worker)
            .await
            .expect("cancellation must not wait for report generation")
            .expect("worker task should not panic");
        assert!(matches!(outcome, ReportExecutionOutcome::Cancelled));
    }

    #[tokio::test]
    async fn report_worker_returns_generation_failures_to_status_persistence() {
        let (_cancel_tx, cancel_rx) = oneshot::channel();
        let outcome = await_report_execution(cancel_rx, async {
            Err::<(), _>(DomainError::Internal("renderer failed".into()))
        })
        .await;

        assert!(matches!(
            outcome,
            ReportExecutionOutcome::Finished(Err(DomainError::Internal(message)))
                if message == "renderer failed"
        ));
    }

    fn report_template(
        org_id: Uuid,
        locale: &str,
        is_default: bool,
        status: TemplateStatus,
        document_type: &str,
    ) -> ReportTemplate {
        ReportTemplate {
            id: Uuid::new_v4(),
            org_id,
            code: None,
            name: "Report".into(),
            name_ar: None,
            description: None,
            description_ar: None,
            document_type: document_type.into(),
            entity_type: "report".into(),
            master_template_id: None,
            status,
            version: 1,
            published_version: None,
            published_at: None,
            published_by: None,
            page_size: "A4".into(),
            page_width_mm: None,
            page_height_mm: None,
            orientation: "portrait".into(),
            margins_json: "{}".into(),
            document_json: "{}".into(),
            locale: locale.into(),
            tags: None,
            is_system: false,
            is_default,
            created_by: Uuid::new_v4(),
            deleted_at: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn default_report_template_selection_prefers_matching_locale_and_default() {
        let org_id = Uuid::new_v4();
        let english = report_template(org_id, "en", true, TemplateStatus::Published, "REPORT");
        let arabic = report_template(org_id, "ar", true, TemplateStatus::Published, "REPORT");
        let expected_id = arabic.id;

        let selected =
            select_default_report_template(vec![english, arabic], org_id, "ar", "rep.example")
                .expect("matching locale default should be selected");

        assert_eq!(selected.id, expected_id);

        let fallback = report_template(org_id, "en", true, TemplateStatus::Published, "report");
        let fallback_id = fallback.id;
        let selected = select_default_report_template(vec![fallback], org_id, "ar", "rep.example")
            .expect("unique organization default should be used as a locale fallback");
        assert_eq!(selected.id, fallback_id);
    }

    #[test]
    fn default_report_template_selection_rejects_ambiguous_or_unpublished_templates() {
        let org_id = Uuid::new_v4();
        let first = report_template(org_id, "ar", true, TemplateStatus::Published, "report");
        let second = report_template(org_id, "ar", true, TemplateStatus::Published, "report");
        assert!(
            select_default_report_template(vec![first, second], org_id, "ar", "rep.example")
                .is_none(),
            "multiple unbound templates require an explicit report binding"
        );

        let unpublished = report_template(org_id, "ar", true, TemplateStatus::Draft, "report");
        assert!(
            select_default_report_template(vec![unpublished], org_id, "ar", "rep.example")
                .is_none(),
            "draft templates must never be selected for PDF output"
        );

        let other_tenant = report_template(
            Uuid::new_v4(),
            "ar",
            true,
            TemplateStatus::Published,
            "report",
        );
        assert!(
            select_default_report_template(vec![other_tenant], org_id, "ar", "rep.example")
                .is_none(),
            "templates from another organization must never be selected"
        );

        let mut student = report_template(org_id, "ar", true, TemplateStatus::Published, "report");
        student.entity_type = "student".into();
        assert!(
            select_default_report_template(vec![student], org_id, "ar", "rep.example").is_none()
        );
    }

    #[test]
    fn default_report_template_selection_prefers_the_exact_report_code() {
        let org_id = Uuid::new_v4();
        let generic = report_template(org_id, "ar", true, TemplateStatus::Published, "report");
        let mut specific =
            report_template(org_id, "ar", false, TemplateStatus::Published, "report");
        specific.code = Some("finance.account-statement".into());
        let expected = specific.id;
        let selected = select_default_report_template(
            vec![generic, specific],
            org_id,
            "ar",
            "rep.finance.account-statement",
        )
        .unwrap();
        assert_eq!(selected.id, expected);
    }

    #[test]
    fn schedule_uses_its_published_examination_design_before_the_generic_default() {
        let org_id = Uuid::new_v4();
        let generic = report_template(org_id, "ar", true, TemplateStatus::Published, "REPORT");
        let mut schedule =
            report_template(org_id, "ar", false, TemplateStatus::Published, "REPORT");
        schedule.code = Some("examinations.exam-schedule".into());
        let expected = schedule.id;
        let selected = select_default_report_template(
            vec![generic, schedule],
            org_id,
            "ar",
            "rep.exam.schedule-sheet",
        )
        .expect("published schedule design");
        assert_eq!(selected.id, expected);
    }

    #[tokio::test]
    async fn report_storage_publishes_complete_file_and_removes_staging_output() {
        let directory = std::env::temp_dir().join(format!("orbis-report-test-{}", Uuid::new_v4()));
        let file_path = directory.join("test.xlsx");
        let staging_path = directory.join("test.xlsx.part");
        let data = b"complete workbook bytes";

        store_report_file(&directory, &file_path, data)
            .await
            .expect("report should be atomically stored");
        assert_eq!(
            tokio::fs::read(&file_path)
                .await
                .expect("completed report is readable"),
            data
        );
        assert!(
            tokio::fs::metadata(&staging_path).await.is_err(),
            "staging output must not remain after publication"
        );
        remove_report_file(&file_path)
            .await
            .expect("report output should be removable");
        tokio::fs::remove_dir(&directory)
            .await
            .expect("test directory should be empty after cleanup");
    }

    #[tokio::test]
    async fn report_storage_failure_does_not_leave_a_partial_download() {
        let directory = std::env::temp_dir().join(format!("orbis-report-test-{}", Uuid::new_v4()));
        let file_path = directory.join("test.xlsx");
        tokio::fs::create_dir_all(&file_path)
            .await
            .expect("create a conflicting destination");

        let result = store_report_file(&directory, &file_path, b"workbook").await;
        assert!(matches!(result, Err(DomainError::Internal(_))));
        assert!(
            tokio::fs::metadata(directory.join("test.xlsx.part"))
                .await
                .is_err(),
            "failed publication must remove its staging file"
        );
        tokio::fs::remove_dir(&file_path)
            .await
            .expect("remove conflicting destination");
        tokio::fs::remove_dir(&directory)
            .await
            .expect("remove test directory");
    }
}
