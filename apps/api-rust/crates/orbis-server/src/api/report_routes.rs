//! Report & Template routes — Template CRUD, Preview, Validation, Report Generation, Batch Print.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::header,
    response::IntoResponse,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_domain::entities::ai::{AiCustomReportRequest, AiCustomReportResponse};
use orbis_domain::entities::audit::AuditEventFilter;
use orbis_domain::entities::docforge_schema::{DocForgeCategory, DocForgeTableDef};
use orbis_domain::entities::report::*;
use orbis_domain::iam::permission::Permission;

// ═══════════════════════════════════════════════════════════════
// DTOs
// ═══════════════════════════════════════════════════════════════

#[derive(Serialize, ToSchema)]
pub struct TemplateDto {
    pub id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub description_ar: Option<String>,
    pub document_type: String,
    pub entity_type: String,
    pub status: String,
    pub version: i32,
    pub published_version: Option<i32>,
    pub page_size: String,
    pub page_width_mm: Option<f64>,
    pub page_height_mm: Option<f64>,
    pub orientation: String,
    pub margins_json: String,
    pub document_json: String,
    pub locale: String,
    pub master_template_id: Option<Uuid>,
    pub code: Option<String>,
    pub tags: Option<String>,
    pub is_system: bool,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub fn to_template_dto(t: ReportTemplate) -> TemplateDto {
    TemplateDto {
        id: t.id,
        name: t.name,
        name_ar: t.name_ar,
        description: t.description,
        description_ar: t.description_ar,
        document_type: t.document_type,
        entity_type: t.entity_type,
        status: t.status.to_string(),
        version: t.version,
        published_version: t.published_version,
        page_size: t.page_size,
        page_width_mm: t.page_width_mm,
        page_height_mm: t.page_height_mm,
        orientation: t.orientation,
        margins_json: t.margins_json,
        document_json: t.document_json,
        locale: t.locale,
        master_template_id: t.master_template_id,
        code: t.code,
        tags: t.tags,
        is_system: t.is_system,
        is_default: t.is_default,
        created_at: t.created_at,
        updated_at: t.updated_at,
    }
}

#[derive(Deserialize, ToSchema)]
pub struct CreateTemplateRequest {
    pub name: String,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub description_ar: Option<String>,
    pub document_type: String,
    pub entity_type: String,
    pub page_size: Option<String>,
    pub page_width_mm: Option<f64>,
    pub page_height_mm: Option<f64>,
    pub orientation: Option<String>,
    pub margins_json: Option<String>,
    pub document_json: Option<String>,
    pub locale: Option<String>,
    pub master_template_id: Option<Uuid>,
    pub code: Option<String>,
    pub tags: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateTemplateRequest {
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub description_ar: Option<String>,
    pub document_type: Option<String>,
    pub page_size: Option<String>,
    pub orientation: Option<String>,
    pub margins_json: Option<String>,
    pub document_json: Option<String>,
    pub is_default: Option<bool>,
}

#[derive(Serialize, ToSchema)]
pub struct TemplateVersionDto {
    pub id: Uuid,
    pub template_id: Uuid,
    pub version: i32,
    pub change_summary: Option<String>,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct TemplateBindingDto {
    pub id: Uuid,
    pub report_definition_id: Uuid,
    pub template_id: Uuid,
    pub locale: String,
    pub format: String,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateTemplateBindingRequest {
    pub template_id: Uuid,
    pub locale: String,
    pub format: String,
    pub is_default: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
pub struct PreviewTemplateRequest {
    pub document_json: String,
    pub context_data: serde_json::Value,
    pub locale: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct ValidateTemplateRequest {
    pub document_json: String,
}

#[derive(Serialize, ToSchema)]
pub struct ValidationResultDto {
    pub valid: bool,
    pub errors: Vec<ValidationIssueDto>,
    pub warnings: Vec<ValidationIssueDto>,
}

#[derive(Serialize, ToSchema)]
pub struct ValidationIssueDto {
    pub node_id: Option<String>,
    pub path: String,
    pub message: String,
    pub severity: String,
}

#[derive(Serialize, ToSchema)]
pub struct ReportDefinitionDto {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub name_ar: String,
    pub domain: String,
    pub category: String,
    pub description: Option<String>,
    pub description_ar: Option<String>,
    pub supported_formats: Vec<String>,
    pub parameters: Vec<ReportParameterDto>,
    pub required_permissions: Vec<String>,
    pub is_system: bool,
    pub is_active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_template_code: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct ReportParameterDto {
    pub key: String,
    pub label: String,
    pub label_ar: String,
    pub param_type: String,
    pub required: bool,
    pub entity_type: Option<String>,
}

fn report_definition_to_dto(
    d: orbis_domain::entities::report::ReportDefinition,
) -> ReportDefinitionDto {
    let default_template_code =
        orbis_infra::repositories::report_catalog::default_template_code_for_report(&d.code)
            .map(str::to_string);
    ReportDefinitionDto {
        id: d.id,
        code: d.code,
        name: d.name,
        name_ar: d.name_ar,
        domain: d.domain.to_string(),
        category: d.category.to_string(),
        description: d.description,
        description_ar: d.description_ar,
        supported_formats: d
            .supported_formats
            .iter()
            .map(|format| format.to_string())
            .collect(),
        parameters: d
            .parameters
            .into_iter()
            .map(|parameter| ReportParameterDto {
                key: parameter.key,
                label: parameter.label,
                label_ar: parameter.label_ar,
                param_type: serde_json::to_value(&parameter.param_type)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                required: parameter.required,
                entity_type: parameter.entity_type,
            })
            .collect(),
        required_permissions: d.required_permissions,
        is_system: d.is_system,
        is_active: d.is_active,
        default_template_code,
    }
}

#[derive(Deserialize, ToSchema)]
pub struct GenerateReportRequest {
    pub report_code: String,
    pub format: Option<String>,
    pub parameters: Option<serde_json::Value>,
    pub locale: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct GenerateReportResponse {
    pub job_id: Uuid,
    pub status: String,
}

#[derive(Serialize, ToSchema)]
pub struct ReportJobStatusResponse {
    pub job_id: Uuid,
    pub status: String,
    pub output_size_bytes: Option<i64>,
    pub error_message: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct CancelReportResponse {
    pub job_id: Uuid,
    pub cancel_requested: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BatchPrintRequest {
    pub scope: Option<ExtractionScope>,
    pub preview_limit: Option<usize>,
    pub template_id: Option<Uuid>,
    pub title: Option<String>,
    pub report_code: Option<String>,
    pub parameters: Option<serde_json::Value>,
    pub batch_config: serde_json::Value,
    pub entity_type: Option<String>,
    pub entity_ids: Option<Vec<Uuid>>,
    pub source_key: Option<String>,
    pub locale: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct RevertVersionRequest {
    pub version: i32,
}

#[derive(Deserialize, IntoParams)]
pub struct ListTemplatesQuery {
    pub document_type: Option<String>,
    pub entity_type: Option<String>,
    pub status: Option<String>,
}

#[derive(Deserialize, IntoParams)]
pub struct ListReportDefinitionsQuery {
    pub domain: Option<String>,
    pub category: Option<String>,
}

// ═══════════════════════════════════════════════════════════════
// HANDLERS
// ═══════════════════════════════════════════════════════════════

#[utoipa::path(
    get,
    path = "/api/v1/templates",
    tag = "Report",
    params(ListTemplatesQuery),
    responses((status = 200, body = Vec<TemplateDto>)),
    security(("bearer" = []))
)]
pub async fn list_templates(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListTemplatesQuery>,
) -> Result<Json<ApiResponse<Vec<TemplateDto>>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateRead)
        .await?;
    let items = state
        .report_template_repo
        .list_by_org(
            ctx.tenant_id,
            query.status.as_deref(),
            query.document_type.as_deref(),
            query.entity_type.as_deref(),
        )
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let dtos: Vec<TemplateDto> = items.into_iter().map(to_template_dto).collect();
    Ok(ApiResponse::ok_with_id(dtos, ctx.request_id))
}

#[utoipa::path(
    post,
    path = "/api/v1/templates",
    tag = "Report",
    request_body = CreateTemplateRequest,
    responses((status = 201, body = TemplateDto)),
    security(("bearer" = []))
)]
pub async fn create_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateTemplateRequest>,
) -> Result<Json<ApiResponse<TemplateDto>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateWrite)
        .await?;

    let template = ReportTemplate {
        id: Uuid::new_v4(),
        org_id: ctx.tenant_id,
        name: req.name,
        name_ar: req.name_ar,
        description: req.description,
        description_ar: req.description_ar,
        document_type: req.document_type,
        entity_type: req.entity_type,
        status: TemplateStatus::Draft,
        version: 1,
        published_version: None,
        page_size: req.page_size.unwrap_or_else(|| "A4".into()),
        page_width_mm: req.page_width_mm,
        page_height_mm: req.page_height_mm,
        orientation: req.orientation.unwrap_or_else(|| "portrait".into()),
        margins_json: req.margins_json.unwrap_or_else(|| "{}".into()),
        document_json: req.document_json.unwrap_or_else(|| "{}".into()),
        locale: req.locale.unwrap_or_else(|| "ar".into()),
        master_template_id: req.master_template_id,
        code: req.code,
        tags: req.tags,
        is_system: false,
        is_default: false,
        created_by: ctx.actor.id().unwrap_or_default(),
        created_at: Utc::now(),
        updated_at: Utc::now(),
        deleted_at: None,
        published_at: None,
        published_by: None,
    };

