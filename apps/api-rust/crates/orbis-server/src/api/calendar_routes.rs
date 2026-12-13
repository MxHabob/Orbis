//! Calendar routes — Academic Years & Periods.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;

// ── DTOs ────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct AcademicCalendarDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub start_date: DateTime<Utc>,
    pub end_date: DateTime<Utc>,
    pub is_active: bool,
    pub status: String,
    pub current_period_id: Option<Uuid>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct AcademicPeriodDto {
    pub id: Uuid,
    pub year_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub name_ar: Option<String>,
    pub code: Option<String>,
    pub start_date: DateTime<Utc>,
    pub end_date: DateTime<Utc>,
    pub enrollment_starts_at: Option<DateTime<Utc>>,
    pub enrollment_ends_at: Option<DateTime<Utc>>,
    pub grade_entry_starts_at: Option<DateTime<Utc>>,
    pub grade_entry_ends_at: Option<DateTime<Utc>>,
    pub period_type: String,
    pub period_kind: String,
    pub status: String,
    pub is_locked: bool,
    pub is_enrollment_open: bool,
    pub is_grade_entry_open: bool,
    pub can_enter_grades: bool,
    pub assessment_role: Option<String>,
    pub assessment_scheme_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct AcademicContextResponse {
    pub current_year: Option<AcademicCalendarDto>,
    pub all_years: Vec<AcademicCalendarDto>,
    pub periods: Vec<AcademicPeriodDto>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateYearRequest {
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub name: String,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name_ar: Option<String>,
    pub start_date: DateTime<Utc>,
    pub end_date: DateTime<Utc>,
    #[serde(default)]
    pub assessment_scheme_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateYearRequest {
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name_ar: Option<String>,
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreatePeriodRequest {
    pub year_id: Uuid,
    pub parent_id: Option<Uuid>,
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub name: String,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name_ar: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub code: Option<String>,
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub period_type: String,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub period_kind: Option<String>,
    pub start_date: DateTime<Utc>,
    pub end_date: DateTime<Utc>,
    #[serde(default)]
    pub assessment_scheme_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdatePeriodRequest {
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name_ar: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub code: Option<String>,
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub period_kind: Option<String>,
    pub enrollment_starts_at: Option<DateTime<Utc>>,
    pub enrollment_ends_at: Option<DateTime<Utc>>,
    pub grade_entry_starts_at: Option<DateTime<Utc>>,
    pub grade_entry_ends_at: Option<DateTime<Utc>>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_nullable_field"
    )]
    #[schema(value_type = Option<Uuid>)]
    pub assessment_scheme_id: Option<Option<Uuid>>,
}

#[derive(Deserialize, ToSchema)]
pub struct TransitionPeriodStateRequest {
    pub state: String,
}

#[derive(Serialize, ToSchema)]
pub struct PeriodTypeDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub sort_order: i32,
}

#[utoipa::path(get, path = "/api/v1/academic-period-types",
    responses((status = 200, body = Vec<PeriodTypeDto>)),
    security(("bearer" = [])), tag = "Calendar")]
async fn list_period_types(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<PeriodTypeDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::PeriodRead)
        .await?;
    let period_types = state
        .calendar_service
        .list_period_types(ctx.tenant_id)
        .await?;
    Ok(ApiResponse::ok(
        period_types
            .into_iter()
            .map(|period_type| PeriodTypeDto {
                id: period_type.id,
                org_id: period_type.org_id,
                code: period_type.code,
                name: period_type.name,
                name_ar: period_type.name_ar,
                sort_order: period_type.sort_order,
            })
            .collect(),
    ))
}

// ── Helpers ─────────────────────────────────────────────────────

fn year_to_dto(
    y: orbis_domain::entities::academic_calendar::AcademicCalendar,
) -> AcademicCalendarDto {
    AcademicCalendarDto {
        id: y.id,
        org_id: y.org_id,
        name: y.name,
        name_ar: y.name_ar,
        start_date: y.start_date,
        end_date: y.end_date,
        is_active: y.status == "active",
        status: y.status.to_string(),
        current_period_id: y.current_period_id,
        notes: y.notes,
        created_at: y.created_at,
        updated_at: y.updated_at,
    }
}

