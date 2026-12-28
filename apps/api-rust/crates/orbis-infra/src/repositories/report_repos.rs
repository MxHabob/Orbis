//! Report repository implementations — parameterized queries only.

use async_trait::async_trait;
use orbis_app::ports::reporting::*;
use orbis_app::ports::repositories::AuditEventRepository;
use orbis_domain::entities::audit::{AuditEvent, AuditEventFilter};
use orbis_domain::entities::report::*;
use orbis_domain::errors::DomainError;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder, QuerySelect, Set, Statement, TransactionTrait,
};
use uuid::Uuid;

use crate::models::audit_event;
use crate::models::jobs;
use crate::models::report::{
    report_definition, report_template, report_template_binding, report_template_version,
};
use crate::repositories::job_persistence::NewJob;

fn db_err(e: sea_orm::DbErr) -> DomainError {
    DomainError::Internal(e.to_string())
}

// ═══════════════════════════════════════════════════════════════
// ReportDefinitionRepository
// ═══════════════════════════════════════════════════════════════

pub struct ReportDefinitionRepoImpl {
    pub db: DatabaseConnection,
}

fn model_to_definition(m: report_definition::Model) -> ReportDefinition {
    ReportDefinition {
        id: m.id,
        org_id: m.org_id,
        code: m.code,
        name: m.name,
        name_ar: m.name_ar,
        domain: ReportDomain::from_str(&m.domain),
        category: m.category,
        description: m.description,
        description_ar: m.description_ar,
        parameters: serde_json::from_str(&m.parameters_json).unwrap_or_default(),
        required_permissions: serde_json::from_str(&m.required_permissions).unwrap_or_default(),
        supported_formats: serde_json::from_str::<Vec<String>>(&m.supported_formats)
            .unwrap_or_default()
            .iter()
            .map(|format| OutputFormat::from_str(format))
            .collect(),
        data_provider_key: m.data_provider_key,
        is_system: m.is_system,
        is_active: m.is_active,
        sort_order: m.sort_order,
        version: m.version,
        created_at: m.created_at.into(),
        updated_at: m.updated_at.into(),
    }
}

async fn organization_is_general(
    db: &DatabaseConnection,
    org_id: Uuid,
) -> Result<bool, DomainError> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            "SELECT COALESCE(NULLIF(metadata->>'institution_type', ''), institution_type, 'general') AS institution_type FROM organizations WHERE id = $1",
            vec![org_id.into()],
        ))
        .await
        .map_err(db_err)?;
    let institution_type = row
        .and_then(|row| row.try_get::<String>("", "institution_type").ok())
        .unwrap_or_else(|| "general".to_owned());
    Ok(
        orbis_domain::entities::organization::InstitutionType::from_str_loose(&institution_type)
            == orbis_domain::entities::organization::InstitutionType::General,
    )
}

fn general_report_domain_enabled(domain: &ReportDomain) -> bool {
    matches!(
        domain,
        ReportDomain::Finance
            | ReportDomain::Staff
            | ReportDomain::Hr
            | ReportDomain::Document
            | ReportDomain::Organization
            | ReportDomain::Administration
            | ReportDomain::System
    )
}

async fn report_domain_enabled_for_org(
    db: &DatabaseConnection,
    org_id: Uuid,
    domain: &ReportDomain,
) -> Result<bool, DomainError> {
    Ok(!organization_is_general(db, org_id).await? || general_report_domain_enabled(domain))
}

