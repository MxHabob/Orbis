use chrono::Utc;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

use crate::context::RequestContext;
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::ministry_sync::{MinistrySyncRepository, MinistrySyncTransport};
use crate::ports::repositories::OrganizationRepository;
use orbis_domain::entities::ministry_sync::{
    MinistryOfficeConfig, MinistryOfficeEntry, MinistrySyncBatch, MinistrySyncPayload,
    ReportSyncAttachment, SyncBatchStatus, SyncPreviewResponse, SyncTransportMode,
};
use orbis_domain::errors::DomainError;
use orbis_domain::iam::permission::Permission;

pub struct SaveMinistryConfigInput {
    pub office_code: String,
    pub api_url: Option<String>,
    pub school_code: String,
    pub sync_secret: Option<String>,
    pub auto_sync_enabled: bool,
}

pub struct MinistrySyncService {
    repo: Arc<dyn MinistrySyncRepository>,
    transport: Arc<dyn MinistrySyncTransport>,
    org_repo: Arc<dyn OrganizationRepository>,
    permission_checker: Arc<dyn PermissionCheckerPort>,
}

impl MinistrySyncService {
    async fn check_read_permission(&self, ctx: &RequestContext) -> Result<(), DomainError> {
        for perm in [
            Permission::GradeRead,
            Permission::PeriodRead,
            Permission::ReportRead,
        ] {
            if self.permission_checker.check(ctx, perm).await.is_ok() {
                return Ok(());
            }
        }
        self.permission_checker
            .check(ctx, Permission::GradeRead)
            .await
    }

    async fn check_write_permission(&self, ctx: &RequestContext) -> Result<(), DomainError> {
        for perm in [
            Permission::ExportData,
            Permission::GradeApprove,
            Permission::PeriodWrite,
        ] {
            if self.permission_checker.check(ctx, perm).await.is_ok() {
                return Ok(());
            }
        }
        self.permission_checker
            .check(ctx, Permission::ExportData)
            .await
    }