fn period_to_dto(p: orbis_domain::entities::academic_period::AcademicPeriod) -> AcademicPeriodDto {
    let can_enter_grades = p.can_enter_grades();
    let assessment_role = p.assessment_role().map(str::to_string);
    let assessment_scheme_id = p.assessment_scheme_id();
    AcademicPeriodDto {
        id: p.id,
        year_id: p.year_id,
        parent_id: p.parent_id,
        name: p.name,
        name_ar: p.name_ar,
        code: p.code,
        start_date: p.start_date,
        end_date: p.end_date,
        enrollment_starts_at: p.enrollment_starts_at,
        enrollment_ends_at: p.enrollment_ends_at,
        grade_entry_starts_at: p.grade_entry_starts_at,
        grade_entry_ends_at: p.grade_entry_ends_at,
        period_type: p.period_type.to_string(),
        period_kind: p.period_kind.to_string(),
        status: p.state.to_string(),
        is_locked: p.is_locked,
        is_enrollment_open: p.is_enrollment_open,
        is_grade_entry_open: p.is_grade_entry_open,
        can_enter_grades,
        assessment_role,
        assessment_scheme_id,
        created_at: p.created_at,
        updated_at: p.updated_at,
    }
}

// ── Handlers ────────────────────────────────────────────────────

#[utoipa::path(post, path = "/api/v1/academic-years", request_body = CreateYearRequest,
    responses((status = 201, body = AcademicCalendarDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn create_year(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(payload): Json<CreateYearRequest>,
) -> Result<Json<ApiResponse<AcademicCalendarDto>>, ApiError> {
    let year = state
        .calendar_service
        .create_year(
            &ctx,
            ctx.tenant_id,
            payload.name,
            payload.name_ar,
            payload.start_date,
            payload.end_date,
        )
        .await?;
    Ok(ApiResponse::ok(year_to_dto(year)))
}

#[utoipa::path(get, path = "/api/v1/academic-years",
    responses((status = 200, body = Vec<AcademicCalendarDto>)),
    security(("bearer" = [])), tag = "Calendar")]