#[async_trait]
impl ReportDefinitionRepository for ReportDefinitionRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ReportDefinition>, DomainError> {
        let model = report_definition::Entity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(db_err)?;
        let Some(model) = model else {
            return Ok(None);
        };
        let definition = model_to_definition(model);
        if report_domain_enabled_for_org(&self.db, definition.org_id, &definition.domain).await? {
            Ok(Some(definition))
        } else {
            Ok(None)
        }
    }

    async fn find_by_code(
        &self,
        org_id: Uuid,
        code: &str,
    ) -> Result<Option<ReportDefinition>, DomainError> {
        let rep_code = if code.starts_with("rep.") {
            code.to_string()
        } else {
            format!("rep.{code}")
        };
        let bare_code = code.strip_prefix("rep.").unwrap_or(code);
        let codes = vec![code.to_string(), rep_code, bare_code.to_string()];

        let model = report_definition::Entity::find()
            .filter(report_definition::Column::OrgId.eq(org_id))
            .filter(report_definition::Column::Code.is_in(codes))
            .one(&self.db)
            .await
            .map_err(db_err)?;

        let Some(model) = model else {
            return Ok(None);
        };
        let definition = model_to_definition(model);
        if report_domain_enabled_for_org(&self.db, org_id, &definition.domain).await? {
            Ok(Some(definition))
        } else {
            Ok(None)
        }
    }

    async fn list_by_org(
        &self,
        org_id: Uuid,
        domain: Option<&str>,
        category: Option<&str>,
    ) -> Result<Vec<ReportDefinition>, DomainError> {
        let mut query =
            report_definition::Entity::find().filter(report_definition::Column::OrgId.eq(org_id));

        if let Some(d) = domain {
            query = query.filter(report_definition::Column::Domain.eq(d));
        }
        if let Some(c) = category {
            query = query.filter(report_definition::Column::Category.eq(c));
        }

        let models = query
            .order_by_asc(report_definition::Column::SortOrder)
            .all(&self.db)
            .await
            .map_err(db_err)?;

        let definitions = models
            .into_iter()
            .map(model_to_definition)
            .collect::<Vec<_>>();
        if definitions.is_empty() {
            return Ok(definitions);
        }
        let general = organization_is_general(&self.db, org_id).await?;
        if general {
            Ok(definitions
                .into_iter()
                .filter(|definition| general_report_domain_enabled(&definition.domain))
                .collect())
        } else {
            Ok(definitions)
        }
    }

    async fn save(&self, def: &ReportDefinition) -> Result<(), DomainError> {
        let active = report_definition::ActiveModel {
            id: Set(def.id),
            org_id: Set(def.org_id),
            code: Set(def.code.clone()),
            name: Set(def.name.clone()),
            name_ar: Set(def.name_ar.clone()),
            domain: Set(def.domain.to_string()),
            category: Set(def.category.clone()),
            description: Set(def.description.clone()),
            description_ar: Set(def.description_ar.clone()),
            parameters_json: Set(
                serde_json::to_string(&def.parameters).unwrap_or_else(|_| "[]".into())
            ),
            required_permissions: Set(
                serde_json::to_string(&def.required_permissions).unwrap_or_else(|_| "[]".into())
            ),
            supported_formats: Set(
                serde_json::to_string(&def.supported_formats).unwrap_or_else(|_| "[]".into())
            ),
            data_provider_key: Set(def.data_provider_key.clone()),
            is_system: Set(def.is_system),
            is_active: Set(def.is_active),
            sort_order: Set(def.sort_order),
            version: Set(def.version),
            created_at: Set(def.created_at.into()),
            updated_at: Set(def.updated_at.into()),
        };

        if report_definition::Entity::find_by_id(def.id)
            .one(&self.db)
            .await
            .map_err(db_err)?
            .is_some()
        {
            active.update(&self.db).await.map_err(db_err)?;
        } else {
            active.insert(&self.db).await.map_err(db_err)?;
        }
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        report_definition::Entity::delete_by_id(id)
            .exec(&self.db)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    async fn provision_catalog(&self, org_id: Uuid) -> Result<u32, DomainError> {
        let now = chrono::Utc::now().to_rfc3339();
        let catalog = super::report_catalog::get_master_report_catalog();
        let count = catalog.len() as u32;
        super::report_catalog::provision_master_report_definitions(&self.db, org_id, &now).await?;
        Ok(count)
    }

    async fn repair_catalog(
        &self,
        org_id: Uuid,
        report_code: Option<&str>,
    ) -> Result<orbis_app::ports::reporting::ReportRepairSummary, DomainError> {
        let now = chrono::Utc::now().to_rfc3339();
        super::report_catalog::repair_master_report_definitions(&self.db, org_id, &now, report_code)
            .await
    }
}

// ═══════════════════════════════════════════════════════════════
// ReportTemplateRepository
// ═══════════════════════════════════════════════════════════════

pub struct ReportTemplateRepoImpl {
    pub db: DatabaseConnection,
}