    state
        .report_service
        .save_template(&template)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    Ok(ApiResponse::ok_with_id(
        to_template_dto(template),
        ctx.request_id,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/templates/{id}",
    tag = "Report",
    responses((status = 200, body = TemplateDto)),
    security(("bearer" = []))
)]
pub async fn get_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<TemplateDto>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(
            &ctx,
            orbis_domain::iam::permission::Permission::TemplateRead,
        )
        .await?;
    let t = state
        .report_service
        .get_template(id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("Template not found"))?;

    if t.org_id != ctx.tenant_id {
        return Err(ApiError::not_found("Template not found"));
    }

    Ok(ApiResponse::ok_with_id(to_template_dto(t), ctx.request_id))
}

#[utoipa::path(
    put,
    path = "/api/v1/templates/{id}",
    tag = "Report",
    request_body = UpdateTemplateRequest,
    responses((status = 200, body = TemplateDto)),
    security(("bearer" = []))
)]
pub async fn update_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateTemplateRequest>,
) -> Result<Json<ApiResponse<TemplateDto>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateWrite)
        .await?;
    let mut template = state
        .report_template_repo
        .find_by_id(id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("Template not found"))?;

    if template.org_id != ctx.tenant_id {
        return Err(ApiError::forbidden(
            "Template belongs to another organization",
        ));
    }

    if let Some(name) = req.name {
        template.name = name;
    }
    if let Some(name_ar) = req.name_ar {
        template.name_ar = Some(name_ar);
    }
    if let Some(desc) = req.description {
        template.description = Some(desc);
    }
    if let Some(desc_ar) = req.description_ar {
        template.description_ar = Some(desc_ar);
    }
    if let Some(doc_type) = req
        .document_type
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        template.document_type = doc_type;
    }
    if let Some(doc) = req.document_json {
        template.document_json = doc;
    }
    if let Some(ps) = req.page_size {
        template.page_size = ps;
    }
    if let Some(ori) = req.orientation {
        template.orientation = ori;
    }
    if let Some(mar) = req.margins_json {
        template.margins_json = mar;
    }
    template.updated_at = Utc::now();

    state
        .report_service
        .save_template(&template)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    if req.is_default == Some(true) {
        template = state
            .report_service
            .set_default_template(&ctx, id)
            .await
            .map_err(|e| ApiError::bad_request(e.to_string()))?;
    }

    Ok(ApiResponse::ok_with_id(
        to_template_dto(template),
        ctx.request_id,
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/templates/{id}",
    tag = "Report",
    responses((status = 204, description = "Delete template")),
    security(("bearer" = []))
)]
pub async fn delete_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<axum::http::StatusCode, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateDelete)
        .await?;
    state
        .report_service
        .delete_template(&ctx, id)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/templates/{id}/publish",
    tag = "Report",
    responses((status = 200, body = TemplateDto)),
    security(("bearer" = []))
)]
pub async fn publish_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<TemplateDto>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplatePublish)
        .await?;
    let template = state
        .report_service
        .publish_template(&ctx, id)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    Ok(ApiResponse::ok_with_id(
        to_template_dto(template),
        ctx.request_id,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/templates/{id}/archive",
    tag = "Report",
    responses((status = 204, description = "Archive template")),
    security(("bearer" = []))
)]
pub async fn archive_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<axum::http::StatusCode, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateWrite)
        .await?;
    state
        .report_service
        .archive_template(&ctx, id)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/templates/{id}/versions",
    tag = "Report",
    responses((status = 200, body = Vec<TemplateVersionDto>)),
    security(("bearer" = []))
)]
pub async fn get_template_versions(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<TemplateVersionDto>>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateRead)
        .await?;
    let versions = state
        .report_template_repo
        .find_versions(id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let dtos = versions
        .into_iter()
        .map(|v| TemplateVersionDto {
            id: v.id,
            template_id: v.template_id,
            version: v.version,
            change_summary: v.change_summary,
            created_by: v.created_by.to_string(),
            created_at: v.created_at,
        })
        .collect();

    Ok(ApiResponse::ok_with_id(dtos, ctx.request_id))
}

#[utoipa::path(
    post,
    path = "/api/v1/templates/{id}/revert",
    tag = "Report",
    request_body = RevertVersionRequest,
    responses((status = 200, body = TemplateDto)),
    security(("bearer" = []))
)]
pub async fn revert_template_version(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<RevertVersionRequest>,
) -> Result<Json<ApiResponse<TemplateDto>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateWrite)
        .await?;
    let template = state
        .report_service
        .revert_template_version(&ctx, id, req.version)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    Ok(ApiResponse::ok_with_id(
        to_template_dto(template),
        ctx.request_id,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/templates/preview",
    tag = "Report",
    request_body = PreviewTemplateRequest,
    responses((status = 200, body = Vec<u8>)),
    security(("bearer" = []))
)]
pub async fn preview_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<PreviewTemplateRequest>,
) -> Result<impl IntoResponse, ApiError> {
    state
        .permission_checker
        .check(&auth.0, Permission::TemplateRead)
        .await?;
    use docforge_engine::layout::engine::LayoutEngine;
    use docforge_engine::model::document::TemplateDocument;
    use docforge_engine::render::font_cache::FontCache;
    use docforge_engine::render::pdf_renderer::{PdfRenderConfig, render_to_pdf};

    let mut doc: TemplateDocument = serde_json::from_str(&req.document_json)
        .map_err(|e| ApiError::bad_request(format!("Invalid template JSON: {}", e)))?;
    let mut context_data = req.context_data;

    orbis_infra::adapters::report_adapter::resolve_template_image_assets(
        &auth.0,
        &state.file_storage_service,
        &mut doc,
    )
    .await;
    orbis_infra::adapters::report_adapter::resolve_context_image_urls(
        &auth.0,
        &state.file_storage_service,
        std::slice::from_mut(&mut context_data),
    )
    .await;

    let fonts = FontCache::with_system_fonts();
    let layout_engine = LayoutEngine::new(&fonts);
    let layout = layout_engine
        .layout(&doc, &context_data)
        .map_err(|e| ApiError::bad_request(format!("Layout error: {}", e)))?;

    let config = PdfRenderConfig {
        title: Some(doc.meta.name.clone()),
        ..Default::default()
    };

    let pdf_output = render_to_pdf(&layout, &fonts, &config)
        .map_err(|e| ApiError::internal(format!("PDF render error: {}", e)))?;

    Ok((
        [(header::CONTENT_TYPE, "application/pdf")],
        pdf_output.bytes,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/templates/validate",
    tag = "Report",
    request_body = ValidateTemplateRequest,
    responses((status = 200, body = ValidationResultDto)),
    security(("bearer" = []))
)]
pub async fn validate_template(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ValidateTemplateRequest>,
) -> Result<Json<ApiResponse<ValidationResultDto>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateRead)
        .await?;
    let parse_result: Result<docforge_engine::model::document::TemplateDocument, _> =
        serde_json::from_str(&req.document_json);

    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    match parse_result {
        Ok(doc) => {
            if doc.meta.name.is_empty() {
                warnings.push(ValidationIssueDto {
                    node_id: None,
                    path: "meta.name".into(),
                    message: "Template name is empty".into(),
                    severity: "warning".into(),
                });
            }
            if doc.meta.page_setup.margins.top < 0.0
                || doc.meta.page_setup.margins.bottom < 0.0
                || doc.meta.page_setup.margins.left < 0.0
                || doc.meta.page_setup.margins.right < 0.0
            {
                errors.push(ValidationIssueDto {
                    node_id: None,
                    path: "meta.page_setup.margins".into(),
                    message: "Page margins cannot be negative".into(),
                    severity: "error".into(),
                });
            }
        }
        Err(e) => {
            errors.push(ValidationIssueDto {
                node_id: None,
                path: "".into(),
                message: format!("Invalid template JSON: {}", e),
                severity: "error".into(),
            });
        }
    }

    Ok(ApiResponse::ok_with_id(
        ValidationResultDto {
            valid: errors.is_empty(),
            errors,
            warnings,
        },
        ctx.request_id,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/report-definitions",
    tag = "Report",
    params(ListReportDefinitionsQuery),
    responses((status = 200, description = "List report definitions", body = Vec<ReportDefinitionDto>)),
    security(("bearer" = []))
)]
pub async fn list_report_definitions(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListReportDefinitionsQuery>,
) -> Result<Json<ApiResponse<Vec<ReportDefinitionDto>>>, ApiError> {
    let ctx = auth.0;
    require_any_permission(
        &state,
        &ctx,
        &[
            Permission::ReportRead,
            Permission::ExportData,
            Permission::TemplateRead,
        ],
    )
    .await?;
    let items = state
        .report_definition_repo
        .list_by_org(
            ctx.tenant_id,
            query.domain.as_deref(),
            query.category.as_deref(),
        )
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let dtos = items.into_iter().map(report_definition_to_dto).collect();

    Ok(ApiResponse::ok_with_id(dtos, ctx.request_id))
}