    pub fn new(
        repo: Arc<dyn MinistrySyncRepository>,
        transport: Arc<dyn MinistrySyncTransport>,
        org_repo: Arc<dyn OrganizationRepository>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            repo,
            transport,
            org_repo,
            permission_checker,
        }
    }

    pub async fn list_offices(
        &self,
        ctx: &RequestContext,
        country_code: Option<&str>,
    ) -> Result<Vec<MinistryOfficeEntry>, DomainError> {
        self.check_read_permission(ctx).await?;
        let effective_cc = match country_code.map(str::trim).filter(|c| !c.is_empty()) {
            Some(c) => Some(c.to_owned()),
            None => self
                .org_repo
                .find_by_id(ctx.tenant_id)
                .await?
                .and_then(|org| {
                    org.metadata
                        .as_ref()
                        .and_then(|m| m.get("country_code"))
                        .and_then(|v| v.as_str())
                        .map(ToOwned::to_owned)
                }),
        };
        Ok(self.repo.list_offices(effective_cc.as_deref()).await)
    }

    pub async fn get_config(
        &self,
        ctx: &RequestContext,
    ) -> Result<Option<MinistryOfficeConfig>, DomainError> {
        self.check_read_permission(ctx).await?;
        Ok(self.repo.get_config(ctx.tenant_id).await?.map(|mut cfg| {
            cfg.sync_secret = if cfg.sync_secret.is_empty() {
                String::new()
            } else {
                "••••••••".to_string()
            };
            cfg
        }))
    }

    pub async fn save_config(
        &self,
        ctx: &RequestContext,
        input: SaveMinistryConfigInput,
    ) -> Result<MinistryOfficeConfig, DomainError> {
        self.check_write_permission(ctx).await?;
        let office = self
            .repo
            .find_office(&input.office_code)
            .await
            .ok_or_else(|| DomainError::NotFound("Selected ministry office not found".into()))?;
        let existing = self.repo.get_config(ctx.tenant_id).await?;
        let secret = input
            .sync_secret
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "••••••••")
            .map(ToOwned::to_owned)
            .or_else(|| existing.as_ref().map(|c| c.sync_secret.clone()))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| DomainError::Validation("Sync secret key is required".into()))?;

        let api_url = input
            .api_url
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(|u| u.trim_end_matches('/').to_owned())
            .unwrap_or_else(|| office.api_url.trim_end_matches('/').to_owned());
        let school_code = input.school_code.trim();
        if school_code.is_empty() {
            return Err(DomainError::Validation("School code is required".into()));
        }

        let now = Utc::now();
        let config = MinistryOfficeConfig {
            id: existing.as_ref().map(|c| c.id).unwrap_or_else(Uuid::new_v4),
            org_id: ctx.tenant_id,
            office_code: office.code,
            office_name: office.name,
            office_name_ar: office.name_ar,
            api_url,
            school_code: school_code.to_owned(),
            sync_secret: secret,
            auto_sync_enabled: input.auto_sync_enabled,
            last_tested_at: existing.and_then(|c| c.last_tested_at),
            created_at: now,
            updated_at: now,
        };
        self.repo.save_config(&config).await?;
        let mut masked = config;
        masked.sync_secret = "••••••••".to_string();
        Ok(masked)
    }

    pub async fn test_connection(&self, ctx: &RequestContext) -> Result<String, DomainError> {
        self.check_read_permission(ctx).await?;
        let mut config =
            self.repo.get_config(ctx.tenant_id).await?.ok_or_else(|| {
                DomainError::NotFound("Ministry office is not configured yet".into())
            })?;
        let office_label = self
            .transport
            .test_connection(&config.api_url, &config.school_code, &config.sync_secret)
            .await?;
        config.last_tested_at = Some(Utc::now());
        config.updated_at = Utc::now();
        self.repo.save_config(&config).await?;
        Ok(office_label)
    }

    pub async fn preview_sync(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
    ) -> Result<SyncPreviewResponse, DomainError> {
        self.check_read_permission(ctx).await?;
        let collected = self
            .repo
            .collect_period_grades(ctx.tenant_id, period_id)
            .await?;
        let mut warnings = Vec::new();
        if collected.approved_grades.is_empty() {
            warnings.push("لا توجد نتائج معتمدة أو منشورة لهذه الفترة حتى الآن.".to_string());
        }
        if collected.unapproved_count > 0 {
            warnings.push(format!(
                "يوجد {} سجل نتيجة غير معتمد ولن يتم إرساله قبل الاعتماد.",
                collected.unapproved_count
            ));
        }
        Ok(SyncPreviewResponse {
            period_id,
            period_name: collected.period_name,
            approved_grades_count: collected.approved_grades.len(),
            unapproved_grades_count: collected.unapproved_count,
            available_reports: vec![
                "rep.academic.ministry-annual-sheet".to_string(),
                "rep.exam.control-reconciliation".to_string(),
            ],
            warnings,
            sample_grades: collected.approved_grades.into_iter().take(15).collect(),
        })
    }

    async fn build_payload(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        office_code: &str,
        school_code: &str,
        reports: Vec<ReportSyncAttachment>,
    ) -> Result<MinistrySyncPayload, DomainError> {
        let org = self
            .org_repo
            .find_by_id(ctx.tenant_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        let collected = self
            .repo
            .collect_period_grades(ctx.tenant_id, period_id)
            .await?;
        if collected.approved_grades.is_empty() && reports.is_empty() {
            return Err(DomainError::Validation(
                "No approved grades or reports available to sync for this period".into(),
            ));
        }

        let batch_id = Uuid::new_v4();
        let mut payload = MinistrySyncPayload {
            schema_version: "1.0".to_string(),
            batch_id,
            school_code: school_code.to_string(),
            school_name: org.name,
            school_name_ar: org.name_ar.unwrap_or_default(),
            country_code: org
                .metadata
                .as_ref()
                .and_then(|m| m.get("country_code"))
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned),
            region_name: None,
            license_number: None,
            office_code: office_code.to_string(),
            period_id,
            period_name: collected.period_name,
            academic_year_name: collected.academic_year_name,
            generated_at: Utc::now(),
            grades: collected.approved_grades,
            reports,
            payload_hash: String::new(),
        };
        let canonical =
            serde_json::to_vec(&(&payload.grades, &payload.reports, &payload.period_id))
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        payload.payload_hash = hex::encode(Sha256::digest(&canonical));
        Ok(payload)
    }

    pub async fn execute_online_sync(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        sync_type: &str,
        reports: Vec<ReportSyncAttachment>,
    ) -> Result<MinistrySyncBatch, DomainError> {
        self.check_write_permission(ctx).await?;
        let config =
            self.repo.get_config(ctx.tenant_id).await?.ok_or_else(|| {
                DomainError::NotFound("Ministry office is not configured yet".into())
            })?;
        let payload = self
            .build_payload(
                ctx,
                period_id,
                &config.office_code,
                &config.school_code,
                reports,
            )
            .await?;

        let now = Utc::now();
        let mut batch = MinistrySyncBatch {
            id: payload.batch_id,
            org_id: ctx.tenant_id,
            period_id,
            period_name: payload.period_name.clone(),
            office_code: config.office_code.clone(),
            office_name_ar: config.office_name_ar.clone(),
            sync_type: sync_type.to_string(),
            transport_mode: SyncTransportMode::Online,
            status: SyncBatchStatus::Sending,
            records_count: payload.grades.len() as i32,
            reports_count: payload.reports.len() as i32,
            payload_hash: payload.payload_hash.clone(),
            remote_batch_id: None,
            office_feedback: None,
            synced_by: ctx.actor.id(),
            synced_at: now,
            updated_at: now,
        };
        self.repo.save_batch(&batch).await?;

        match self
            .transport
            .send_batch(
                &config.api_url,
                &config.school_code,
                &config.sync_secret,
                &payload,
            )
            .await
        {
            Ok(res) => {
                batch.status = res.status;
                batch.remote_batch_id = Some(res.remote_batch_id);
                batch.office_feedback = res.office_feedback;
                batch.updated_at = Utc::now();
                self.repo.save_batch(&batch).await?;
                Ok(batch)
            }
            Err(err) => {
                batch.status = SyncBatchStatus::Failed;
                batch.office_feedback = Some(err.to_string());
                batch.updated_at = Utc::now();
                let _ = self.repo.save_batch(&batch).await;
                Err(err)
            }
        }
    }

    pub async fn export_offline_bundle(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        sync_type: &str,
        reports: Vec<ReportSyncAttachment>,
    ) -> Result<(MinistrySyncBatch, Vec<u8>), DomainError> {
        self.check_write_permission(ctx).await?;
        let config =
            self.repo.get_config(ctx.tenant_id).await?.ok_or_else(|| {
                DomainError::NotFound("Ministry office is not configured yet".into())
            })?;
        let payload = self
            .build_payload(
                ctx,
                period_id,
                &config.office_code,
                &config.school_code,
                reports,
            )
            .await?;
        let bytes = self.transport.build_offline_bundle(
            &config.school_code,
            &config.sync_secret,
            &payload,
        )?;
        let now = Utc::now();
        let batch = MinistrySyncBatch {
            id: payload.batch_id,
            org_id: ctx.tenant_id,
            period_id,
            period_name: payload.period_name,
            office_code: config.office_code,
            office_name_ar: config.office_name_ar,
            sync_type: sync_type.to_string(),
            transport_mode: SyncTransportMode::OfflineExport,
            status: SyncBatchStatus::Synced,
            records_count: payload.grades.len() as i32,
            reports_count: payload.reports.len() as i32,
            payload_hash: payload.payload_hash,
            remote_batch_id: None,
            office_feedback: Some("تم تصدير حزمة .orbis-sync موقعة بنجاح".to_string()),
            synced_by: ctx.actor.id(),
            synced_at: now,
            updated_at: now,
        };
        self.repo.save_batch(&batch).await?;
        Ok((batch, bytes))
    }

    pub async fn list_batches(
        &self,
        ctx: &RequestContext,
    ) -> Result<Vec<MinistrySyncBatch>, DomainError> {
        self.check_read_permission(ctx).await?;
        self.repo.list_batches(ctx.tenant_id).await
    }

    pub async fn refresh_batch_status(
        &self,
        ctx: &RequestContext,
        batch_id: Uuid,
    ) -> Result<MinistrySyncBatch, DomainError> {
        self.check_read_permission(ctx).await?;
        let config =
            self.repo.get_config(ctx.tenant_id).await?.ok_or_else(|| {
                DomainError::NotFound("Ministry office is not configured yet".into())
            })?;
        let mut batch = self
            .repo
            .find_batch(ctx.tenant_id, batch_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Sync batch not found".into()))?;
        let Some(remote_id) = batch.remote_batch_id.as_deref() else {
            return Ok(batch);
        };
        let remote = self
            .transport
            .fetch_batch_status(
                &config.api_url,
                &config.school_code,
                &config.sync_secret,
                remote_id,
            )
            .await?;
        batch.status = remote.status;
        batch.office_feedback = remote.office_feedback;
        batch.updated_at = Utc::now();
        self.repo.save_batch(&batch).await?;
        Ok(batch)
    }
}