fn model_to_template(m: report_template::Model) -> ReportTemplate {
    let mut template = ReportTemplate {
        id: m.id,
        org_id: m.org_id,
        code: m.code,
        name: m.name,
        name_ar: m.name_ar,
        description: m.description,
        description_ar: m.description_ar,
        document_type: m.document_type,
        entity_type: m.entity_type,
        master_template_id: m.master_template_id,
        status: TemplateStatus::from_str(&m.status),
        version: m.version,
        published_version: m.published_version,
        published_at: m.published_at.map(|d| d.into()),
        published_by: m.published_by,
        page_size: m.page_size,
        page_width_mm: m.page_width_mm,
        page_height_mm: m.page_height_mm,
        orientation: m.orientation,
        margins_json: m.margins_json,
        document_json: m.document_json,
        locale: m.locale,
        tags: m.tags,
        is_system: m.is_system,
        is_default: m.is_default,
        created_by: m.created_by,
        deleted_at: m.deleted_at.map(|d| d.into()),
        created_at: m.created_at.into(),
        updated_at: m.updated_at.into(),
    };
    // Existing organizations may still have an earlier factory design. Match
    // the catalog sync rules so institutional edits and drafts always win.
    if template.is_system
        && template.version == 1
        && template.published_version == Some(1)
        && template.status == TemplateStatus::Published
        && template.updated_at == template.created_at
        && let Some(code) = template.code.as_deref()
        && let Some(stock) = super::template_assets::stock_exam_layout(code)
    {
        let mut document = stock.document.clone();
        if let Ok(previous) = serde_json::from_str::<serde_json::Value>(&template.document_json)
            && let Some(pack) = previous.pointer("/meta/countryPack")
        {
            document["meta"]["countryPack"] = pack.clone();
        }
        template.orientation = stock.orientation.into();
        template.page_size = stock.page_size.into();
        template.document_json = document.to_string();
    }
    template
}