#[utoipa::path(
    get,
    path = "/api/v1/report-definitions/{code}",
    tag = "Report",
    responses((status = 200, description = "Get report definition", body = ReportDefinitionDto)),
    security(("bearer" = []))
)]
pub async fn get_report_definition(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(code): Path<String>,
) -> Result<Json<ApiResponse<ReportDefinitionDto>>, ApiError> {
    let ctx = auth.0;
    require_any_permission(
        &state,
        &ctx,
        &[
            Permission::ReportRead,
            Permission::ExportData,
            Permission::TemplateRead,
        ],
    )
    .await?;
    let d = state
        .report_definition_repo
        .find_by_code(ctx.tenant_id, &code)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("Report definition not found"))?;

    Ok(ApiResponse::ok_with_id(
        report_definition_to_dto(d),
        ctx.request_id,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/report-definitions/{definition_id}/bindings",
    tag = "Report",
    responses((status = 200, description = "List template bindings", body = Vec<TemplateBindingDto>)),
    security(("bearer" = []))
)]
pub async fn list_template_bindings(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(definition_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<TemplateBindingDto>>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateRead)
        .await?;
    let definition = state
        .report_definition_repo
        .find_by_id(definition_id)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?
        .filter(|definition| definition.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found("Report definition not found"))?;
    if !definition.is_active {
        return Err(ApiError::bad_request("Report definition is inactive"));
    }

    let items = state
        .report_template_repo
        .find_bindings_by_definition(definition_id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let dtos = items
        .into_iter()
        .map(|b| TemplateBindingDto {
            id: b.id,
            report_definition_id: b.report_definition_id,
            template_id: b.template_id,
            locale: b.locale,
            format: b.format.to_string(),
            is_default: b.is_default,
            created_at: b.created_at,
        })
        .collect();

    Ok(ApiResponse::ok_with_id(dtos, ctx.request_id))
}

#[utoipa::path(
    post,
    path = "/api/v1/report-definitions/{definition_id}/bindings",
    tag = "Report",
    request_body = CreateTemplateBindingRequest,
    responses((status = 201, description = "Create template binding", body = TemplateBindingDto)),
    security(("bearer" = []))
)]
pub async fn create_template_binding(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(definition_id): Path<Uuid>,
    Json(req): Json<CreateTemplateBindingRequest>,
) -> Result<Json<ApiResponse<TemplateBindingDto>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::TemplateWrite)
        .await?;
    let definition = state
        .report_definition_repo
        .find_by_id(definition_id)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?
        .filter(|definition| definition.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found("Report definition not found"))?;
    if !definition.is_active {
        return Err(ApiError::bad_request("Report definition is inactive"));
    }

    let format = OutputFormat::from_str(&req.format);
    if !definition.supported_formats.contains(&format) {
        return Err(ApiError::bad_request(
            "The report does not support the selected output format",
        ));
    }
    let template = state
        .report_template_repo
        .find_by_id(req.template_id)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?
        .filter(|template| {
            template.org_id == ctx.tenant_id
                && template.status == TemplateStatus::Published
                && template.deleted_at.is_none()
                && orbis_domain::entities::report::is_report_template_document_type(
                    &template.document_type,
                )
        })
        .ok_or_else(|| ApiError::not_found("Published report template not found"))?;
    let existing = state
        .report_template_repo
        .find_binding(definition_id, &req.locale, &format)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    let (binding_id, created_at) = existing.map_or_else(
        || (Uuid::new_v4(), Utc::now()),
        |binding| (binding.id, binding.created_at),
    );
    let binding = ReportTemplateBinding {
        id: binding_id,
        report_definition_id: definition_id,
        template_id: template.id,
        locale: req.locale,
        format,
        is_default: req.is_default.unwrap_or(false),
        created_at,
    };

    state
        .report_template_repo
        .save_binding(&binding)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;

    Ok(ApiResponse::ok_with_id(
        TemplateBindingDto {
            id: binding.id,
            report_definition_id: binding.report_definition_id,
            template_id: binding.template_id,
            locale: binding.locale,
            format: binding.format.to_string(),
            is_default: binding.is_default,
            created_at: binding.created_at,
        },
        ctx.request_id,
    ))
}

