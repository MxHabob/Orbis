use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_app::services::ministry_sync_service::SaveMinistryConfigInput;
use orbis_app::services::report_service::GenerateReportInput;
use orbis_domain::entities::ministry_sync::{
    MinistryOfficeConfig, MinistryOfficeEntry, MinistrySyncBatch, ReportSyncAttachment,
    SyncPreviewResponse,
};
use orbis_domain::entities::report::{OutputFormat, ParamValue, ReportLocale};

#[derive(Deserialize)]
pub struct ListOfficesQuery {
    pub country_code: Option<String>,
}

#[derive(Deserialize)]
pub struct SaveMinistryConfigRequest {
    pub office_code: String,
    pub api_url: Option<String>,
    pub school_code: String,
    pub sync_secret: Option<String>,
    #[serde(default)]
    pub auto_sync_enabled: bool,
}

#[derive(Deserialize)]
pub struct SyncPeriodRequest {
    pub period_id: Uuid,
    pub sync_type: Option<String>,
    #[serde(default)]
    pub report_codes: Vec<String>,
}

#[derive(Serialize)]
pub struct TestConnectionResponse {
    pub connected: bool,
    pub office_name: String,
}

pub async fn list_offices(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(query): Query<ListOfficesQuery>,
) -> Result<Json<ApiResponse<Vec<MinistryOfficeEntry>>>, ApiError> {
    let offices = state
        .ministry_sync_service
        .list_offices(&ctx.0, query.country_code.as_deref())
        .await?;
    Ok(ApiResponse::ok(offices))
}

pub async fn get_config(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Option<MinistryOfficeConfig>>>, ApiError> {
    let config = state.ministry_sync_service.get_config(&ctx.0).await?;
    Ok(ApiResponse::ok(config))
}

pub async fn save_config(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<SaveMinistryConfigRequest>,
) -> Result<Json<ApiResponse<MinistryOfficeConfig>>, ApiError> {
    let config = state
        .ministry_sync_service
        .save_config(
            &ctx.0,
            SaveMinistryConfigInput {
                office_code: req.office_code,
                api_url: req.api_url,
                school_code: req.school_code,
                sync_secret: req.sync_secret,
                auto_sync_enabled: req.auto_sync_enabled,
            },
        )
        .await?;
    Ok(ApiResponse::ok(config))
}

pub async fn test_connection(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<TestConnectionResponse>>, ApiError> {
    let office_name = state.ministry_sync_service.test_connection(&ctx.0).await?;
    Ok(ApiResponse::ok(TestConnectionResponse {
        connected: true,
        office_name,
    }))
}

pub async fn preview_sync(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<SyncPeriodRequest>,
) -> Result<Json<ApiResponse<SyncPreviewResponse>>, ApiError> {
    let preview = state
        .ministry_sync_service
        .preview_sync(&ctx.0, req.period_id)
        .await?;
    Ok(ApiResponse::ok(preview))
}

async fn collect_report_attachments(
    state: &AppState,
    ctx: &orbis_app::context::RequestContext,
    period_id: Uuid,
    report_codes: &[String],
) -> Vec<ReportSyncAttachment> {
    let mut attachments = Vec::new();
    for code in report_codes {
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut params = std::collections::HashMap::new();
        params.insert(
            "period_id".to_string(),
            ParamValue::Text(period_id.to_string()),
        );
        let input = GenerateReportInput {
            report_code: trimmed.to_string(),
            parameters: params,
            output_format: OutputFormat::Pdf,
            locale: ReportLocale::Ar,
            template_id: None,
            title: None,
            selected_columns: None,
        };
        if let Ok((_, exported)) = state.report_service.generate_report(ctx, input).await {
            let sha = hex::encode(Sha256::digest(&exported.data));
            let b64 = base64::engine::general_purpose::STANDARD.encode(&exported.data);
            attachments.push(ReportSyncAttachment {
                report_code: trimmed.to_string(),
                title: exported.filename.clone(),
                title_ar: exported.filename,
                format: "pdf".to_string(),
                sha256: sha,
                content_base64: b64,
            });
        }
    }
    attachments
}

pub async fn execute_sync(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<SyncPeriodRequest>,
) -> Result<Json<ApiResponse<MinistrySyncBatch>>, ApiError> {
    let sync_type = req.sync_type.as_deref().unwrap_or("grades_and_reports");
    let reports =
        collect_report_attachments(&state, &ctx.0, req.period_id, &req.report_codes).await;
    let batch = state
        .ministry_sync_service
        .execute_online_sync(&ctx.0, req.period_id, sync_type, reports)
        .await?;
    Ok(ApiResponse::ok(batch))
}

pub async fn export_offline_bundle(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<SyncPeriodRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let sync_type = req.sync_type.as_deref().unwrap_or("grades_and_reports");
    let reports =
        collect_report_attachments(&state, &ctx.0, req.period_id, &req.report_codes).await;
    let (batch, bytes) = state
        .ministry_sync_service
        .export_offline_bundle(&ctx.0, req.period_id, sync_type, reports)
        .await?;
    let filename = format!("ministry-sync-{}.orbis-sync", batch.id);
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
        ],
        bytes,
    ))
}

pub async fn list_batches(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<MinistrySyncBatch>>>, ApiError> {
    let batches = state.ministry_sync_service.list_batches(&ctx.0).await?;
    Ok(ApiResponse::ok(batches))
}

pub async fn refresh_batch(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<MinistrySyncBatch>>, ApiError> {
    let batch = state
        .ministry_sync_service
        .refresh_batch_status(&ctx.0, id)
        .await?;
    Ok(ApiResponse::ok(batch))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/ministry-sync/offices", get(list_offices))
        .route(
            "/api/v1/ministry-sync/config",
            get(get_config).put(save_config),
        )
        .route("/api/v1/ministry-sync/config/test", post(test_connection))
        .route("/api/v1/ministry-sync/preview", post(preview_sync))
        .route("/api/v1/ministry-sync/execute", post(execute_sync))
        .route(
            "/api/v1/ministry-sync/export-bundle",
            post(export_offline_bundle),
        )
        .route("/api/v1/ministry-sync/batches", get(list_batches))
        .route(
            "/api/v1/ministry-sync/batches/:id/refresh",
            post(refresh_batch),
        )
}