#[async_trait]
impl ReportTemplateRepository for ReportTemplateRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ReportTemplate>, DomainError> {
        let model = report_template::Entity::find_by_id(id)
            .filter(report_template::Column::DeletedAt.is_null())
            .one(&self.db)
            .await
            .map_err(db_err)?;
        Ok(model.map(model_to_template))
    }

    async fn list_by_org(
        &self,
        org_id: Uuid,
        status: Option<&str>,
        document_type: Option<&str>,
        entity_type: Option<&str>,
    ) -> Result<Vec<ReportTemplate>, DomainError> {
        let mut query = report_template::Entity::find()
            .filter(report_template::Column::OrgId.eq(org_id))
            .filter(report_template::Column::DeletedAt.is_null());

        if let Some(s) = status {
            query = query.filter(report_template::Column::Status.eq(s));
        }
        if let Some(dt) = document_type {
            query = query.filter(report_template::Column::DocumentType.eq(dt));
        }
        if let Some(et) = entity_type {
            query = query.filter(report_template::Column::EntityType.eq(et));
        }

        let models = query
            .order_by_desc(report_template::Column::UpdatedAt)
            .all(&self.db)
            .await
            .map_err(db_err)?;

        Ok(models.into_iter().map(model_to_template).collect())
    }

    async fn set_default(&self, org_id: Uuid, template_id: Uuid) -> Result<(), DomainError> {
        use sea_orm::sea_query::Expr;

        let txn = self.db.begin().await.map_err(db_err)?;
        let selected = report_template::Entity::find_by_id(template_id)
            .filter(report_template::Column::OrgId.eq(org_id))
            .filter(report_template::Column::DeletedAt.is_null())
            .one(&txn)
            .await
            .map_err(db_err)?
            .ok_or_else(|| DomainError::NotFound("Template not found".into()))?;

        if selected.status != TemplateStatus::Published.to_string() {
            return Err(DomainError::Validation(
                "Only published templates can be set as default".into(),
            ));
        }

        report_template::Entity::update_many()
            .col_expr(report_template::Column::IsDefault, Expr::value(false))
            .filter(report_template::Column::OrgId.eq(org_id))
            .filter(report_template::Column::EntityType.eq(selected.entity_type.clone()))
            .filter(report_template::Column::DocumentType.eq(selected.document_type.clone()))
            .filter(report_template::Column::DeletedAt.is_null())
            .exec(&txn)
            .await
            .map_err(db_err)?;

        report_template::Entity::update_many()
            .col_expr(report_template::Column::IsDefault, Expr::value(true))
            .filter(report_template::Column::Id.eq(template_id))
            .filter(report_template::Column::OrgId.eq(org_id))
            .exec(&txn)
            .await
            .map_err(db_err)?;

        txn.commit().await.map_err(db_err)?;
        Ok(())
    }

    async fn save(&self, tmpl: &ReportTemplate) -> Result<(), DomainError> {
        let active = report_template::ActiveModel {
            id: Set(tmpl.id),
            org_id: Set(tmpl.org_id),
            code: Set(tmpl.code.clone()),
            name: Set(tmpl.name.clone()),
            name_ar: Set(tmpl.name_ar.clone()),
            description: Set(tmpl.description.clone()),
            description_ar: Set(tmpl.description_ar.clone()),
            document_type: Set(tmpl.document_type.clone()),
            entity_type: Set(tmpl.entity_type.clone()),
            master_template_id: Set(tmpl.master_template_id),
            status: Set(tmpl.status.to_string()),
            version: Set(tmpl.version),
            published_version: Set(tmpl.published_version),
            published_at: Set(tmpl.published_at.map(|d| d.into())),
            published_by: Set(tmpl.published_by),
            page_size: Set(tmpl.page_size.clone()),
            page_width_mm: Set(tmpl.page_width_mm),
            page_height_mm: Set(tmpl.page_height_mm),
            orientation: Set(tmpl.orientation.clone()),
            margins_json: Set(tmpl.margins_json.clone()),
            document_json: Set(tmpl.document_json.clone()),
            locale: Set(tmpl.locale.clone()),
            tags: Set(tmpl.tags.clone()),
            is_system: Set(tmpl.is_system),
            is_default: Set(tmpl.is_default),
            created_by: Set(tmpl.created_by),
            deleted_at: Set(tmpl.deleted_at.map(|d| d.into())),
            created_at: Set(tmpl.created_at.into()),
            updated_at: Set(tmpl.updated_at.into()),
        };

        if report_template::Entity::find_by_id(tmpl.id)
            .one(&self.db)
            .await
            .map_err(db_err)?
            .is_some()
        {
            active.update(&self.db).await.map_err(db_err)?;
        } else {
            active.insert(&self.db).await.map_err(db_err)?;
        }
        Ok(())
    }

    async fn update_status(
        &self,
        id: Uuid,
        status: &TemplateStatus,
        published_by: Option<Uuid>,
    ) -> Result<(), DomainError> {
        if let Some(model) = report_template::Entity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(db_err)?
        {
            let mut active: report_template::ActiveModel = model.into();
            active.status = Set(status.to_string());
            if *status == TemplateStatus::Published {
                active.published_at = Set(Some(chrono::Utc::now().into()));
                if let Some(by) = published_by {
                    active.published_by = Set(Some(by));
                }
            }
            active.updated_at = Set(chrono::Utc::now().into());
            active.update(&self.db).await.map_err(db_err)?;
        }
        Ok(())
    }

    async fn soft_delete(&self, id: Uuid) -> Result<(), DomainError> {
        if let Some(model) = report_template::Entity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(db_err)?
        {
            let mut active: report_template::ActiveModel = model.into();
            active.deleted_at = Set(Some(chrono::Utc::now().into()));
            active.update(&self.db).await.map_err(db_err)?;
        }
        Ok(())
    }

    async fn save_version(&self, ver: &ReportTemplateVersion) -> Result<(), DomainError> {
        let active = report_template_version::ActiveModel {
            id: Set(ver.id),
            template_id: Set(ver.template_id),
            version: Set(ver.version),
            document_json: Set(ver.document_json.clone()),
            page_size: Set(ver.page_size.clone()),
            page_width_mm: Set(ver.page_width_mm),
            page_height_mm: Set(ver.page_height_mm),
            orientation: Set(ver.orientation.clone()),
            margins_json: Set(ver.margins_json.clone()),
            change_summary: Set(ver.change_summary.clone()),
            created_by: Set(ver.created_by),
            created_at: Set(ver.created_at.into()),
        };
        active.insert(&self.db).await.map_err(db_err)?;
        Ok(())
    }

    async fn find_versions(
        &self,
        template_id: Uuid,
    ) -> Result<Vec<ReportTemplateVersion>, DomainError> {
        let models = report_template_version::Entity::find()
            .filter(report_template_version::Column::TemplateId.eq(template_id))
            .order_by_desc(report_template_version::Column::Version)
            .all(&self.db)
            .await
            .map_err(db_err)?;

        Ok(models
            .into_iter()
            .map(|m| ReportTemplateVersion {
                id: m.id,
                template_id: m.template_id,
                version: m.version,
                document_json: m.document_json,
                page_size: m.page_size,
                page_width_mm: m.page_width_mm,
                page_height_mm: m.page_height_mm,
                orientation: m.orientation,
                margins_json: m.margins_json,
                change_summary: m.change_summary,
                created_by: m.created_by,
                created_at: m.created_at.into(),
            })
            .collect())
    }

    async fn find_version(
        &self,
        template_id: Uuid,
        version: i32,
    ) -> Result<Option<ReportTemplateVersion>, DomainError> {
        let model = report_template_version::Entity::find()
            .filter(report_template_version::Column::TemplateId.eq(template_id))
            .filter(report_template_version::Column::Version.eq(version))
            .one(&self.db)
            .await
            .map_err(db_err)?;

        Ok(model.map(|m| ReportTemplateVersion {
            id: m.id,
            template_id: m.template_id,
            version: m.version,
            document_json: m.document_json,
            page_size: m.page_size,
            page_width_mm: m.page_width_mm,
            page_height_mm: m.page_height_mm,
            orientation: m.orientation,
            margins_json: m.margins_json,
            change_summary: m.change_summary,
            created_by: m.created_by,
            created_at: m.created_at.into(),
        }))
    }

    async fn find_binding(
        &self,
        definition_id: Uuid,
        locale: &str,
        format: &OutputFormat,
    ) -> Result<Option<ReportTemplateBinding>, DomainError> {
        let model = report_template_binding::Entity::find()
            .filter(report_template_binding::Column::ReportDefinitionId.eq(definition_id))
            .filter(report_template_binding::Column::Locale.eq(locale))
            .filter(report_template_binding::Column::Format.eq(format.to_string()))
            .one(&self.db)
            .await
            .map_err(db_err)?;

        Ok(model.map(|m| ReportTemplateBinding {
            id: m.id,
            report_definition_id: m.report_definition_id,
            template_id: m.template_id,
            locale: m.locale,
            format: OutputFormat::from_str(&m.format),
            is_default: m.is_default,
            created_at: m.created_at.into(),
        }))
    }

    async fn save_binding(&self, binding: &ReportTemplateBinding) -> Result<(), DomainError> {
        let existing = self
            .find_binding(
                binding.report_definition_id,
                &binding.locale,
                &binding.format,
            )
            .await?;
        let binding_id = existing.as_ref().map_or(binding.id, |existing| existing.id);
        let active = report_template_binding::ActiveModel {
            id: Set(binding_id),
            report_definition_id: Set(binding.report_definition_id),
            template_id: Set(binding.template_id),
            locale: Set(binding.locale.clone()),
            format: Set(binding.format.to_string()),
            is_default: Set(binding.is_default),
            created_at: Set(binding.created_at.into()),
        };
        if existing.is_some() {
            active.update(&self.db).await.map_err(db_err)?;
        } else {
            active.insert(&self.db).await.map_err(db_err)?;
        }
        Ok(())
    }

    async fn find_bindings_by_definition(
        &self,
        definition_id: Uuid,
    ) -> Result<Vec<ReportTemplateBinding>, DomainError> {
        let models = report_template_binding::Entity::find()
            .filter(report_template_binding::Column::ReportDefinitionId.eq(definition_id))
            .all(&self.db)
            .await
            .map_err(db_err)?;

        Ok(models
            .into_iter()
            .map(|m| ReportTemplateBinding {
                id: m.id,
                report_definition_id: m.report_definition_id,
                template_id: m.template_id,
                locale: m.locale,
                format: OutputFormat::from_str(&m.format),
                is_default: m.is_default,
                created_at: m.created_at.into(),
            })
            .collect())
    }

    async fn provision_system_templates(
        &self,
        org_id: Uuid,
        admin_id: Uuid,
    ) -> Result<u32, DomainError> {
        let now = chrono::Utc::now().to_rfc3339();
        let templates = super::template_catalog::get_master_template_definitions();
        let count = templates.len() as u32;
        super::template_catalog::provision_master_templates(&self.db, org_id, admin_id, &now)
            .await?;
        Ok(count)
    }
}