fn coerce_report_parameter_value(value: serde_json::Value) -> Result<ParamValue, ApiError> {
    match value {
        serde_json::Value::Null => Err(ApiError::bad_request(
            "Report parameter value cannot be null",
        )),
        serde_json::Value::String(s) => Ok(ParamValue::Text(s)),
        serde_json::Value::Bool(b) => Ok(ParamValue::Boolean(b)),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(ParamValue::Integer(i))
            } else if let Some(f) = n.as_f64() {
                Ok(ParamValue::Decimal(f))
            } else {
                Err(ApiError::bad_request(
                    "Unsupported numeric report parameter value",
                ))
            }
        }
        serde_json::Value::Array(items) => {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                let value = match item {
                    serde_json::Value::String(s) => s,
                    _ => {
                        return Err(ApiError::bad_request(
                            "Report parameter id list must contain only strings",
                        ));
                    }
                };
                values.push(value);
            }
            Ok(ParamValue::IdList(values))
        }
        serde_json::Value::Object(mut obj) => {
            if let Some(kind) = obj.get("type").and_then(|value| value.as_str()) {
                match kind {
                    "date_range" | "dateRange" => {
                        let from = obj
                            .remove("from")
                            .and_then(|value| value.as_str().map(str::to_owned))
                            .ok_or_else(|| {
                                ApiError::bad_request(
                                    "date_range parameter requires a 'from' string",
                                )
                            })?;
                        let to = obj
                            .remove("to")
                            .and_then(|value| value.as_str().map(str::to_owned))
                            .ok_or_else(|| {
                                ApiError::bad_request("date_range parameter requires a 'to' string")
                            })?;
                        Ok(ParamValue::DateRange { from, to })
                    }
                    _ => Ok(ParamValue::Text(serde_json::to_string(&obj).map_err(
                        |error| {
                            ApiError::bad_request(format!(
                                "Failed to coerce report parameter object: {error}"
                            ))
                        },
                    )?)),
                }
            } else if obj.contains_key("from") || obj.contains_key("to") {
                let from = obj
                    .remove("from")
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_default();
                let to = obj
                    .remove("to")
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_default();
                Ok(ParamValue::DateRange { from, to })
            } else {
                Ok(ParamValue::Text(serde_json::to_string(&obj).map_err(
                    |error| {
                        ApiError::bad_request(format!(
                            "Failed to coerce report parameter object: {error}"
                        ))
                    },
                )?))
            }
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/reports/generate",
    tag = "Report",
    request_body = GenerateReportRequest,
    responses((status = 200, description = "Generate report", body = GenerateReportResponse)),
    security(("bearer" = []))
)]
pub async fn generate_report(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<GenerateReportRequest>,
) -> Result<Json<ApiResponse<GenerateReportResponse>>, ApiError> {
    let ctx = auth.0;

    let params: HashMap<String, ParamValue> = req
        .parameters
        .map(|value| match value {
            serde_json::Value::Object(object) => object
                .into_iter()
                .map(|(key, value)| coerce_report_parameter_value(value).map(|value| (key, value)))
                .collect::<Result<HashMap<_, _>, _>>(),
            _ => Err(ApiError::bad_request("Report parameters must be an object")),
        })
        .unwrap_or_else(|| Ok(HashMap::new()))?;

    let output_format = req
        .format
        .map(|f| OutputFormat::from_str(&f))
        .unwrap_or(OutputFormat::Pdf);

    let locale = req
        .locale
        .map(|l| ReportLocale::from_str(&l))
        .unwrap_or(ReportLocale::Ar);

    let input = orbis_app::services::GenerateReportInput {
        report_code: req.report_code,
        parameters: params,
        output_format,
        locale,
        title: None,
        selected_columns: None,
        template_id: None,
    };

    check_report_permissions(&state, &ctx, &input.report_code).await?;
    let job = state
        .report_service
        .enqueue_report(&ctx, input)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    Ok(ApiResponse::ok_with_id(
        GenerateReportResponse {
            job_id: job.id,
            status: job.status.to_string(),
        },
        ctx.request_id,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/reports/custom",
    tag = "Report",
    request_body = AiCustomReportRequest,
    responses((status = 200, description = "Create a confirmed custom report job", body = AiCustomReportResponse)),
    security(("bearer" = []))
)]
pub async fn create_custom_report(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(request): Json<AiCustomReportRequest>,
) -> Result<Json<ApiResponse<AiCustomReportResponse>>, ApiError> {
    let ctx = auth.0;
    require_any_permission(
        &state,
        &ctx,
        &[Permission::ReportCustomCreate, Permission::ExportData],
    )
    .await?;
    let response = state
        .ai_service
        .create_custom_report(&ctx, request)
        .await
        .map_err(ApiError::from)?;
    Ok(ApiResponse::ok_with_id(response, ctx.request_id))
}

#[utoipa::path(
    get,
    path = "/api/v1/reports/jobs/{id}/status",
    tag = "Report",
    responses((status = 200, description = "Get report job status", body = ReportJobStatusResponse)),
    security(("bearer" = []))
)]
pub async fn get_report_job_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ReportJobStatusResponse>>, ApiError> {
    let ctx = auth.0;
    let job = state
        .report_job_repo
        .find_by_id(id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("Report job not found"))?;
    ensure_report_job_owner(&ctx, &job)?;
    check_report_permissions(&state, &ctx, &job.report_code).await?;

    Ok(ApiResponse::ok_with_id(
        ReportJobStatusResponse {
            job_id: job.id,
            status: job.status.to_string(),
            output_size_bytes: job.output_size_bytes,
            error_message: job.error_message,
        },
        ctx.request_id,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/reports/jobs/{id}/cancel",
    tag = "Report",
    responses((status = 200, description = "Request report cancellation", body = CancelReportResponse)),
    security(("bearer" = []))
)]
pub async fn cancel_report_job(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<CancelReportResponse>>, ApiError> {
    let ctx = auth.0;
    let job = state
        .report_job_repo
        .find_by_id(id)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?
        .ok_or_else(|| ApiError::not_found("Report job not found"))?;
    ensure_report_job_owner(&ctx, &job)?;
    check_report_permissions(&state, &ctx, &job.report_code).await?;
    if !matches!(&job.status, JobStatus::Pending | JobStatus::Processing) {
        return Err(ApiError::bad_request(
            "Only pending or processing reports can be cancelled",
        ));
    }
    let cancel_requested = state
        .report_service
        .cancel_report(id)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    if !cancel_requested {
        return Err(ApiError::bad_request(
            "The report worker is no longer active; refresh the report status",
        ));
    }

    Ok(ApiResponse::ok_with_id(
        CancelReportResponse {
            job_id: id,
            cancel_requested: true,
        },
        ctx.request_id,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/reports/jobs/{id}/download",
    tag = "Report",
    responses((status = 200, description = "Download report file", body = Vec<u8>)),
    security(("bearer" = []))
)]
pub async fn download_report_file(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let ctx = auth.0;
    let job = state
        .report_job_repo
        .find_by_id(id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("Report job not found"))?;
    ensure_report_job_owner(&ctx, &job)?;
    check_report_permissions(&state, &ctx, &job.report_code).await?;

    if job.status.to_string() != "completed" {
        return Err(ApiError::bad_request(
            "Report generation is not completed yet",
        ));
    }

    let file_path = job
        .output_path
        .ok_or_else(|| ApiError::not_found("Report file path missing"))?;

    if report_download_expired(job.created_at, Utc::now()) {
        let extension = std::path::Path::new(&file_path)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();
        let staging_path =
            std::path::Path::new(&file_path).with_extension(format!("{extension}.part"));
        for path in [std::path::Path::new(&file_path), staging_path.as_path()] {
            match tokio::fs::remove_file(path).await {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(ApiError::internal(error.to_string())),
            }
        }
        state
            .report_job_repo
            .update_status(
                job.id,
                &JobStatus::Expired,
                None,
                None,
                Some("Report download has expired".into()),
            )
            .await
            .map_err(|error| ApiError::internal(error.to_string()))?;
        return Err(ApiError::not_found("Report download has expired"));
    }

    let bytes = tokio::fs::read(&file_path)
        .await
        .map_err(|e| ApiError::internal(format!("Failed to read report file: {}", e)))?;

    let ext = std::path::Path::new(&file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin");
    let safe_code: String = job
        .report_code
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let date_stamp = job.created_at.format("%Y-%m-%d");
    let disposition = format!(
        "attachment; filename=\"{}-{}.{}\"",
        safe_code.trim_matches('-'),
        date_stamp,
        ext
    );

    Ok((
        [
            (
                header::CONTENT_TYPE,
                job.output_format.mime_type().to_string(),
            ),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        bytes,
    ))
}

async fn require_any_permission(
    state: &AppState,
    ctx: &orbis_app::context::RequestContext,
    perms: &[Permission],
) -> Result<(), ApiError> {
    for perm in perms {
        if state
            .permission_checker
            .check(ctx, perm.clone())
            .await
            .is_ok()
        {
            return Ok(());
        }
    }
    state
        .permission_checker
        .check(
            ctx,
            perms.first().unwrap_or(&Permission::ExportData).clone(),
        )
        .await?;
    Ok(())
}

pub(super) async fn check_report_permissions(
    state: &AppState,
    ctx: &orbis_app::context::RequestContext,
    report_code: &str,
) -> Result<(), ApiError> {
    if let Some(user_id) = ctx.actor.id() {
        if state
            .permission_checker
            .get_org_unit_scope(user_id, ctx.tenant_id)
            .await?
            .is_some()
        {
            return Err(ApiError::forbidden(
                "Report export is unavailable for users restricted to organizational units",
            ));
        }
    }
    require_any_permission(
        state,
        ctx,
        &[
            Permission::ExportData,
            Permission::TemplateGenerateSingle,
            Permission::FinanceReport,
        ],
    )
    .await?;
    let definition = state
        .report_service
        .get_report_by_code(ctx.tenant_id, report_code)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?
        .ok_or_else(|| ApiError::not_found("Report definition not found"))?;
    match definition.domain {
        ReportDomain::Finance => {
            require_any_permission(
                state,
                ctx,
                &[Permission::FinanceRead, Permission::FinanceReport],
            )
            .await?;
        }
        ReportDomain::Academic => {
            require_any_permission(
                state,
                ctx,
                &[Permission::GradeReport, Permission::GradeRead],
            )
            .await?;
        }
        ReportDomain::Exam => {
            require_any_permission(
                state,
                ctx,
                &[Permission::ExamSessionRead, Permission::GradeRead],
            )
            .await?;
        }
        ReportDomain::Attendance => {
            require_any_permission(
                state,
                ctx,
                &[Permission::AttendanceReport, Permission::AttendanceRead],
            )
            .await?;
        }
        ReportDomain::Student | ReportDomain::Admission => {
            state
                .permission_checker
                .check(ctx, Permission::StudentRead)
                .await?;
        }
        ReportDomain::Staff | ReportDomain::Hr => {
            require_any_permission(
                state,
                ctx,
                &[Permission::EmployeeRead, Permission::EmployeeReport],
            )
            .await?;
        }
        ReportDomain::Document => {
            state
                .permission_checker
                .check(ctx, Permission::DocumentRead)
                .await?;
        }
        ReportDomain::Organization | ReportDomain::Administration => {
            require_any_permission(
                state,
                ctx,
                &[Permission::OrganizationRead, Permission::StudentRead],
            )
            .await?;
        }
        ReportDomain::System => {
            require_any_permission(
                state,
                ctx,
                &[Permission::AuditRead, Permission::OrganizationRead],
            )
            .await?;
        }
    }
    match report_code {
        "rep.exam.secret-marking-roster" => {
            state
                .permission_checker
                .check(ctx, Permission::GradeWrite)
                .await?;
        }
        "rep.exam.control-grade-sheet" => {
            state
                .permission_checker
                .check(ctx, Permission::GradeRead)
                .await?;
            state
                .permission_checker
                .check(ctx, Permission::SecretNumberReveal)
                .await?;
        }
        "rep.exam.secret-grade-sheet"
        | "rep.exam.reconciliation-audit"
        | "rep.exam.unattended-log" => {
            state
                .permission_checker
                .check(ctx, Permission::GradeRead)
                .await?;
        }
        "rep.exam.secret-mapping" => {
            state
                .permission_checker
                .check(ctx, Permission::SecretNumberReveal)
                .await?;
        }
        _ => {}
    }
    Ok(())
}

fn ensure_report_job_owner(
    ctx: &orbis_app::context::RequestContext,
    job: &ReportJob,
) -> Result<(), ApiError> {
    if job.org_id != ctx.tenant_id || ctx.actor.id() != Some(job.requested_by) {
        return Err(ApiError::not_found("Report job not found"));
    }
    Ok(())
}

fn report_download_expired(created_at: chrono::DateTime<Utc>, now: chrono::DateTime<Utc>) -> bool {
    now - created_at > chrono::Duration::hours(24)
}

#[utoipa::path(
    post,
    path = "/api/v1/reports/batch-print",
    tag = "Report",
    request_body = BatchPrintRequest,
    responses((status = 200, description = "Multi-up PDF", content(("application/pdf" = Vec<u8>)))),
    security(("bearer" = []))
)]
pub async fn batch_print(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BatchPrintRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let started = std::time::Instant::now();
    let ctx = auth.0.clone();
    let org_context = tokio::sync::OnceCell::new();
    let resolve_org = || state.report_org_context_resolver.resolve(ctx.tenant_id);
    let mut config: docforge_engine::layout::multi_up::MultiUpConfig =
        serde_json::from_value(req.batch_config)
            .map_err(|e| ApiError::bad_request(format!("Invalid batch config: {}", e)))?;

    let locale = req
        .locale
        .as_deref()
        .map(ReportLocale::from_str)
        .unwrap_or_default();
    let req_locale = req.locale.clone();
    let raw_parameters = req.parameters.clone();
    let mut title = req.title.clone();
    if req.source_key.is_some() && req.report_code.is_some() {
        return Err(ApiError::bad_request(
            "Select a report or a document source",
        ));
    }
    if req.scope.is_some() && req.report_code.is_none() {
        return Err(ApiError::bad_request(
            "A report scope requires a report code",
        ));
    }
    let mut contexts: Option<Vec<serde_json::Value>> = None;
    let mut document_json: Option<String> = None;

    let explicit_template = if let Some(template_id) = req.template_id {
        let template = state
            .report_template_repo
            .find_by_id(template_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Print template not found"))?;
        validate_batch_template(&template, ctx.tenant_id)?;
        Some(template)
    } else {
        None
    };
    let preprinted_a4 = explicit_template
        .as_ref()
        .and_then(|template| template.code.as_deref())
        == Some(orbis_infra::repositories::template_catalog::YEMEN_PREPRINTED_CERTIFICATE);

    if let Some(report_code) = req.report_code.as_deref() {
        let certificate_mode = super::manual_sheets::certificate_report_mode(report_code);
        if certificate_mode.is_some() && req.scope.is_some() {
            // Scoped certificates follow the same authorization as certificate archives.
            state
                .permission_checker
                .check(&ctx, Permission::GradeRead)
                .await?;
        } else {
            check_report_permissions(&state, &ctx, report_code).await?;
        }
        let definition = state
            .report_definition_repo
            .find_by_code(ctx.tenant_id, report_code)
            .await
            .map_err(|error| ApiError::internal(error.to_string()))?
            .ok_or_else(|| ApiError::not_found("Report definition not found"))?;
        if !definition.is_active {
            return Err(ApiError::bad_request(
                "This report is unavailable for printing",
            ));
        }
        let parameters: HashMap<String, ParamValue> = req
            .parameters
            .map(|value| match value {
                serde_json::Value::Object(object) => object
                    .into_iter()
                    .map(|(key, value)| {
                        coerce_report_parameter_value(value).map(|value| (key, value))
                    })
                    .collect::<Result<HashMap<_, _>, _>>(),
                _ => Err(ApiError::bad_request("Report parameters must be an object")),
            })
            .transpose()?
            .unwrap_or_default();
        if let Some(mode) = certificate_mode {
            let scope = req
                .scope
                .clone()
                .unwrap_or_else(|| ExtractionScope::from_legacy_params(&parameters));
            let resolved = super::manual_sheets::resolve_print_scope(&state, &auth, &scope).await?;
            let sections = super::manual_sheets::certificate_sections(&state, &resolved).await?;
            let period_param = |key: &str| -> Result<Option<Uuid>, ApiError> {
                parameters
                    .get(key)
                    .map(|value| {
                        value
                            .as_str()
                            .and_then(|id| Uuid::parse_str(id).ok())
                            .ok_or_else(|| ApiError::bad_request(format!("Invalid {key}")))
                    })
                    .transpose()
            };
            let request = super::assessment_routes::ClassCertificateContextsRequest {
                mode: Some(mode.into()),
                period_id: period_param("period_id")?,
                year_id: period_param("year_id")?,
                student_ids: (!resolved.student_ids.is_empty()).then_some(resolved.student_ids),
                locale: req_locale.clone(),
            };
            let limit = req.preview_limit.map(|limit| limit.clamp(1, 100));
            let mut rows = Vec::new();
            for section in sections {
                let result = super::assessment_routes::resolve_class_certificate_contexts(
                    &state,
                    &ctx,
                    section.id,
                    request.clone(),
                )
                .await?;
                let remaining = limit.map_or(usize::MAX, |limit| limit - rows.len());
                rows.extend(result.contexts.into_iter().take(remaining));
                if limit.is_some_and(|limit| rows.len() >= limit) {
                    break;
                }
            }
            if rows.is_empty() {
                return Err(ApiError::bad_request(
                    "No student certificates found for the selected period/sections",
                ));
            }
            contexts = Some(rows);
        } else {
            let org_context = org_context
                .get_or_try_init(resolve_org)
                .await
                .map_err(|error| ApiError::internal(error.to_string()))?;
            let mut effective_report_code = report_code.to_owned();
            let mut effective_provider_key = definition.data_provider_key.clone();
            if let Some(template) = explicit_template.as_ref() {
                title = Some(template.name.clone());
                document_json = Some(published_template_document(&state, template).await?);

                use orbis_infra::models::report::{report_definition, report_template_binding};
                use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

                if let Ok(Some(binding)) = report_template_binding::Entity::find()
                    .filter(report_template_binding::Column::TemplateId.eq(template.id))
                    .one(&state.db)
                    .await
                    && let Ok(Some(bound_def)) =
                        report_definition::Entity::find_by_id(binding.report_definition_id)
                            .one(&state.db)
                            .await
                    && bound_def.org_id == ctx.tenant_id
                    && bound_def.is_active
                    && bound_def.code != effective_report_code
                {
                    check_report_permissions(&state, &ctx, &bound_def.code).await?;
                    effective_report_code = bound_def.code;
                    effective_provider_key = bound_def.data_provider_key;
                } else if template.document_type.eq_ignore_ascii_case("EXAM_CARD")
                    && effective_provider_key != "exam.seating_plan"
                {
                    effective_report_code = "rep.exam.student-exam-card".to_owned();
                    effective_provider_key = "exam.seating_plan".to_owned();
                }
            } else {
                let locale_key = if locale.is_rtl() { "ar" } else { "en" };
                let template = if let Some(binding) = state
                    .report_template_repo
                    .find_binding(definition.id, locale_key, &OutputFormat::Pdf)
                    .await
                    .map_err(|error| ApiError::internal(error.to_string()))?
                {
                    state
                        .report_template_repo
                        .find_by_id(binding.template_id)
                        .await
                        .map_err(|error| ApiError::internal(error.to_string()))?
                        .ok_or_else(|| ApiError::not_found("Bound report template not found"))?
                } else if let Some(default_code) =
                    orbis_infra::repositories::report_catalog::default_template_code_for_report(
                        &definition.code,
                    )
                {
                    state
                        .report_template_repo
                        .list_by_org(ctx.tenant_id, Some("published"), None, None)
                        .await
                        .map_err(|error| ApiError::internal(error.to_string()))?
                        .into_iter()
                        .find(|t| t.deleted_at.is_none() && t.code.as_deref() == Some(default_code))
                        .ok_or_else(|| {
                            ApiError::bad_request(
                                "No published PDF template is bound to this report",
                            )
                        })?
                } else {
                    return Err(ApiError::bad_request(
                        "No published PDF template is bound to this report",
                    ));
                };
                validate_batch_template(&template, ctx.tenant_id)?;
                title = Some(template.name.clone());
                document_json = Some(published_template_document(&state, &template).await?);
            }
            let provider = state
                .report_provider_registry
                .get_provider(&effective_provider_key)
                .ok_or_else(|| {
                    ApiError::bad_request(format!(
                        "No data provider for key: {effective_provider_key}"
                    ))
                })?;
            if !provider.supports_report_code(&effective_report_code) {
                return Err(ApiError::bad_request(
                    "This report is unavailable for tabular printing",
                ));
            }
            let is_tabular_template = document_json
                .as_deref()
                .and_then(|json| {
                    serde_json::from_str::<docforge_engine::model::document::TemplateDocument>(json)
                        .ok()
                })
                .is_some_and(|doc| template_has_table(&doc));
            let scope = match req.scope.as_ref() {
                Some(scope) => {
                    super::manual_sheets::resolve_print_scope(&state, &auth, scope).await?
                }
                None => orbis_app::ports::reporting::ResolvedScope {
                    org_id: ctx.tenant_id,
                    org_unit_path_prefix: ctx.org_unit_path.clone(),
                    scope: ExtractionScope::from_legacy_params(&parameters),
                    section_ids: Vec::new(),
                    student_ids: Vec::new(),
                },
            };
            if is_tabular_template {
                let dataset = provider
                    .fetch_data(scope.org_id, org_context, &parameters, &locale)
                    .await?;
                let report_title = if locale.is_rtl() {
                    dataset.report_name_ar.clone()
                } else {
                    dataset.report_name.clone()
                };
                if title.is_none() {
                    title = Some(report_title.clone());
                }
                contexts = Some(vec![serde_json::json!({
                    "title": report_title,
                    "report_code": dataset.report_code,
                    "report_name": dataset.report_name,
                    "report_name_ar": dataset.report_name_ar,
                    "parameter_summary": dataset.parameter_summary,
                    "total_count": dataset.total_count,
                    "aggregations": dataset.aggregations,
                    "groups": dataset.groups,
                    "rows": dataset.rows,
                    "items": dataset.rows,
                    "records": dataset.rows,
                })]);
            } else {
                // The source, rather than caller-supplied contexts, owns the rows for catalog reports.
                let mut documents = provider
                    .fetch_documents(&ctx, &scope, org_context, &parameters, &locale)
                    .await?;
                if let Some(limit) = req.preview_limit {
                    documents.truncate(limit.clamp(1, 100));
                }
                if let Some(document) = documents.first() {
                    title = Some(document.title.clone());
                }
                contexts = Some(
                    documents
                        .into_iter()
                        .map(|document| document.context_data)
                        .collect(),
                );
            }
        }

        if req.template_id.is_none() && document_json.is_none() {
            let locale_key = if locale.is_rtl() { "ar" } else { "en" };
            let template = if let Some(binding) = state
                .report_template_repo
                .find_binding(definition.id, locale_key, &OutputFormat::Pdf)
                .await
                .map_err(|error| ApiError::internal(error.to_string()))?
            {
                state
                    .report_template_repo
                    .find_by_id(binding.template_id)
                    .await
                    .map_err(|error| ApiError::internal(error.to_string()))?
                    .ok_or_else(|| ApiError::not_found("Bound report template not found"))?
            } else if let Some(default_code) =
                orbis_infra::repositories::report_catalog::default_template_code_for_report(
                    &definition.code,
                )
            {
                state
                    .report_template_repo
                    .list_by_org(ctx.tenant_id, Some("published"), None, None)
                    .await
                    .map_err(|error| ApiError::internal(error.to_string()))?
                    .into_iter()
                    .find(|t| t.deleted_at.is_none() && t.code.as_deref() == Some(default_code))
                    .ok_or_else(|| {
                        ApiError::bad_request("No published PDF template is bound to this report")
                    })?
            } else {
                return Err(ApiError::bad_request(
                    "No published PDF template is bound to this report",
                ));
            };
            validate_batch_template(&template, ctx.tenant_id)?;
            title = Some(template.name.clone());
            document_json = Some(published_template_document(&state, &template).await?);
        }
    } else {
        require_any_permission(
            &state,
            &ctx,
            &[Permission::TemplateGenerateBatch, Permission::ExportData],
        )
        .await?;
    }

    if let Some(source_key) = req.source_key.as_deref() {
        let schedule = source_key == "academic.class_schedule";
        if !schedule
            && !matches!(
                source_key,
                "finance.payment_receipt" | "finance.journal_entries" | "finance.account_statement"
            )
        {
            return Err(ApiError::bad_request("Unknown document source"));
        }
        let schema = orbis_domain::entities::docforge_schema::find_docforge_data_source(source_key)
            .ok_or_else(|| {
                ApiError::internal(format!("Missing document source schema {source_key}"))
            })?;
        state
            .permission_checker
            .check(
                &ctx,
                if schedule {
                    Permission::ScheduleRead
                } else {
                    Permission::FinanceRead
                },
            )
            .await?;
        let actor_units = if let Some(actor_id) = ctx.actor.id() {
            state
                .permission_checker
                .get_org_unit_scope(actor_id, ctx.tenant_id)
                .await?
        } else {
            None
        };
        if !schedule && actor_units.is_some() {
            return Err(ApiError::forbidden(
                "This document source requires organization-wide finance access",
            ));
        }
        let template_id = req
            .template_id
            .ok_or_else(|| ApiError::bad_request("Select a published template"))?;
        let template = state
            .report_template_repo
            .find_by_id(template_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Print template not found"))?;
        validate_batch_template(&template, ctx.tenant_id)?;
        if !template
            .document_type
            .eq_ignore_ascii_case(&schema.document_type)
            || (orbis_domain::entities::docforge_schema::find_docforge_data_source(
                &template.entity_type,
            )
            .is_some()
                && template.entity_type != source_key
                && !(source_key == "finance.journal_entries"
                    && template.entity_type == "finance.accounting_report"))
        {
            return Err(ApiError::bad_request(
                "Template is incompatible with the selected data source",
            ));
        }
        let mut seen = HashSet::new();
        let records: Vec<_> = req
            .entity_ids
            .as_ref()
            .into_iter()
            .flatten()
            .filter(|id| seen.insert(**id))
            .map(ToString::to_string)
            .collect();
        if !schedule && (records.is_empty() || records.len() > 500) {
            return Err(ApiError::bad_request(
                "Select between 1 and 500 records to print",
            ));
        }
        let mut parameters = HashMap::from([("record_ids".into(), ParamValue::IdList(records))]);
        if source_key == "finance.account_statement" {
            let Some([account_id]) = req.entity_ids.as_deref() else {
                return Err(ApiError::bad_request("Select one account"));
            };
            parameters.insert("account_id".into(), ParamValue::Id(account_id.to_string()));
            for key in ["start_date", "end_date", "currency_code"] {
                if let Some(value) = raw_parameters
                    .as_ref()
                    .and_then(|params| params.get(key))
                    .and_then(|value| value.as_str())
                {
                    parameters.insert(key.into(), ParamValue::Text(value.into()));
                }
            }
        }
        if req.entity_type.as_deref() == Some("finance_disbursement") {
            parameters.insert(
                "voucher_kind".into(),
                ParamValue::Enum("disbursement".into()),
            );
        }
        let resolver = orbis_infra::reporting::DbScopeResolver::new(state.db.clone());
        let mut scope = orbis_app::ports::reporting::ResolvedScope {
            org_id: ctx.tenant_id,
            org_unit_path_prefix: None,
            scope: ExtractionScope::Organization,
            section_ids: Vec::new(),
            student_ids: Vec::new(),
        };
        if schedule {
            use orbis_app::ports::reporting::ScopeResolverPort;
            scope = resolver
                .resolve_scope(&ctx, &ExtractionScope::Organization)
                .await?;
            if let Some(units) = actor_units {
                let allowed = resolver.sections_in_units(ctx.tenant_id, &units).await?;
                scope.section_ids.retain(|id| allowed.contains(id));
            }
            for key in [
                "period_id",
                "section_id",
                "teacher_id",
                "room_id",
                "subject_id",
                "week_starts_on",
            ] {
                if let Some(value) = raw_parameters
                    .as_ref()
                    .and_then(|params| params.get(key))
                    .and_then(|value| value.as_str())
                {
                    parameters.insert(key.into(), ParamValue::Text(value.into()));
                }
            }
        }
        let provider = state
            .report_provider_registry
            .get_provider(source_key)
            .ok_or_else(|| ApiError::internal(format!("Missing document provider {source_key}")))?;
        let org = org_context.get_or_try_init(resolve_org).await?;
        let documents = provider
            .fetch_documents(&ctx, &scope, org, &parameters, &locale)
            .await?;
        contexts = Some(
            documents
                .into_iter()
                .map(|document| document.context_data)
                .collect(),
        );
    }

    if contexts.is_none()
        && let Some(params_val) = raw_parameters.as_ref()
        && let Some(class_id_str) = params_val.get("class_id").and_then(|v| v.as_str())
        && let Ok(class_id) = Uuid::parse_str(class_id_str)
    {
        let mut cert_req: super::assessment_routes::ClassCertificateContextsRequest =
            serde_json::from_value(params_val.clone()).map_err(|error| {
                ApiError::bad_request(format!("Invalid certificate parameters: {error}"))
            })?;
        if cert_req.locale.is_none() {
            cert_req.locale = req_locale.clone();
        }
        let resolved = super::assessment_routes::resolve_class_certificate_contexts(
            &state, &ctx, class_id, cert_req,
        )
        .await?;
        contexts = Some(resolved.contexts);
    }

    if contexts.is_none() && req.report_code.is_none() && req.entity_ids.is_some() {
        let mut ids = req.entity_ids.unwrap_or_default();
        let mut seen = HashSet::new();
        ids.retain(|id| seen.insert(*id));
        let actor_units = if let Some(actor_id) = ctx.actor.id() {
            state
                .permission_checker
                .get_org_unit_scope(actor_id, ctx.tenant_id)
                .await?
        } else {
            None
        };

        match req.entity_type.as_deref() {
            Some("student") => {
                state
                    .permission_checker
                    .check(&ctx, Permission::StudentRead)
                    .await?;
                let allowed_sections = if let Some(units) = actor_units {
                    Some(
                        orbis_infra::reporting::DbScopeResolver::new(state.db.clone())
                            .sections_in_units(ctx.tenant_id, &units)
                            .await?
                            .into_iter()
                            .collect::<Vec<_>>(),
                    )
                } else {
                    None
                };
                if let Some(selection) = raw_parameters
                    .as_ref()
                    .and_then(|params| params.get("student_filter"))
                {
                    use orbis_domain::queries::filters::PaginationParams;
                    let query: super::student_routes::StudentQuery =
                        serde_json::from_value(selection.clone()).map_err(|error| {
                            ApiError::bad_request(format!("Invalid student filters: {error}"))
                        })?;
                    let mut filter =
                        super::student_routes::student_list_filter(&state, &ctx, query).await?;
                    filter.pagination = Some(PaginationParams {
                        page: Some(1),
                        page_size: Some(PaginationParams::MAX_PAGE_SIZE),
                        ..Default::default()
                    });
                    ids.clear();
                    let mut page = 1;
                    loop {
                        let result = state
                            .student_service
                            .list_students(ctx.tenant_id, filter.clone())
                            .await?;
                        ids.extend(result.items.into_iter().map(|detail| detail.student.id));
                        if page >= result.total_pages {
                            break;
                        }
                        page += 1;
                        if let Some(pagination) = &mut filter.pagination {
                            pagination.page = Some(page);
                        }
                    }
                }
                let provider = state
                    .report_provider_registry
                    .get_provider("org.id_and_badges")
                    .ok_or_else(|| ApiError::internal("Student document provider is missing"))?;
                let org = org_context.get_or_try_init(resolve_org).await?;
                let restrict = allowed_sections.is_some();
                let scope = orbis_app::ports::reporting::ResolvedScope {
                    org_id: ctx.tenant_id,
                    org_unit_path_prefix: ctx.org_unit_path.clone(),
                    scope: ExtractionScope::Organization,
                    section_ids: allowed_sections.unwrap_or_default(),
                    student_ids: ids,
                };
                contexts = Some(
                    provider
                        .fetch_documents(
                            &ctx,
                            &scope,
                            org,
                            &HashMap::from([(
                                "restrict_sections".into(),
                                ParamValue::Boolean(restrict),
                            )]),
                            &locale,
                        )
                        .await?
                        .into_iter()
                        .map(|document| document.context_data)
                        .collect(),
                );
            }
            Some("employee") => {
                state
                    .permission_checker
                    .check(&ctx, Permission::EmployeeRead)
                    .await?;
                let mut details = Vec::new();
                if let Some(selection) = raw_parameters
                    .as_ref()
                    .and_then(|params| params.get("employee_filter"))
                {
                    let query: super::employee_routes::EmployeeFilterQuery =
                        serde_json::from_value(selection.clone()).map_err(|error| {
                            ApiError::bad_request(format!("Invalid employee filters: {error}"))
                        })?;
                    let page_size: u64 = 100;
                    let mut page: u64 = 1;
                    loop {
                        let filter = orbis_app::ports::repositories::EmployeeFilter {
                            search: query.query.clone(),
                            employee_type: query.employee_type.clone(),
                            department: query.department.clone(),
                            org_unit_id: query.org_unit_id,
                            status: query.status.clone(),
                            limit: Some(page_size),
                            offset: Some((page.saturating_sub(1)) * page_size),
                        };
                        let result = state
                            .employee_service
                            .list_employees(&ctx, ctx.tenant_id, filter)
                            .await?;
                        details.extend(result.items);
                        if page >= result.total_pages {
                            break;
                        }
                        page += 1;
                    }
                } else {
                    for id in &ids {
                        if let Some(detail) = state
                            .employee_service
                            .get_employee(&ctx, *id)
                            .await?
                            .filter(|d| d.employee.org_id == ctx.tenant_id)
                        {
                            details.push(detail);
                        }
                    }
                }
                contexts = Some(
                    details
                        .into_iter()
                        .map(|detail| {
                            let emp_dto = super::employee_routes::EmployeeDetailDto::from(detail);
                            let full_name = emp_dto.full_name.clone();
                            let full_name_ar = emp_dto.full_name_ar.clone();
                            let localized_name = if locale.is_rtl() {
                                full_name_ar.as_deref().unwrap_or(&full_name)
                            } else {
                                full_name.as_str()
                            };
                            let mut emp_val = serde_json::to_value(&emp_dto)
                                .map_err(|error| ApiError::internal(error.to_string()))?;
                            if let Some(obj) = emp_val.as_object_mut() {
                                obj.insert("name".into(), serde_json::json!(localized_name));
                                obj.insert("full_name".into(), serde_json::json!(localized_name));
                                obj.insert("full_name_ar".into(), serde_json::json!(full_name_ar));
                                obj.insert(
                                    "avatarUrl".into(),
                                    serde_json::json!(emp_dto.avatar_url),
                                );
                                obj.insert(
                                    "nationalId".into(),
                                    serde_json::json!(emp_dto.national_id),
                                );
                                obj.insert(
                                    "employeeNumber".into(),
                                    serde_json::json!(emp_dto.employee_number),
                                );
                                obj.insert("jobTitle".into(), serde_json::json!(emp_dto.job_title));
                            }
                            Ok(serde_json::json!({
                                "employee": emp_val.clone(),
                                "person": emp_val,
                                "entity": { "id": emp_dto.id },
                            }))
                        })
                        .collect::<Result<Vec<_>, ApiError>>()?,
                );
            }
            _ if !ids.is_empty() => {
                contexts = Some(
                    ids.into_iter()
                        .map(|id| {
                            serde_json::json!({
                                "entity": {"id": id}
                            })
                        })
                        .collect(),
                );
            }
            _ => {}
        }
    }

    if let Some(template) = explicit_template {
        if preprinted_a4 {
            if !contexts.as_ref().is_some_and(|rows| {
                !rows.is_empty()
                    && rows
                        .iter()
                        .all(|row| row["report"]["period_type"] == "annual")
            }) || req.source_key.is_some()
            {
                return Err(ApiError::bad_request(
                    "Select an annual class result for the ministry sheet",
                ));
            }
            super::manual_sheets::set_preprinted_a4_layout(&mut config);
        }
        title = Some(template.name.clone());
        if document_json.is_none() {
            document_json = Some(published_template_document(&state, &template).await?);
        }
    }

    let document_json = document_json
        .ok_or_else(|| ApiError::bad_request("A template or report code is required"))?;
    let mut parsed_doc: docforge_engine::model::document::TemplateDocument =
        serde_json::from_str(&document_json)
            .map_err(|error| ApiError::bad_request(format!("Invalid template JSON: {error}")))?;
    orbis_infra::adapters::report_adapter::resolve_template_image_assets(
        &ctx,
        &state.file_storage_service,
        &mut parsed_doc,
    )
    .await;
    let contexts = contexts
        .filter(|contexts| !contexts.is_empty())
        .ok_or_else(|| ApiError::bad_request("At least one data context is required"))?;
    let org_context = org_context
        .get_or_try_init(resolve_org)
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    let mut contexts = contexts;
    orbis_infra::adapters::report_adapter::enrich_batch_print_contexts_from_db(
        &state.db,
        &mut contexts,
        org_context,
    )
    .await
    .map_err(ApiError::bad_request)?;
    let data_elapsed = started.elapsed();
    let images_started = std::time::Instant::now();
    orbis_infra::adapters::report_adapter::resolve_context_image_urls(
        &ctx,
        &state.file_storage_service,
        &mut contexts,
    )
    .await;
    if preprinted_a4 {
        orbis_infra::adapters::report_adapter::bind_certificate_rows(&parsed_doc, &mut contexts)
            .map_err(ApiError::bad_request)?;
    }
    let images_elapsed = images_started.elapsed();
    let render_started = std::time::Instant::now();
    let records = contexts.len();
    let pdf = tokio::task::spawn_blocking(move || {
        docforge_engine::render::multi_up_renderer::render_multi_up(
            &parsed_doc,
            &contexts,
            &config,
            title,
        )
    })
    .await
    .map_err(|error| ApiError::internal(error.to_string()))?
    .map_err(|error| ApiError::bad_request(error.to_string()))?;

    tracing::debug!(
        records,
        data_ms = data_elapsed.as_millis() as u64,
        images_ms = images_elapsed.as_millis() as u64,
        render_ms = render_started.elapsed().as_millis() as u64,
        total_ms = started.elapsed().as_millis() as u64,
        "Batch print completed"
    );
    Ok(([(header::CONTENT_TYPE, "application/pdf")], pdf.bytes))
}

pub(super) fn node_has_table(node: &docforge_engine::model::nodes::TemplateNode) -> bool {
    if matches!(node, docforge_engine::model::nodes::TemplateNode::Table(_)) {
        return true;
    }
    node.children()
        .is_some_and(|children| children.iter().any(node_has_table))
}

pub(super) fn template_has_table(doc: &docforge_engine::model::document::TemplateDocument) -> bool {
    node_has_table(&doc.root)
        || doc
            .pages
            .iter()
            .any(|page| page.children.iter().any(node_has_table))
}

pub(super) fn validate_batch_template(
    template: &ReportTemplate,
    org_id: Uuid,
) -> Result<(), ApiError> {
    if template.org_id != org_id || template.deleted_at.is_some() {
        return Err(ApiError::not_found("Print template not found"));
    }
    if template.status != TemplateStatus::Published {
        return Err(ApiError::bad_request(
            "Only published templates can be batch printed",
        ));
    }
    Ok(())
}

pub(super) async fn published_template_document(
    state: &AppState,
    template: &ReportTemplate,
) -> Result<String, ApiError> {
    if !template.document_json.trim().is_empty() {
        return Ok(template.document_json.clone());
    }
    if let Some(version) = template.published_version {
        if let Some(found) = state
            .report_template_repo
            .find_version(template.id, version)
            .await
            .map_err(|error| ApiError::internal(error.to_string()))?
        {
            if !found.document_json.trim().is_empty() {
                return Ok(found.document_json);
            }
        }
        return Err(ApiError::not_found("Published template version not found"));
    }
    Ok(template.document_json.clone())
}

#[derive(Serialize, ToSchema)]
pub struct ProviderSchemaResponse {
    pub provider_key: String,
    pub category: DocForgeCategory,
    pub document_type: String,
    pub name: String,
    pub name_ar: String,
    pub description: String,
    pub description_ar: String,
    pub allowed_relations: Vec<String>,
    pub fields: Vec<ProviderSchemaField>,
    pub tables: Vec<DocForgeTableDef>,
}

#[derive(Serialize, ToSchema)]
pub struct ProviderSchemaField {
    pub key: String,
    pub label: String,
    pub label_ar: String,
    pub data_type: String,
}

impl From<orbis_domain::entities::docforge_schema::DocForgeDataSourceSchema>
    for ProviderSchemaResponse
{
    fn from(schema: orbis_domain::entities::docforge_schema::DocForgeDataSourceSchema) -> Self {
        Self {
            provider_key: schema.key,
            category: schema.category,
            document_type: schema.document_type,
            name: schema.name,
            name_ar: schema.name_ar,
            description: schema.description,
            description_ar: schema.description_ar,
            allowed_relations: schema.allowed_relations,
            fields: schema
                .fields
                .into_iter()
                .map(|f| ProviderSchemaField {
                    key: f.key,
                    label: f.label,
                    label_ar: f.label_ar,
                    data_type: f.data_type,
                })
                .collect(),
            tables: schema.tables,
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/reports/schemas",
    tag = "Report",
    responses((status = 200, description = "List all typed DocForge data source schemas across Academic, Exam, Organizational, and Finance domains", body = Vec<ProviderSchemaResponse>)),
    security(("bearer" = []))
)]
pub async fn list_provider_schemas(
    _auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ProviderSchemaResponse>>>, ApiError> {
    let schemas = orbis_domain::entities::docforge_schema::list_docforge_data_sources()
        .into_iter()
        .map(ProviderSchemaResponse::from)
        .collect();
    Ok(ApiResponse::ok(schemas))
}

#[utoipa::path(
    get,
    path = "/api/v1/reports/schema/{key}",
    tag = "Report",
    params(("key" = String, Path, description = "Data provider key (e.g. academic.term_result, exam.seating_plan, finance.fee_collection)")),
    responses((status = 200, description = "Get typed DocForge data source schema", body = ProviderSchemaResponse)),
    security(("bearer" = []))
)]
pub async fn get_provider_schema(
    _auth: AuthContext,
    Path(key): Path<String>,
) -> Result<Json<ApiResponse<ProviderSchemaResponse>>, ApiError> {
    if let Some(schema) = orbis_domain::entities::docforge_schema::find_docforge_data_source(&key) {
        return Ok(ApiResponse::ok(ProviderSchemaResponse::from(schema)));
    }
    Err(ApiError::not_found(format!(
        "Unknown DocForge data source schema '{}'",
        key
    )))
}

#[derive(Serialize, ToSchema)]
pub struct AuditEventDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub user_id: Option<Uuid>,
    pub actor_type: String,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub org_unit_id: Option<Uuid>,
    pub request_id: Option<String>,
    pub source: String,
    pub ip_address: Option<String>,
    pub metadata: Option<String>,
    pub changes: Option<serde_json::Value>,
    pub details: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize, IntoParams)]
pub struct AuditLogFilter {
    pub limit: Option<u64>,
    pub offset: Option<u64>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub actor_id: Option<Uuid>,
    pub action: Option<String>,
    pub org_unit_id: Option<Uuid>,
    pub from_date: Option<DateTime<Utc>>,
    pub to_date: Option<DateTime<Utc>>,
}

#[utoipa::path(
    get,
    path = "/api/v1/audit-events",
    tag = "Report",
    params(AuditLogFilter),
    responses((status = 200, description = "List organization audit events", body = Vec<AuditEventDto>)),
    security(("bearer" = []))
)]
pub async fn list_audit_events(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<AuditLogFilter>,
) -> Result<Json<ApiResponse<Vec<AuditEventDto>>>, ApiError> {
    let ctx = auth.0;
    state
        .permission_checker
        .check(&ctx, Permission::AuditRead)
        .await?;
    let org_unit_ids = if let Some(user_id) = ctx.user_id() {
        match state
            .permission_checker
            .permission_scope(user_id, ctx.tenant_id, Permission::AuditRead.as_str())
            .await?
        {
            orbis_app::ports::iam::PermissionScope::Organization => Vec::new(),
            orbis_app::ports::iam::PermissionScope::Units(roots) if !roots.is_empty() => {
                let units = state.org_unit_repo.find_by_org(ctx.tenant_id).await?;
                let active_ids = units.iter().map(|unit| unit.id).collect::<HashSet<_>>();
                let mut allowed = roots
                    .into_iter()
                    .filter(|root| active_ids.contains(root))
                    .collect::<HashSet<_>>();
                loop {
                    let before = allowed.len();
                    let children = units
                        .iter()
                        .filter(|unit| {
                            unit.parent_id
                                .is_some_and(|parent| allowed.contains(&parent))
                        })
                        .map(|unit| unit.id)
                        .collect::<Vec<_>>();
                    allowed.extend(children);
                    if allowed.len() == before {
                        break;
                    }
                }
                if allowed.is_empty() {
                    return Err(ApiError::forbidden(
                        "Audit events are outside your access scope",
                    ));
                }
                allowed.into_iter().collect()
            }
            orbis_app::ports::iam::PermissionScope::Units(_) => {
                return Err(ApiError::forbidden(
                    "Audit events are outside your access scope",
                ));
            }
        }
    } else {
        Vec::new()
    };
    let (entity_type, entity_id) = match (filter.entity_type, filter.entity_id) {
        (Some(entity_type), Some(entity_id)) => (Some(entity_type), Some(entity_id)),
        (None, None) => (None, None),
        _ => {
            return Err(ApiError::bad_request(
                "entity_type and entity_id must be provided together",
            ));
        }
    };
    let entries = state
        .audit_event_repo
        .list(
            ctx.tenant_id,
            AuditEventFilter {
                entity_type,
                entity_id,
                limit: filter.limit,
                offset: filter.offset,
                actor_id: filter.actor_id,
                action: filter.action,
                org_unit_id: filter.org_unit_id,
                org_unit_ids,
                from_date: filter.from_date,
                to_date: filter.to_date,
                ..Default::default()
            },
        )
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let dtos = entries
        .into_iter()
        .map(|e| {
            let details = e.metadata.clone().or_else(|| e.changes.clone());
            AuditEventDto {
                id: e.id,
                org_id: e.org_id,
                user_id: e.actor_id,
                actor_type: e.actor_type,
                action: e.action,
                entity_type: e.entity_type,
                entity_id: Some(e.entity_id),
                org_unit_id: e.org_unit_id,
                request_id: e.request_id,
                source: e.source,
                ip_address: None,
                metadata: details
                    .as_ref()
                    .map(|d| serde_json::to_string_pretty(d).unwrap_or_default()),
                changes: e.changes,
                details,
                created_at: e.created_at,
            }
        })
        .collect();

    Ok(ApiResponse::ok(dtos))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/templates",
            get(list_templates).post(create_template),
        )
        .route(
            "/api/v1/templates/:id",
            get(get_template)
                .put(update_template)
                .delete(delete_template),
        )
        .route("/api/v1/templates/:id/publish", post(publish_template))
        .route("/api/v1/templates/:id/archive", post(archive_template))
        .route("/api/v1/templates/:id/versions", get(get_template_versions))
        .route(
            "/api/v1/templates/:id/revert",
            post(revert_template_version),
        )
        .route("/api/v1/templates/preview", post(preview_template))
        .route("/api/v1/templates/validate", post(validate_template))
        .route("/api/v1/report-definitions", get(list_report_definitions))
        .route(
            "/api/v1/report-definitions/:code",
            get(get_report_definition),
        )
        .route(
            "/api/v1/report-definitions/:definition_id/bindings",
            get(list_template_bindings).post(create_template_binding),
        )
        .route("/api/v1/reports/generate", post(generate_report))
        .route(
            "/api/v1/reports/execute",
            post(super::manual_sheets::execute_unified_report),
        )
        .route(
            "/api/v1/reports/teacher-grade-sheets/export",
            post(super::manual_sheets::export_teacher_grade_sheets),
        )
        .route(
            "/api/v1/reports/teacher-grade-sheets/zip",
            post(super::manual_sheets::export_teacher_grade_sheets),
        )
        .route(
            "/api/v1/reports/attendance-sheets/export",
            post(super::manual_sheets::export_attendance_sheets),
        )
        .route(
            "/api/v1/reports/certificates/zip",
            post(super::manual_sheets::export_certificates_zip),
        )
        .route("/api/v1/reports/custom", post(create_custom_report))
        .route(
            "/api/v1/reports/jobs/:id/status",
            get(get_report_job_status),
        )
        .route("/api/v1/reports/jobs/:id/cancel", post(cancel_report_job))
        .route(
            "/api/v1/reports/jobs/:id/download",
            get(download_report_file),
        )
        .route("/api/v1/reports/batch-print", post(batch_print))
        .route("/api/v1/reports/schemas", get(list_provider_schemas))
        .route("/api/v1/reports/schema/:key", get(get_provider_schema))
        .route("/api/v1/audit-events", get(list_audit_events))
        .route("/api/v1/reports/audit-logs", get(list_audit_events))
        .route(
            "/api/v1/templates/sync-defaults",
            post(sync_default_templates),
        )
}