async fn list_years(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<AcademicCalendarDto>>>, ApiError> {
    let years = state.calendar_service.list_years(ctx.tenant_id).await?;
    let dtos = years.into_iter().map(year_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/academic-years/current",
    responses((status = 200, body = AcademicContextResponse)),
    security(("bearer" = [])), tag = "Calendar")]
async fn get_current_context(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<AcademicContextResponse>>, ApiError> {
    let all_years = state.calendar_service.list_years(ctx.tenant_id).await?;
    let current = state
        .calendar_service
        .get_current_year(ctx.tenant_id)
        .await?;
    let periods = state
        .calendar_service
        .list_periods_by_org(ctx.tenant_id)
        .await?;

    let year_dtos: Vec<AcademicCalendarDto> = all_years.into_iter().map(year_to_dto).collect();
    let period_dtos: Vec<AcademicPeriodDto> = periods.into_iter().map(period_to_dto).collect();
    let current_dto = current.map(year_to_dto);

    Ok(ApiResponse::ok(AcademicContextResponse {
        current_year: current_dto,
        all_years: year_dtos,
        periods: period_dtos,
    }))
}

#[utoipa::path(get, path = "/api/v1/academic-years/{id}",
    params(("id" = Uuid, Path, description = "Academic Year ID")),
    responses((status = 200, body = AcademicCalendarDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn get_year(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicCalendarDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::PeriodRead)
        .await?;
    let y = state
        .calendar_service
        .get_year(id)
        .await?
        .filter(|year| year.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found(format!("Academic year {} not found", id)))?;
    Ok(ApiResponse::ok(year_to_dto(y)))
}

#[utoipa::path(delete, path = "/api/v1/academic-years/{id}",
    params(("id" = Uuid, Path, description = "Academic Year ID")),
    responses((status = 200, body = bool)),
    security(("bearer" = [])), tag = "Calendar")]
async fn delete_year(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state.calendar_service.delete_year(&ctx, id).await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(put, path = "/api/v1/academic-years/{id}",
    params(("id" = Uuid, Path, description = "Academic Year ID")),
    request_body = UpdateYearRequest,
    responses((status = 200, body = AcademicCalendarDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn update_year(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateYearRequest>,
) -> Result<Json<ApiResponse<AcademicCalendarDto>>, ApiError> {
    let y = state
        .calendar_service
        .update_year(
            &ctx,
            id,
            payload.name,
            payload.name_ar,
            payload.start_date,
            payload.end_date,
            payload.notes,
        )
        .await?;
    Ok(ApiResponse::ok(year_to_dto(y)))
}

#[utoipa::path(post, path = "/api/v1/academic-years/{id}/activate",
    params(("id" = Uuid, Path, description = "Academic Year ID")),
    responses((status = 200, body = AcademicCalendarDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn activate_year(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicCalendarDto>>, ApiError> {
    let y = state.calendar_service.activate_year(&ctx, id).await?;
    Ok(ApiResponse::ok(year_to_dto(y)))
}

#[utoipa::path(post, path = "/api/v1/academic-years/{id}/close",
    params(("id" = Uuid, Path, description = "Academic Year ID")),
    responses((status = 200, body = AcademicCalendarDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn close_year_handler(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicCalendarDto>>, ApiError> {
    let y = state.calendar_service.close_year(&ctx, id).await?;
    Ok(ApiResponse::ok(year_to_dto(y)))
}

#[utoipa::path(post, path = "/api/v1/academic-years/{id}/archive",
    params(("id" = Uuid, Path, description = "Academic Year ID")),
    responses((status = 200, body = AcademicCalendarDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn archive_year_handler(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicCalendarDto>>, ApiError> {
    let y = state.calendar_service.archive_year(&ctx, id).await?;
    Ok(ApiResponse::ok(year_to_dto(y)))
}

#[utoipa::path(post, path = "/api/v1/academic-periods", request_body = CreatePeriodRequest,
    responses((status = 201, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn create_period(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(payload): Json<CreatePeriodRequest>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let p = state
        .calendar_service
        .create_period(
            &ctx,
            ctx.tenant_id,
            payload.year_id,
            payload.parent_id,
            payload.name,
            payload.name_ar,
            payload.code,
            payload.period_type,
            payload.period_kind,
            payload.start_date,
            payload.end_date,
            payload.assessment_scheme_id,
        )
        .await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(get, path = "/api/v1/academic-periods",
    responses((status = 200, body = Vec<AcademicPeriodDto>)),
    security(("bearer" = [])), tag = "Calendar")]
async fn list_periods(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<AcademicPeriodDto>>>, ApiError> {
    let periods = state
        .calendar_service
        .list_periods_by_org(ctx.tenant_id)
        .await?;
    let dtos = periods.into_iter().map(period_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/academic-periods/{id}",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn get_period(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::PeriodRead)
        .await?;
    let p = state
        .period_repo
        .find_by_id(id)
        .await?
        .filter(|period| period.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found(format!("Academic period {} not found", id)))?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(put, path = "/api/v1/academic-periods/{id}",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    request_body = UpdatePeriodRequest,
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn update_period(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdatePeriodRequest>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let p = state
        .calendar_service
        .update_period(
            &ctx,
            id,
            orbis_app::services::calendar_service::UpdatePeriodInput {
                name: payload.name,
                name_ar: payload.name_ar,
                code: payload.code,
                start_date: payload.start_date,
                end_date: payload.end_date,
                period_kind: payload.period_kind,
                enrollment_starts_at: payload.enrollment_starts_at,
                enrollment_ends_at: payload.enrollment_ends_at,
                grade_entry_starts_at: payload.grade_entry_starts_at,
                grade_entry_ends_at: payload.grade_entry_ends_at,
                assessment_scheme_id: payload.assessment_scheme_id,
            },
        )
        .await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(delete, path = "/api/v1/academic-periods/{id}",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    responses((status = 200, body = bool)),
    security(("bearer" = [])), tag = "Calendar")]
async fn delete_period_handler(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state.calendar_service.delete_period(&ctx, id).await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(post, path = "/api/v1/academic-periods/{id}/lock",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn lock_period(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let p = state.calendar_service.lock_period(&ctx, id).await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(post, path = "/api/v1/academic-periods/{id}/unlock",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn unlock_period(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let p = state.calendar_service.unlock_period(&ctx, id).await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(post, path = "/api/v1/academic-periods/{id}/close",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn close_period(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let p = state.calendar_service.close_period(&ctx, id).await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(post, path = "/api/v1/academic-periods/{id}/grade-entry/open",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn open_grade_entry_window(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let p = state
        .calendar_service
        .open_grade_entry_window(&ctx, id)
        .await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(post, path = "/api/v1/academic-periods/{id}/grade-entry/close",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn close_grade_entry_window(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let p = state
        .calendar_service
        .close_grade_entry_window(&ctx, id)
        .await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(post, path = "/api/v1/academic-periods/{id}/enrollment/open",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn open_enrollment_window(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let p = state
        .calendar_service
        .open_enrollment_window(&ctx, id)
        .await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(post, path = "/api/v1/academic-periods/{id}/enrollment/close",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn close_enrollment_window(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let p = state
        .calendar_service
        .close_enrollment_window(&ctx, id)
        .await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

#[utoipa::path(post, path = "/api/v1/academic-periods/{id}/transition",
    params(("id" = Uuid, Path, description = "Academic Period ID")),
    request_body = TransitionPeriodStateRequest,
    responses((status = 200, body = AcademicPeriodDto)),
    security(("bearer" = [])), tag = "Calendar")]
async fn transition_period_state(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<TransitionPeriodStateRequest>,
) -> Result<Json<ApiResponse<AcademicPeriodDto>>, ApiError> {
    let new_state = match payload.state.to_lowercase().as_str() {
        "planning" => orbis_domain::entities::academic_period::AcademicPeriodState::Planning,
        "enrollment_open" => {
            orbis_domain::entities::academic_period::AcademicPeriodState::EnrollmentOpen
        }
        "active_teaching" => {
            orbis_domain::entities::academic_period::AcademicPeriodState::ActiveTeaching
        }
        "final_exams" => orbis_domain::entities::academic_period::AcademicPeriodState::FinalExams,
        "grade_submission" => {
            orbis_domain::entities::academic_period::AcademicPeriodState::GradeSubmission
        }
        "closed" => orbis_domain::entities::academic_period::AcademicPeriodState::Closed,
        "archived" => orbis_domain::entities::academic_period::AcademicPeriodState::Archived,
        other => {
            return Err(ApiError::bad_request(format!(
                "Invalid academic period state: {}",
                other
            )));
        }
    };
    let p = state
        .calendar_service
        .transition_period_state(&ctx, id, new_state)
        .await?;
    Ok(ApiResponse::ok(period_to_dto(p)))
}

// ── Official Calendar Template Handlers ─────────────────────────

#[derive(Serialize, ToSchema)]
pub struct OfficialCalendarTemplateDto {
    pub code: String,
    pub name: String,
    pub name_ar: String,
    pub country: String,
    pub country_name: String,
    pub country_name_ar: String,
    pub hijri_year: i32,
    pub gregorian_years: String,
    pub decision_number: Option<String>,
    pub decision_date: Option<String>,
    pub authority: String,
    pub authority_ar: String,
}

#[derive(Deserialize, ToSchema)]
pub struct ApplyCalendarTemplateRequest {
    pub template_code: String,
}

#[utoipa::path(get, path = "/api/v1/official-calendar-templates",
    responses((status = 200, body = Vec<OfficialCalendarTemplateDto>)),
    security(("bearer" = [])), tag = "Calendar")]
async fn list_official_templates(
    _ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<OfficialCalendarTemplateDto>>>, ApiError> {
    let templates = state.calendar_service.list_official_templates();
    let dtos = templates
        .into_iter()
        .map(|t| OfficialCalendarTemplateDto {
            code: t.code,
            name: t.name,
            name_ar: t.name_ar,
            country: t.country,
            country_name: t.country_name,
            country_name_ar: t.country_name_ar,
            hijri_year: t.hijri_year,
            gregorian_years: t.gregorian_years,
            decision_number: t.decision_number,
            decision_date: t.decision_date,
            authority: t.authority,
            authority_ar: t.authority_ar,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(post, path = "/api/v1/academic-years/{id}/apply-template",
    params(("id" = Uuid, Path, description = "Academic Year ID")),
    request_body = ApplyCalendarTemplateRequest,
    responses((status = 200, body = Vec<AcademicPeriodDto>)),
    security(("bearer" = [])), tag = "Calendar")]
async fn apply_calendar_template(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<ApplyCalendarTemplateRequest>,
) -> Result<Json<ApiResponse<Vec<AcademicPeriodDto>>>, ApiError> {
    let periods = state
        .calendar_service
        .apply_official_calendar_template(&ctx, id, &payload.template_code)
        .await?;
    let dtos = periods.into_iter().map(period_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

// ── Router ──────────────────────────────────────────────────────

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/academic-period-types", get(list_period_types))
        .route("/api/v1/academic-years", post(create_year).get(list_years))
        .route("/api/v1/academic-years/current", get(get_current_context))
        .route(
            "/api/v1/academic-years/:id",
            get(get_year).put(update_year).delete(delete_year),
        )
        .route("/api/v1/academic-years/:id/activate", post(activate_year))
        .route("/api/v1/academic-years/:id/close", post(close_year_handler))
        .route(
            "/api/v1/academic-years/:id/archive",
            post(archive_year_handler),
        )
        .route(
            "/api/v1/academic-years/:id/apply-template",
            post(apply_calendar_template),
        )
        .route(
            "/api/v1/academic-periods",
            post(create_period).get(list_periods),
        )
        .route(
            "/api/v1/academic-periods/:id",
            get(get_period)
                .put(update_period)
                .delete(delete_period_handler),
        )
        .route("/api/v1/academic-periods/:id/lock", post(lock_period))
        .route("/api/v1/academic-periods/:id/unlock", post(unlock_period))
        .route("/api/v1/academic-periods/:id/close", post(close_period))
        .route(
            "/api/v1/academic-periods/:id/grade-entry/open",
            post(open_grade_entry_window),
        )
        .route(
            "/api/v1/academic-periods/:id/grade-entry/close",
            post(close_grade_entry_window),
        )
        .route(
            "/api/v1/academic-periods/:id/enrollment/open",
            post(open_enrollment_window),
        )
        .route(
            "/api/v1/academic-periods/:id/enrollment/close",
            post(close_enrollment_window),
        )
        .route(
            "/api/v1/academic-periods/:id/transition",
            post(transition_period_state),
        )
        .route(
            "/api/v1/official-calendar-templates",
            get(list_official_templates),
        )
}