// ═══════════════════════════════════════════════════════════════
// ReportJobRepository
// ═══════════════════════════════════════════════════════════════

pub struct ReportJobRepoImpl {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportJobRepository for ReportJobRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ReportJob>, DomainError> {
        let model = jobs::Entity::find_by_id(id)
            .filter(jobs::Column::JobType.eq(jobs::REPORT_GENERATE_JOB_TYPE))
            .one(&self.db)
            .await
            .map_err(db_err)?;
        model.map(report_job_from_shared).transpose()
    }

    async fn save(&self, job: &ReportJob) -> Result<(), DomainError> {
        let active = NewJob {
            id: job.id,
            org_id: job.org_id,
            job_type: jobs::REPORT_GENERATE_JOB_TYPE.into(),
            status: job.status.to_string(),
            payload: serde_json::json!({
                "report_definition_id": job.report_definition_id,
                "template_id": job.template_id,
                "report_code": job.report_code,
                "parameters": job.parameters,
                "title": job.title,
                "selected_columns": job.selected_columns,
                "output_format": job.output_format.to_string(),
                "locale": job.locale.primary_lang(),
            }),
            result: serde_json::json!({
                "output_path": job.output_path,
                "output_size_bytes": job.output_size_bytes,
            }),
            progress: if job.status == JobStatus::Completed {
                100
            } else {
                0
            },
            attempts: 0,
            max_attempts: 3,
            requested_by: Some(job.requested_by),
            idempotency_key: None,
            scheduled_at: None,
            started_at: job.started_at,
            heartbeat_at: None,
            completed_at: job.completed_at,
            error_message: job.error_message.clone(),
            created_at: job.created_at,
            updated_at: chrono::Utc::now(),
        }
        .into_active_model();

        active.insert(&self.db).await.map_err(db_err)?;
        Ok(())
    }