#[derive(Deserialize, Default)]
pub struct SyncDefaultsRequest {
    #[serde(default)]
    pub reset: bool,
}

#[derive(Serialize, ToSchema)]
pub struct SyncDefaultsResponse {
    pub templates_inserted: u64,
    pub templates_updated: u64,
    pub templates_skipped_customized: u64,
    pub reports_synced: u64,
}

pub async fn sync_default_templates(
    State(state): State<AppState>,
    auth: AuthContext,
    payload: Option<Json<SyncDefaultsRequest>>,
) -> Result<Json<ApiResponse<SyncDefaultsResponse>>, ApiError> {
    let ctx = auth.0;
    let force_reset = payload.as_ref().is_some_and(|request| request.0.reset);
    let can_write = state
        .permission_checker
        .check(&ctx, Permission::TemplateWrite)
        .await
        .is_ok();
    let can_publish = state
        .permission_checker
        .check(&ctx, Permission::TemplatePublish)
        .await
        .is_ok();
    if !can_write && !can_publish {
        return Err(ApiError::forbidden(
            "Missing permission to sync default templates and reports",
        ));
    }
    if force_reset && !can_publish {
        return Err(ApiError::forbidden(
            "TemplatePublish permission is required to reset customized system templates",
        ));
    }
    let actor_id = ctx.actor.id().unwrap_or_default();
    let now = Utc::now().to_rfc3339();
    let tpl_summary =
        orbis_infra::repositories::template_catalog::sync_master_templates_for_org_with_options(
            &state.db,
            ctx.tenant_id,
            actor_id,
            &now,
            force_reset,
        )
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let repair_summary =
        orbis_infra::repositories::report_catalog::repair_master_report_definitions(
            &state.db,
            ctx.tenant_id,
            &now,
            None,
        )
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let reports_synced = (repair_summary.inserted_codes.len()
        + repair_summary.repaired_codes.len()
        + repair_summary.already_healthy_count) as u64;

    Ok(ApiResponse::ok_with_id(
        SyncDefaultsResponse {
            templates_inserted: tpl_summary.templates_inserted,
            templates_updated: tpl_summary.templates_updated,
            templates_skipped_customized: tpl_summary.templates_skipped_customized,
            reports_synced,
        },
        ctx.request_id,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_app::context::ActionSource;
    use orbis_domain::iam::actor::Actor;

    #[test]
    fn report_download_expires_after_twenty_four_hours() {
        let created_at = Utc::now();
        assert!(!report_download_expired(
            created_at,
            created_at + chrono::Duration::hours(24)
        ));
        assert!(report_download_expired(
            created_at,
            created_at + chrono::Duration::hours(24) + chrono::Duration::seconds(1)
        ));
    }

    #[test]
    fn report_job_is_hidden_from_other_users_and_organizations() {
        let org_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let job = ReportJob {
            id: Uuid::new_v4(),
            org_id,
            report_definition_id: Uuid::new_v4(),
            template_id: None,
            requested_by: user_id,
            report_code: "rep.finance.income-statement".into(),
            parameters: serde_json::json!({}),
            title: None,
            selected_columns: None,
            output_format: OutputFormat::Xlsx,
            locale: ReportLocale::Ar,
            status: JobStatus::Pending,
            output_path: None,
            output_size_bytes: None,
            error_message: None,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
        };
        let context = |tenant_id, actor_id| orbis_app::context::RequestContext {
            tenant_id,
            actor: Actor::User(actor_id),
            request_id: "test".into(),
            source: ActionSource::Api,
            org_unit_path: None,
        };

        assert!(ensure_report_job_owner(&context(org_id, user_id), &job).is_ok());
        assert!(ensure_report_job_owner(&context(org_id, Uuid::new_v4()), &job).is_err());
        assert!(ensure_report_job_owner(&context(Uuid::new_v4(), user_id), &job).is_err());
    }
}