    async fn update_status(
        &self,
        job_id: Uuid,
        status: &JobStatus,
        output_path: Option<String>,
        output_size: Option<i64>,
        error: Option<String>,
    ) -> Result<(), DomainError> {
        let model = jobs::Entity::find_by_id(job_id)
            .filter(jobs::Column::JobType.eq(jobs::REPORT_GENERATE_JOB_TYPE))
            .one(&self.db)
            .await
            .map_err(db_err)?
            .ok_or_else(|| DomainError::NotFound("Report job not found".into()))?;
        let expected_statuses: &[&str] = match status {
            JobStatus::Processing => &["pending"],
            JobStatus::Completed => &["processing"],
            JobStatus::Failed => &["pending", "processing"],
            JobStatus::Cancelled => &["pending", "processing"],
            JobStatus::Expired => &["completed"],
            JobStatus::Pending => {
                return Err(DomainError::Validation(
                    "A persisted report job cannot transition back to pending".into(),
                ));
            }
        };
        let now = chrono::Utc::now();
        let mut result = model.result;
        result["output_path"] = serde_json::json!(output_path);
        result["output_size_bytes"] = serde_json::json!(output_size);
        let mut update = jobs::Entity::update_many()
            .col_expr(jobs::Column::Status, Expr::value(status.to_string()))
            .col_expr(jobs::Column::Result, Expr::value(result))
            .col_expr(jobs::Column::ErrorMessage, Expr::value(error))
            .col_expr(jobs::Column::UpdatedAt, Expr::value(now))
            .filter(jobs::Column::Id.eq(job_id))
            .filter(jobs::Column::JobType.eq(jobs::REPORT_GENERATE_JOB_TYPE))
            .filter(jobs::Column::Status.is_in(expected_statuses.iter().copied()));
        match status {
            JobStatus::Processing => {
                update = update
                    .col_expr(jobs::Column::StartedAt, Expr::value(Some(now)))
                    .col_expr(
                        jobs::Column::CompletedAt,
                        Expr::value(None::<chrono::DateTime<chrono::Utc>>),
                    )
                    .col_expr(
                        jobs::Column::Attempts,
                        Expr::col(jobs::Column::Attempts).add(1),
                    )
                    .col_expr(jobs::Column::Progress, Expr::value(0));
            }
            JobStatus::Completed => {
                update = update
                    .col_expr(jobs::Column::CompletedAt, Expr::value(Some(now)))
                    .col_expr(jobs::Column::Progress, Expr::value(100));
            }
            JobStatus::Failed | JobStatus::Cancelled | JobStatus::Expired => {
                update = update.col_expr(jobs::Column::CompletedAt, Expr::value(Some(now)));
            }
            JobStatus::Pending => unreachable!("pending transition rejected above"),
        }
        let result = update.exec(&self.db).await.map_err(db_err)?;
        if result.rows_affected != 1 {
            return Err(DomainError::ConcurrencyConflict(format!(
                "Report job cannot transition from its current state to {status}"
            )));
        }
        Ok(())
    }

    async fn list_by_org(&self, org_id: Uuid, limit: u32) -> Result<Vec<ReportJob>, DomainError> {
        use sea_orm::QuerySelect;
        let models = jobs::Entity::find()
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.eq(jobs::REPORT_GENERATE_JOB_TYPE))
            .order_by_desc(jobs::Column::CreatedAt)
            .limit(limit as u64)
            .all(&self.db)
            .await
            .map_err(db_err)?;

        models.into_iter().map(report_job_from_shared).collect()
    }

    async fn list_pending(&self, limit: u32) -> Result<Vec<ReportJob>, DomainError> {
        let models = jobs::Entity::find()
            .filter(jobs::Column::JobType.eq(jobs::REPORT_GENERATE_JOB_TYPE))
            .filter(jobs::Column::Status.eq(JobStatus::Pending.to_string()))
            .order_by_asc(jobs::Column::CreatedAt)
            .limit(limit as u64)
            .all(&self.db)
            .await
            .map_err(db_err)?;
        models.into_iter().map(report_job_from_shared).collect()
    }

    async fn fail_stale_processing_before(
        &self,
        cutoff: chrono::DateTime<chrono::Utc>,
    ) -> Result<u32, DomainError> {
        let result = jobs::Entity::update_many()
            .col_expr(jobs::Column::Status, Expr::value("failed"))
            .col_expr(
                jobs::Column::CompletedAt,
                Expr::value(Some(chrono::Utc::now())),
            )
            .col_expr(
                jobs::Column::ErrorMessage,
                Expr::value(Some(
                    "Report worker heartbeat expired; submit the report again",
                )),
            )
            .col_expr(jobs::Column::UpdatedAt, Expr::value(chrono::Utc::now()))
            .filter(jobs::Column::JobType.eq(jobs::REPORT_GENERATE_JOB_TYPE))
            .filter(jobs::Column::Status.eq(JobStatus::Processing.to_string()))
            .filter(
                jobs::Column::StartedAt
                    .is_null()
                    .or(jobs::Column::StartedAt.lt(cutoff)),
            )
            .filter(
                jobs::Column::HeartbeatAt
                    .is_null()
                    .or(jobs::Column::HeartbeatAt.lt(cutoff)),
            )
            .exec(&self.db)
            .await
            .map_err(db_err)?;

        Ok(result.rows_affected as u32)
    }

    async fn heartbeat(&self, job_id: Uuid) -> Result<(), DomainError> {
        let result = jobs::Entity::update_many()
            .col_expr(
                jobs::Column::HeartbeatAt,
                Expr::value(Some(chrono::Utc::now())),
            )
            .col_expr(jobs::Column::UpdatedAt, Expr::value(chrono::Utc::now()))
            .filter(jobs::Column::Id.eq(job_id))
            .filter(jobs::Column::JobType.eq(jobs::REPORT_GENERATE_JOB_TYPE))
            .filter(jobs::Column::Status.eq(JobStatus::Processing.to_string()))
            .exec(&self.db)
            .await
            .map_err(db_err)?;
        if result.rows_affected != 1 {
            return Err(DomainError::ConcurrencyConflict(
                "Report job is no longer processing".into(),
            ));
        }
        Ok(())
    }

    async fn find_expired_completed_before(
        &self,
        cutoff: chrono::DateTime<chrono::Utc>,
        limit: u32,
    ) -> Result<Vec<(Uuid, String)>, DomainError> {
        let models = jobs::Entity::find()
            .filter(jobs::Column::JobType.eq(jobs::REPORT_GENERATE_JOB_TYPE))
            .filter(jobs::Column::Status.eq(JobStatus::Completed.to_string()))
            .filter(jobs::Column::CreatedAt.lt(cutoff))
            .order_by_asc(jobs::Column::CreatedAt)
            .limit(limit as u64)
            .all(&self.db)
            .await
            .map_err(db_err)?;

        Ok(models
            .into_iter()
            .filter_map(|model| {
                model
                    .result
                    .get("output_path")
                    .and_then(serde_json::Value::as_str)
                    .map(|path| (model.id, path.to_owned()))
            })
            .collect())
    }
}

fn report_job_from_shared(model: jobs::Model) -> Result<ReportJob, DomainError> {
    let payload = model.payload;
    let result = model.result;
    let uuid = |key: &str| -> Result<Uuid, DomainError> {
        payload
            .get(key)
            .and_then(serde_json::Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| DomainError::Internal(format!("Report job payload is missing {key}")))
    };
    let required_string = |key: &str| -> Result<String, DomainError> {
        payload
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| DomainError::Internal(format!("Report job payload is missing {key}")))
    };
    Ok(ReportJob {
        id: model.id,
        org_id: model.org_id,
        report_definition_id: uuid("report_definition_id")?,
        template_id: payload
            .get("template_id")
            .and_then(serde_json::Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok()),
        requested_by: model
            .requested_by
            .ok_or_else(|| DomainError::Internal("Report job has no requester".into()))?,
        report_code: required_string("report_code")?,
        parameters: payload
            .get("parameters")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({})),
        title: payload
            .get("title")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        selected_columns: payload
            .get("selected_columns")
            .and_then(serde_json::Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .collect()
            }),
        output_format: OutputFormat::from_str(&required_string("output_format")?),
        locale: ReportLocale::from_str(&required_string("locale")?),
        status: JobStatus::from_str(&model.status),
        output_path: result
            .get("output_path")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        output_size_bytes: result
            .get("output_size_bytes")
            .and_then(serde_json::Value::as_i64),
        error_message: model.error_message,
        created_at: model.created_at.into(),
        started_at: model.started_at.map(Into::into),
        completed_at: model.completed_at.map(Into::into),
    })
}

// ═══════════════════════════════════════════════════════════════
// AuditEventRepository
// ═══════════════════════════════════════════════════════════════

pub struct AuditEventRepoImpl {
    pub db: DatabaseConnection,
}

#[async_trait]
impl AuditEventRepository for AuditEventRepoImpl {
    async fn save(&self, event: &AuditEvent) -> Result<(), DomainError> {
        let active = audit_event::to_active_model(event);
        active.insert(&self.db).await.map_err(db_err)?;
        Ok(())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: AuditEventFilter,
    ) -> Result<Vec<AuditEvent>, DomainError> {
        let mut query = audit_event::Entity::find()
            .filter(audit_event::Column::OrgId.eq(org_id))
            .order_by_desc(audit_event::Column::CreatedAt)
            .order_by_desc(audit_event::Column::Id);
        if let Some(entity_type) = filter.entity_type {
            query = query.filter(audit_event::Column::EntityType.eq(entity_type));
        }
        if let Some(entity_id) = filter.entity_id {
            query = query.filter(audit_event::Column::EntityId.eq(entity_id));
        }
        if let Some(actor_id) = filter.actor_id {
            query = query.filter(audit_event::Column::ActorId.eq(actor_id));
        }
        if let Some(action) = filter.action {
            query = query.filter(audit_event::Column::Action.eq(action));
        }
        if let Some(org_unit_id) = filter.org_unit_id {
            query = query.filter(audit_event::Column::OrgUnitId.eq(org_unit_id));
        }
        if !filter.org_unit_ids.is_empty() {
            query = query.filter(audit_event::Column::OrgUnitId.is_in(filter.org_unit_ids));
        }
        if let Some(from_date) = filter.from_date {
            query = query.filter(audit_event::Column::CreatedAt.gte(from_date));
        }
        if let Some(to_date) = filter.to_date {
            query = query.filter(audit_event::Column::CreatedAt.lte(to_date));
        }
        query = query.limit(filter.limit.unwrap_or(100).clamp(1, 1000));
        if let Some(offset) = filter.offset {
            query = query.offset(offset);
        }

        let models = query.all(&self.db).await.map_err(db_err)?;
        Ok(models
            .into_iter()
            .map(|model| AuditEvent {
                id: model.id,
                org_id: model.org_id,
                actor_id: model.actor_id,
                actor_type: model.actor_type,
                action: model.action,
                entity_type: model.entity_type,
                entity_id: model.entity_id,
                org_unit_id: model.org_unit_id,
                request_id: model.request_id,
                source: model.source,
                changes: model.changes,
                metadata: model.metadata,
                created_at: model.created_at.into(),
            })
            .collect())
    }
}
