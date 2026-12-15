//! Assessment routes — Schemes, Grades, Attendance, Behavior.

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    routing::{delete, get, post},
};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_app::services::assessment_service::{
    BatchAttendanceItem, BatchGradeItem, GradeImportInputRow,
};
use orbis_domain::entities::academic_policy::{
    AcademicPolicy, AcademicResultView, PolicyGradeBand, ResultSnapshot, StudentAnnualReportCard,
    StudentCertificateReportCard, StudentPeriodReportCard, StudentTermReportCard, TiePolicy,
};
use orbis_domain::entities::assessment_scheme::{
    AssessmentComponent, AssessmentComponentKind, AssessmentLevel, AssessmentScheme,
    InstitutionScope,
};

async fn resolve_org_profile_type(
    state: &AppState,
    org_id: Uuid,
    configured_profile: Option<&orbis_domain::entities::entity_profile::EntityProfile>,
) -> Result<String, ApiError> {
    if let Some(profile) = configured_profile {
        return Ok(profile.institution_type.clone());
    }
    let organization = state.org_repo.find_by_id(org_id).await?.ok_or_else(|| {
        orbis_domain::errors::DomainError::NotFound("Organization not found".into())
    })?;
    Ok(organization
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.get("institution_type"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or(&organization.institution_type)
        .to_owned())
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct AssessmentSchemeDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub max_score: Decimal,
    pub formula: Option<serde_json::Value>,
    pub level: AssessmentLevel,
    pub institution_scope: InstitutionScope,
    pub components: Vec<AssessmentComponent>,
    pub is_default: bool,
    pub is_system: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateSchemeRequest {
    pub name: String,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub max_score: Decimal,
    pub formula: Option<serde_json::Value>,
    pub level: Option<AssessmentLevel>,
    pub institution_scope: Option<InstitutionScope>,
    pub components: Option<Vec<AssessmentComponent>>,
    pub is_default: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateSchemeRequest {
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub max_score: Option<Decimal>,
    pub formula: Option<serde_json::Value>,
    pub level: Option<AssessmentLevel>,
    pub institution_scope: Option<InstitutionScope>,
    pub components: Option<Vec<AssessmentComponent>>,
    pub is_default: Option<bool>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct GradeDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub enrollment_id: Option<Uuid>,
    pub section_subject_id: Uuid,
    pub component_code: Option<String>,
    pub component_type: Option<AssessmentComponentKind>,
    pub component_id: Option<Uuid>,
    pub score: Decimal,
    pub max_score: Decimal,
    pub weight: Option<Decimal>,
    pub letter_grade: Option<String>,
    pub is_final: bool,
    pub is_excused: bool,
    pub is_exempt: bool,
    pub is_absent: bool,
    pub is_deprived: bool,
    pub change_reason: Option<String>,
    pub recorded_by: Option<Uuid>,
    pub updated_by: Option<Uuid>,
    pub notes: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct RecordGradeRequest {
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub enrollment_id: Option<Uuid>,
    pub section_subject_id: Uuid,
    pub component_code: Option<String>,
    pub component_id: Option<Uuid>,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    pub is_excused: Option<bool>,
    pub is_exempt: Option<bool>,
    #[serde(default)]
    pub is_absent: bool,
    #[serde(default)]
    pub is_deprived: bool,
    pub change_reason: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct RecordGradeItemRequest {
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub enrollment_id: Option<Uuid>,
    pub section_subject_id: Uuid,
    pub component_code: Option<String>,
    pub component_id: Option<Uuid>,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    pub is_excused: Option<bool>,
    pub is_exempt: Option<bool>,
    #[serde(default)]
    pub is_absent: bool,
    #[serde(default)]
    pub is_deprived: bool,
    #[serde(default)]
    pub is_final: bool,
    pub change_reason: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct BatchRecordGradesRequest {
    pub items: Vec<RecordGradeItemRequest>,
}

#[derive(Deserialize, ToSchema)]
pub struct SecretGradeRequest {
    pub secret_number: String,
    pub component_code: String,
    pub component_id: Option<Uuid>,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    #[serde(default)]
    pub is_absent: bool,
    #[serde(default)]
    pub is_excused: bool,
    #[serde(default)]
    pub is_exempt: bool,
    #[serde(default)]
    pub is_deprived: bool,
    pub change_reason: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct SecretGradeReceiptDto {
    pub accepted: bool,
    pub secret_number: String,
    pub component_code: String,
    pub score: Decimal,
    pub max_score: Decimal,
    pub recorded_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct SecretGradesQuery {
    pub component_code: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct SecretGradeEntryDto {
    pub secret_number: String,
    pub component_code: Option<String>,
    pub score: Option<Decimal>,
    pub max_score: Option<Decimal>,
    pub is_absent: bool,
    pub is_excused: bool,
    pub is_exempt: bool,
    pub is_deprived: bool,
    pub recorded_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Deserialize, ToSchema)]
pub struct SecretGradeBatchItemRequest {
    pub secret_number: String,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    #[serde(default)]
    pub is_absent: bool,
    #[serde(default)]
    pub is_excused: bool,
    #[serde(default)]
    pub is_exempt: bool,
    #[serde(default)]
    pub is_deprived: bool,
    pub change_reason: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct SecretGradeBatchRequest {
    pub component_code: String,
    pub component_id: Option<Uuid>,
    pub entries: Vec<SecretGradeBatchItemRequest>,
}

#[derive(Serialize, ToSchema)]
pub struct SecretGradeBatchReceiptDto {
    pub accepted: usize,
    pub secret_numbers: Vec<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct GradeImportRowRequest {
    pub student_number: String,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    #[serde(default)]
    pub is_absent: bool,
    #[serde(default)]
    pub is_excused: bool,
    #[serde(default)]
    pub is_exempt: bool,
    #[serde(default)]
    pub is_deprived: bool,
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct GradeImportPreviewRequest {
    pub period_id: Uuid,
    pub section_subject_id: Uuid,
    pub component_code: Option<String>,
    pub component_id: Option<Uuid>,
    #[serde(default)]
    pub is_final: bool,
    pub rows: Vec<GradeImportRowRequest>,
}

#[derive(ToSchema)]
pub struct SecretGradeImportFileRequest {
    pub component_code: Option<String>,
    pub component_id: Option<Uuid>,
    #[schema(value_type = String, format = "binary")]
    pub file: String,
}

#[derive(Serialize, ToSchema)]
pub struct GradeImportJobDto {
    pub id: Uuid,
    pub period_id: Uuid,
    pub section_subject_id: Uuid,
    pub component_code: Option<String>,
    pub component_id: Option<Uuid>,
    pub is_final: bool,
    pub is_secret_marking: bool,
    pub secret_schedule_id: Option<Uuid>,
    pub status: String,
    pub row_count: usize,
    pub valid_count: usize,
    pub rejected_count: usize,
    pub commit_error: Option<String>,
    pub source_file_name: Option<String>,
    pub source_file_sha256: Option<String>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub committed_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Serialize, ToSchema)]
pub struct GradeImportRowDto {
    pub row_number: u32,
    pub student_number: String,
    pub student_id: Option<Uuid>,
    pub enrollment_id: Option<Uuid>,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    pub errors: Vec<String>,
    pub grade_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct GradeImportDto {
    pub job: GradeImportJobDto,
    pub rows: Vec<GradeImportRowDto>,
}

#[derive(Serialize, ToSchema)]
pub struct GradeImportCommitDto {
    pub job: GradeImportJobDto,
    pub committed_count: usize,
}

#[derive(Serialize, ToSchema)]
pub struct BatchRecordGradesResponseDto {
    pub grades: Vec<GradeDto>,
    pub count: usize,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct AttendanceDto {
    pub id: Uuid,
    pub student_id: Uuid,
    pub section_id: Option<Uuid>,
    pub section_subject_id: Option<Uuid>,
    pub scheduled_lesson_id: Option<Uuid>,
    pub date: NaiveDate,
    pub status: String,
    pub notes: Option<String>,
    pub marked_by: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct MarkAttendanceRequest {
    pub student_id: Uuid,
    pub section_id: Uuid,
    pub date: NaiveDate,
    pub status: String,
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct MarkAttendanceItemRequest {
    pub student_id: Uuid,
    pub status: String,
    pub notes: Option<String>,
    pub section_subject_id: Option<Uuid>,
    pub scheduled_lesson_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct BatchMarkAttendanceRequest {
    pub section_id: Uuid,
    pub date: NaiveDate,
    pub items: Vec<MarkAttendanceItemRequest>,
}

#[derive(Serialize, ToSchema)]
pub struct BatchMarkAttendanceResponseDto {
    pub attendances: Vec<AttendanceDto>,
    pub count: usize,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct BehaviorRecordDto {
    pub id: Uuid,
    pub student_id: Uuid,
    pub org_id: Uuid,
    pub reporter_id: Uuid,
    pub record_type: String,
    pub description: String,
    pub points: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct RecordBehaviorRequest {
    pub student_id: Uuid,
    pub record_type: String,
    pub description: String,
    pub points: i32,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct AcademicPolicyDto {
    pub org_id: Uuid,
    pub passing_threshold_percentage: Decimal,
    pub honors_threshold_percentage: Decimal,
    pub minimum_final_exam_score: Option<Decimal>,
    pub minimum_final_exam_percentage: Option<Decimal>,
    pub max_failed_subjects_for_conditional_pass: usize,
    pub rounding_mode: String,
    pub decimal_places: u32,
    pub ranking_scope: String,
    pub tie_policy: String,
    pub ranking_enabled: bool,
    pub max_displayed_rank: Option<u32>,
    pub grade_bands: Vec<PolicyGradeBand>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct AcademicResultViewDto {
    pub snapshot_id: Uuid,
    pub org_id: Uuid,
    pub learner_id: Uuid,
    pub subject_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
    pub calendar_id: Option<Uuid>,
    pub result_type: String,
    pub result_key: String,
    pub policy_version: u32,
    pub revision: u32,
    pub state: String,
    pub produced_at: chrono::DateTime<chrono::Utc>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<chrono::DateTime<chrono::Utc>>,
    pub correction_reason: Option<String>,
    pub payload: serde_json::Value,
}

#[derive(Deserialize, ToSchema)]
pub struct AcademicResultPreviewRequest {
    pub learner_id: Uuid,
    pub result_type: String,
    pub result_key: String,
    pub subject_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
    pub calendar_id: Option<Uuid>,
    pub payload: serde_json::Value,
}

#[derive(Deserialize)]
pub struct CalculationPreviewRequest {
    pub values: HashMap<String, Decimal>,
}

#[derive(Deserialize, ToSchema)]
pub struct CalculateGradesRequest {
    pub scheme_id: Uuid,
    pub student_id: Uuid,
    pub section_subject_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct CalculationResultDto {
    pub final_score: Decimal,
    pub message: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CalculateGpaRequest {
    pub student_id: Uuid,
    pub period_id: Uuid,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct CumulativeGpaRecordDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub student_id: Uuid,
    pub period_id: Uuid,
    pub term_attempted_credits: Decimal,
    pub term_earned_credits: Decimal,
    pub term_points: Decimal,
    pub term_gpa: Decimal,
    pub cumulative_attempted_credits: Decimal,
    pub cumulative_earned_credits: Decimal,
    pub cumulative_points: Decimal,
    pub cumulative_gpa: Decimal,
    pub standing: String,
    pub calculated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CalculateRankingsRequest {
    pub items: Vec<ScoreItemRequest>,
    pub tie_policy: Option<TiePolicy>,
}

#[derive(Deserialize, ToSchema)]
pub struct ScoreItemRequest {
    pub id: Uuid,
    pub score: Decimal,
}

#[derive(Serialize, ToSchema)]
pub struct RankingItemDto {
    pub id: Uuid,
    pub rank: Decimal,
}

#[derive(Deserialize)]
pub struct GradeQuery {
    pub student_id: Option<Uuid>,
    pub section_subject_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct AttendanceQuery {
    pub section_id: Uuid,
    pub date: NaiveDate,
}

fn grade_to_dto(g: orbis_domain::entities::grade::Grade) -> GradeDto {
    GradeDto {
        id: g.id,
        org_id: g.org_id,
        period_id: g.period_id,
        student_id: g.student_id,
        enrollment_id: g.enrollment_id,
        section_subject_id: g.section_subject_id,
        component_code: g.component_code,
        component_type: g.component_type,
        component_id: g.component_id,
        score: g.score,
        max_score: g.max_score,
        weight: g.weight,
        letter_grade: g.letter_grade,
        is_final: g.is_final,
        is_excused: g.is_excused,
        is_exempt: g.is_exempt,
        is_absent: g.is_absent,
        is_deprived: g.is_deprived,
        change_reason: g.change_reason,
        recorded_by: g.recorded_by,
        updated_by: g.updated_by,
        notes: g.notes,
        created_at: g.created_at,
        updated_at: g.updated_at,
    }
}

fn attendance_to_dto(a: orbis_domain::entities::attendance::Attendance) -> AttendanceDto {
    AttendanceDto {
        id: a.id,
        student_id: a.student_id,
        section_id: a.section_id,
        section_subject_id: a.section_subject_id,
        scheduled_lesson_id: a.scheduled_lesson_id,
        date: a.attendance_date,
        status: a.status,
        notes: a.notes,
        marked_by: a.marked_by,
        created_at: a.created_at,
        updated_at: a.updated_at,
    }
}

fn scheme_to_dto(s: AssessmentScheme) -> AssessmentSchemeDto {
    AssessmentSchemeDto {
        id: s.id,
        org_id: s.org_id,
        name: s.name,
        name_ar: s.name_ar,
        description: s.description,
        max_score: s.max_score,
        formula: s.formula,
        level: s.level,
        institution_scope: s.institution_scope,
        components: s.components,
        is_default: s.is_default,
        is_system: s.is_system,
        created_at: s.created_at,
        updated_at: s.updated_at,
    }
}

fn academic_policy_to_dto(policy: AcademicPolicy) -> AcademicPolicyDto {
    AcademicPolicyDto {
        org_id: policy.org_id,
        passing_threshold_percentage: policy.passing_threshold_percentage,
        honors_threshold_percentage: policy.honors_threshold_percentage,
        minimum_final_exam_score: policy.minimum_final_exam_score,
        minimum_final_exam_percentage: policy.minimum_final_exam_percentage,
        max_failed_subjects_for_conditional_pass: policy.max_failed_subjects_for_conditional_pass,
        rounding_mode: format!("{:?}", policy.rounding_mode),
        decimal_places: policy.decimal_places,
        ranking_scope: format!("{:?}", policy.ranking_scope),
        tie_policy: format!("{:?}", policy.tie_policy),
        ranking_enabled: policy.ranking_enabled,
        max_displayed_rank: policy.max_displayed_rank,
        grade_bands: policy.grade_bands,
    }
}

fn academic_result_view_to_dto(view: AcademicResultView) -> AcademicResultViewDto {
    AcademicResultViewDto {
        snapshot_id: view.snapshot_id,
        org_id: view.org_id,
        learner_id: view.learner_id,
        subject_id: view.subject_id,
        period_id: view.period_id,
        calendar_id: view.calendar_id,
        result_type: view.result_type,
        result_key: view.result_key,
        policy_version: view.policy_version,
        revision: view.revision,
        state: format!("{:?}", view.state).to_lowercase(),
        produced_at: view.produced_at,
        approved_by: view.approved_by,
        approved_at: view.approved_at,
        correction_reason: view.correction_reason,
        payload: view.payload,
    }
}

// ── Handlers ────────────────────────────────────────────────────

#[utoipa::path(post, path = "/api/v1/assessment-schemes", request_body = CreateSchemeRequest,
    responses((status = 201, body = AssessmentSchemeDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn create_scheme(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateSchemeRequest>,
) -> Result<Json<ApiResponse<AssessmentSchemeDto>>, ApiError> {
    let s = state
        .assessment_service
        .create_assessment_scheme(
            &ctx,
            ctx.tenant_id,
            p.name,
            p.name_ar,
            p.description,
            p.max_score,
            p.formula,
            p.level,
            p.institution_scope,
            p.components,
            p.is_default.unwrap_or(false),
        )
        .await?;
    orbis_infra::adapters::report_adapter::invalidate_print_config_cache(ctx.tenant_id);
    Ok(ApiResponse::ok(scheme_to_dto(s)))
}

#[utoipa::path(get, path = "/api/v1/assessment-schemes",
    responses((status = 200, body = Vec<AssessmentSchemeDto>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn list_schemes(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<AssessmentSchemeDto>>>, ApiError> {
    let schemes = state
        .assessment_service
        .list_assessment_schemes(&ctx, ctx.tenant_id)
        .await?;
    let dtos = schemes.into_iter().map(scheme_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/assessment-schemes/{id}",
    params(("id" = Uuid, Path, description = "Assessment Scheme ID")),
    responses((status = 200, body = AssessmentSchemeDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn get_scheme(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AssessmentSchemeDto>>, ApiError> {
    let s = state
        .assessment_service
        .get_assessment_scheme(&ctx, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(scheme_to_dto(s)))
}

#[utoipa::path(put, path = "/api/v1/assessment-schemes/{id}", request_body = UpdateSchemeRequest,
    params(("id" = Uuid, Path, description = "Assessment Scheme ID")),
    responses((status = 200, body = AssessmentSchemeDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn update_scheme(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateSchemeRequest>,
) -> Result<Json<ApiResponse<AssessmentSchemeDto>>, ApiError> {
    let s = state
        .assessment_service
        .update_assessment_scheme(
            &ctx,
            ctx.tenant_id,
            id,
            p.name,
            p.name_ar,
            p.description,
            p.max_score,
            p.formula,
            p.level,
            p.institution_scope,
            p.components,
            p.is_default,
        )
        .await?;
    orbis_infra::adapters::report_adapter::invalidate_print_config_cache(ctx.tenant_id);
    Ok(ApiResponse::ok(scheme_to_dto(s)))
}

#[utoipa::path(delete, path = "/api/v1/assessment-schemes/{id}",
    params(("id" = Uuid, Path, description = "Assessment Scheme ID")),
    responses((status = 200, body = ())), security(("bearer" = [])), tag = "Assessment")]
pub async fn delete_scheme(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state
        .assessment_service
        .delete_assessment_scheme(&ctx, ctx.tenant_id, id)
        .await?;
    orbis_infra::adapters::report_adapter::invalidate_print_config_cache(ctx.tenant_id);
    Ok(ApiResponse::ok(()))
}

#[utoipa::path(get, path = "/api/v1/academic-policy",
    responses((status = 200, body = AcademicPolicyDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn get_current_academic_policy(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<AcademicPolicyDto>>, ApiError> {
    let settings = state.settings_repo.get_settings(ctx.tenant_id).await?;
    let inst_type =
        resolve_org_profile_type(&state, ctx.tenant_id, settings.entity_profile.as_ref()).await?;
    let policy = settings.resolved_academic_policy(ctx.tenant_id, &inst_type);
    Ok(ApiResponse::ok(academic_policy_to_dto(policy)))
}

#[utoipa::path(post, path = "/api/v1/academic-results/preview", request_body = AcademicResultPreviewRequest,
    responses((status = 200, body = AcademicResultViewDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn preview_academic_result(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<AcademicResultPreviewRequest>,
) -> Result<Json<ApiResponse<AcademicResultViewDto>>, ApiError> {
    let settings = state.settings_repo.get_settings(ctx.tenant_id).await?;
    let inst_type =
        resolve_org_profile_type(&state, ctx.tenant_id, settings.entity_profile.as_ref()).await?;
    let policy = settings.resolved_academic_policy(ctx.tenant_id, &inst_type);
    let snapshot = ResultSnapshot::new(
        ctx.tenant_id,
        p.learner_id,
        p.result_type,
        p.result_key,
        policy.policy_version,
        Utc::now(),
        p.payload,
    )
    .with_context(
        p.subject_id,
        p.period_id,
        p.calendar_id,
        ctx.user_id(),
        vec![],
    );

    let view: AcademicResultView = snapshot.into();
    let dto = academic_result_view_to_dto(view);
    Ok(ApiResponse::ok(dto))
}

#[derive(Deserialize)]
pub struct SnapshotScopeQuery {
    pub period_id: Option<Uuid>,
    pub calendar_id: Option<Uuid>,
    pub result_type: Option<String>,
}

#[derive(Deserialize)]
pub struct ApproveSnapshotsRequest {
    pub section_id: Uuid,
    pub period_id: Option<Uuid>,
    pub calendar_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct PublishSnapshotsRequest {
    pub period_id: Option<Uuid>,
    pub calendar_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub result_type: String,
}

#[derive(Deserialize)]
pub struct ReviseSnapshotsRequest {
    pub period_id: Option<Uuid>,
    pub calendar_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub result_type: String,
    pub reason: String,
}

#[derive(Serialize)]
pub struct SnapshotMutationResponse {
    pub count: u64,
}

pub async fn list_result_snapshots(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<SnapshotScopeQuery>,
) -> Result<Json<ApiResponse<Vec<AcademicResultViewDto>>>, ApiError> {
    let result_type = q.result_type.as_deref().unwrap_or("term_report_card");
    let snapshots = state
        .assessment_service
        .list_scope_snapshots(&ctx.0, q.period_id, q.calendar_id, result_type)
        .await?;
    let views = snapshots
        .into_iter()
        .map(|s| academic_result_view_to_dto(s.into()))
        .collect();
    Ok(ApiResponse::ok(views))
}

pub async fn list_result_snapshot_history(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<SnapshotScopeQuery>,
) -> Result<Json<ApiResponse<Vec<AcademicResultViewDto>>>, ApiError> {
    let result_type = q.result_type.as_deref().unwrap_or("term_report_card");
    let snapshots = state
        .assessment_service
        .list_scope_snapshot_history(&ctx.0, q.period_id, q.calendar_id, result_type)
        .await?;
    let views = snapshots
        .into_iter()
        .map(|s| academic_result_view_to_dto(s.into()))
        .collect();
    Ok(ApiResponse::ok(views))
}

pub async fn approve_result_snapshots(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<ApproveSnapshotsRequest>,
) -> Result<Json<ApiResponse<Vec<AcademicResultViewDto>>>, ApiError> {
    let snapshots = if let Some(period_id) = req.period_id {
        state
            .assessment_service
            .approve_class_term_snapshots(&ctx.0, req.section_id, period_id)
            .await?
    } else if let Some(calendar_id) = req.calendar_id {
        state
            .assessment_service
            .approve_class_annual_snapshots(&ctx.0, req.section_id, calendar_id)
            .await?
    } else {
        return Err(ApiError::bad_request(
            "Either period_id or calendar_id is required to approve snapshots",
        ));
    };
    let views = snapshots
        .into_iter()
        .map(|s| academic_result_view_to_dto(s.into()))
        .collect();
    Ok(ApiResponse::ok(views))
}

pub async fn publish_result_snapshots(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<PublishSnapshotsRequest>,
) -> Result<Json<ApiResponse<SnapshotMutationResponse>>, ApiError> {
    let count = state
        .assessment_service
        .publish_scope_snapshots(
            &ctx.0,
            req.period_id,
            req.calendar_id,
            req.section_id,
            &req.result_type,
        )
        .await?;
    Ok(ApiResponse::ok(SnapshotMutationResponse { count }))
}

pub async fn revise_result_snapshots(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<ReviseSnapshotsRequest>,
) -> Result<Json<ApiResponse<SnapshotMutationResponse>>, ApiError> {
    let count = state
        .assessment_service
        .revise_scope_snapshots(
            &ctx.0,
            req.period_id,
            req.calendar_id,
            req.section_id,
            &req.result_type,
            req.reason,
        )
        .await?;
    Ok(ApiResponse::ok(SnapshotMutationResponse { count }))
}

#[utoipa::path(post, path = "/api/v1/grades", request_body = RecordGradeRequest,
    responses((status = 201, body = GradeDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn record_grade(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<RecordGradeRequest>,
) -> Result<Json<ApiResponse<GradeDto>>, ApiError> {
    let g = state
        .assessment_service
        .record_grade(
            &ctx,
            ctx.tenant_id,
            p.period_id,
            p.student_id,
            p.enrollment_id,
            p.section_subject_id,
            p.component_code,
            p.component_id,
            p.score,
            p.max_score,
            p.is_excused.unwrap_or(false),
            p.is_exempt.unwrap_or(false),
            p.is_absent,
            p.is_deprived,
            p.change_reason,
            p.notes,
            false,
        )
        .await?;

    Ok(ApiResponse::ok(grade_to_dto(g)))
}

#[utoipa::path(post, path = "/api/v1/grades/batch", request_body = BatchRecordGradesRequest,
    responses((status = 200, body = BatchRecordGradesResponseDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn batch_record_grades(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<BatchRecordGradesRequest>,
) -> Result<Json<ApiResponse<BatchRecordGradesResponseDto>>, ApiError> {
    let items = grade_batch_items(p);

    let grades = state
        .assessment_service
        .batch_record_grades(&ctx, ctx.tenant_id, items)
        .await?;
    let dtos: Vec<GradeDto> = grades.into_iter().map(grade_to_dto).collect();
    let count = dtos.len();

    Ok(ApiResponse::ok(BatchRecordGradesResponseDto {
        grades: dtos,
        count,
    }))
}

fn grade_batch_items(p: BatchRecordGradesRequest) -> Vec<BatchGradeItem> {
    p.items
        .into_iter()
        .map(|i| BatchGradeItem {
            period_id: i.period_id,
            student_id: i.student_id,
            enrollment_id: i.enrollment_id,
            section_subject_id: i.section_subject_id,
            component_code: i.component_code,
            component_id: i.component_id,
            score: i.score,
            max_score: i.max_score,
            is_excused: i.is_excused.unwrap_or(false),
            is_exempt: i.is_exempt.unwrap_or(false),
            is_absent: i.is_absent,
            is_deprived: i.is_deprived,
            is_final: i.is_final,
            change_reason: i.change_reason,
            notes: i.notes,
        })
        .collect()
}

#[derive(Serialize, ToSchema)]
pub struct BulkGradeCountDto {
    pub count: usize,
}

#[utoipa::path(post, path = "/api/v1/grades/bulk", request_body = BatchRecordGradesRequest,
    responses((status = 200, body = BulkGradeCountDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn bulk_record_grades(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(request): Json<BatchRecordGradesRequest>,
) -> Result<Json<ApiResponse<BulkGradeCountDto>>, ApiError> {
    let count = state
        .assessment_service
        .batch_record_grades(&ctx, ctx.tenant_id, grade_batch_items(request))
        .await?
        .len();
    Ok(ApiResponse::ok(BulkGradeCountDto { count }))
}

#[utoipa::path(
    get,
    path = "/api/v1/exams/schedules/{schedule_id}/secret-grades",
    params(
        ("schedule_id" = Uuid, Path, description = "Exam schedule"),
        SecretGradesQuery
    ),
    responses((status = 200, body = Vec<SecretGradeEntryDto>)),
    security(("bearer" = [])),
    tag = "Assessment"
)]
pub async fn list_secret_grades(
    ctx: AuthContext,
    Path(schedule_id): Path<Uuid>,
    Query(query): Query<SecretGradesQuery>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<SecretGradeEntryDto>>>, ApiError> {
    let (period_id, section_subject_id, candidates) = state
        .control_service
        .list_anonymous_secret_candidates(&ctx.0, schedule_id)
        .await?;
    let grades = state
        .assessment_service
        .grade_repo
        .find_by_org_and_section_subject(ctx.tenant_id, section_subject_id)
        .await?;

    let target_component = query
        .component_code
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    let mut grade_by_student = HashMap::new();
    for grade in grades {
        if grade.period_id != period_id {
            continue;
        }
        if let Some(comp) = target_component {
            if grade.component_code.as_deref() != Some(comp) {
                continue;
            }
        }
        let student_id = grade.student_id;
        let updated_at = grade.updated_at;
        if let Some(prev) = grade_by_student.insert(student_id, grade) {
            if prev.updated_at > updated_at {
                grade_by_student.insert(student_id, prev);
            }
        }
    }

    // Never expose student_id or student names from the blind-grading API.
    let entries = candidates
        .into_iter()
        .map(|(secret_number, student_id)| {
            if let Some(grade) = grade_by_student.get(&student_id) {
                SecretGradeEntryDto {
                    secret_number,
                    component_code: grade.component_code.clone(),
                    score: Some(grade.score),
                    max_score: Some(grade.max_score),
                    is_absent: grade.is_absent,
                    is_excused: grade.is_excused,
                    is_exempt: grade.is_exempt,
                    is_deprived: grade.is_deprived,
                    recorded_at: Some(grade.updated_at),
                }
            } else {
                SecretGradeEntryDto {
                    secret_number,
                    component_code: target_component.map(str::to_owned),
                    score: None,
                    max_score: None,
                    is_absent: false,
                    is_excused: false,
                    is_exempt: false,
                    is_deprived: false,
                    recorded_at: None,
                }
            }
        })
        .collect();

    Ok(ApiResponse::ok(entries))
}

#[utoipa::path(
    post,
    path = "/api/v1/exams/schedules/{schedule_id}/secret-grades",
    params(("schedule_id" = Uuid, Path, description = "Exam schedule")),
    request_body = SecretGradeRequest,
    responses((status = 200, body = SecretGradeReceiptDto)),
    security(("bearer" = [])),
    tag = "Assessment"
)]
pub async fn record_secret_grade(
    ctx: AuthContext,
    Path(schedule_id): Path<Uuid>,
    State(state): State<AppState>,
    Json(request): Json<SecretGradeRequest>,
) -> Result<Json<ApiResponse<SecretGradeReceiptDto>>, ApiError> {
    let (student_id, _secret_id, section_subject_id_opt, period_id) = state
        .control_service
        .resolve_secret_grade_target(&ctx.0, schedule_id, &request.secret_number)
        .await?;
    let section_subject_id = section_subject_id_opt
        .ok_or_else(|| ApiError::bad_request("Exam schedule is not linked to a section subject"))?;
    let grade = state
        .assessment_service
        .record_grade(
            &ctx.0,
            ctx.tenant_id,
            period_id,
            student_id,
            None,
            section_subject_id,
            Some(request.component_code.clone()),
            request.component_id,
            request.score,
            request.max_score,
            request.is_excused,
            request.is_exempt,
            request.is_absent,
            request.is_deprived,
            request.change_reason,
            None,
            true,
        )
        .await?;

    // Never return the resolved student identity through the anonymous marking API.
    Ok(ApiResponse::ok(SecretGradeReceiptDto {
        accepted: true,
        secret_number: request.secret_number,
        component_code: grade.component_code.unwrap_or_default(),
        score: grade.score,
        max_score: grade.max_score,
        recorded_at: grade.updated_at,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/exams/schedules/{schedule_id}/secret-grades/batch",
    params(("schedule_id" = Uuid, Path, description = "Exam schedule")),
    request_body = SecretGradeBatchRequest,
    responses((status = 200, body = SecretGradeBatchReceiptDto)),
    security(("bearer" = [])),
    tag = "Assessment"
)]
pub async fn batch_record_secret_grades(
    ctx: AuthContext,
    Path(schedule_id): Path<Uuid>,
    State(state): State<AppState>,
    Json(request): Json<SecretGradeBatchRequest>,
) -> Result<Json<ApiResponse<SecretGradeBatchReceiptDto>>, ApiError> {
    if request.entries.is_empty() || request.entries.len() > 1000 {
        return Err(orbis_domain::errors::DomainError::Validation(
            "Secret-grade batches must contain between 1 and 1000 rows".into(),
        )
        .into());
    }
    let mut items = Vec::with_capacity(request.entries.len());
    let secret_numbers = request
        .entries
        .iter()
        .map(|entry| entry.secret_number.clone())
        .collect::<Vec<_>>();
    let targets = state
        .control_service
        .resolve_secret_grade_targets(&ctx.0, schedule_id, &secret_numbers)
        .await?;
    for (entry, (period_id, student_id, section_subject_id)) in request.entries.iter().zip(targets)
    {
        items.push(BatchGradeItem {
            period_id,
            student_id,
            enrollment_id: None,
            section_subject_id,
            component_code: Some(request.component_code.clone()),
            component_id: request.component_id,
            score: entry.score,
            max_score: entry.max_score,
            is_excused: entry.is_excused,
            is_exempt: entry.is_exempt,
            is_absent: entry.is_absent,
            is_deprived: entry.is_deprived,
            is_final: true,
            change_reason: entry.change_reason.clone(),
            notes: None,
        });
    }
    let grades = state
        .assessment_service
        .batch_record_grades(&ctx.0, ctx.tenant_id, items)
        .await?;
    Ok(ApiResponse::ok(SecretGradeBatchReceiptDto {
        accepted: grades.len(),
        secret_numbers,
    }))
}

fn grade_import_to_dto(
    job: orbis_domain::entities::grade_import::GradeImportJob,
    rows: Vec<orbis_domain::entities::grade_import::GradeImportRow>,
) -> GradeImportDto {
    let hide_student_identity = job.is_secret_marking;
    let job_dto = GradeImportJobDto {
        id: job.id,
        period_id: job.period_id,
        section_subject_id: job.section_subject_id,
        component_code: job.component_code,
        component_id: job.component_id,
        is_final: job.is_final,
        is_secret_marking: job.is_secret_marking,
        secret_schedule_id: job.secret_schedule_id,
        status: job.status.as_str().into(),
        row_count: job.row_count,
        valid_count: job.valid_count,
        rejected_count: job.rejected_count,
        commit_error: job.commit_error,
        source_file_name: job.source_file_name,
        source_file_sha256: job.source_file_sha256,
        approved_by: job.approved_by,
        approved_at: job.approved_at,
        created_at: job.created_at,
        committed_at: job.committed_at,
    };
    let rows = rows
        .into_iter()
        .map(|row| GradeImportRowDto {
            row_number: row.row_number,
            student_number: row.student_number,
            student_id: if hide_student_identity {
                None
            } else {
                row.student_id
            },
            enrollment_id: if hide_student_identity {
                None
            } else {
                row.enrollment_id
            },
            score: row.score,
            max_score: row.max_score,
            errors: row.errors,
            grade_id: if hide_student_identity {
                None
            } else {
                row.grade_id
            },
        })
        .collect();
    GradeImportDto { job: job_dto, rows }
}

#[utoipa::path(
    post,
    path = "/api/v1/grades/imports/preview",
    request_body = GradeImportPreviewRequest,
    responses((status = 200, body = GradeImportDto)),
    security(("bearer" = [])),
    tag = "Assessment"
)]
pub async fn preview_grade_import(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(request): Json<GradeImportPreviewRequest>,
) -> Result<Json<ApiResponse<GradeImportDto>>, ApiError> {
    let rows = request
        .rows
        .into_iter()
        .map(|row| GradeImportInputRow {
            student_number: row.student_number,
            score: row.score,
            max_score: row.max_score,
            is_absent: row.is_absent,
            is_excused: row.is_excused,
            is_exempt: row.is_exempt,
            is_deprived: row.is_deprived,
            notes: row.notes,
            input_errors: Vec::new(),
        })
        .collect();
    let (job, rows) = state
        .assessment_service
        .stage_grade_import(
            &ctx.0,
            ctx.tenant_id,
            request.period_id,
            request.section_subject_id,
            request.component_code,
            request.component_id,
            request.is_final,
            rows,
            None,
            None,
        )
        .await?;
    Ok(ApiResponse::ok(grade_import_to_dto(job, rows)))
}

#[utoipa::path(
    post,
    path = "/api/v1/exams/schedules/{schedule_id}/secret-grades/imports/preview-file",
    params(("schedule_id" = Uuid, Path, description = "Exam schedule")),
    request_body(content = SecretGradeImportFileRequest, content_type = "multipart/form-data"),
    responses((status = 200, body = GradeImportDto)),
    security(("bearer" = [])),
    tag = "Assessment"
)]
pub async fn preview_secret_grade_import_file(
    ctx: AuthContext,
    Path(schedule_id): Path<Uuid>,
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<ApiResponse<GradeImportDto>>, ApiError> {
    let mut fields = HashMap::<String, String>::new();
    let mut file: Option<(String, Vec<u8>)> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| ApiError::bad_request(format!("تعذر قراءة الطلب متعدد الأجزاء: {error}")))?
    {
        let name = field.name().unwrap_or_default().to_owned();
        if name == "file" {
            if file.is_some() {
                return Err(ApiError::bad_request("يجب إرسال ملف واحد فقط"));
            }
            let file_name = field
                .file_name()
                .and_then(|name| {
                    name.replace('\\', "/")
                        .rsplit('/')
                        .next()
                        .map(str::to_owned)
                })
                .filter(|name| !name.is_empty())
                .ok_or_else(|| ApiError::bad_request("اسم ملف الاستيراد غير صالح"))?;
            let bytes = field
                .bytes()
                .await
                .map_err(|error| ApiError::bad_request(format!("تعذر قراءة الملف: {error}")))?;
            if bytes.len() > crate::api::grade_import_parser::MAX_GRADE_IMPORT_FILE_BYTES {
                return Err(ApiError::bad_request(
                    "حجم الملف يتجاوز الحد الأقصى (8 ميغابايت)",
                ));
            }
            file = Some((file_name, bytes.to_vec()));
        } else if matches!(name.as_str(), "component_code" | "component_id") {
            if fields.contains_key(&name) {
                return Err(ApiError::bad_request(format!("حقل مكرر في الطلب: {name}")));
            }
            let value = field.text().await.map_err(|error| {
                ApiError::bad_request(format!("قيمة الحقل {name} غير صالحة: {error}"))
            })?;
            fields.insert(name, value);
        }
    }
    let component_code = fields
        .get("component_code")
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let component_id = fields
        .get("component_id")
        .filter(|value| !value.trim().is_empty())
        .map(|value| {
            Uuid::parse_str(value.trim())
                .map_err(|_| ApiError::bad_request("component_id غير صالح"))
        })
        .transpose()?;
    let (file_name, bytes) = file.ok_or_else(|| ApiError::bad_request("حقل الملف مطلوب"))?;
    let rows = crate::api::grade_import_parser::parse_secret_grade_import_file(&file_name, &bytes)
        .map_err(ApiError::bad_request)?;
    let secret_numbers = rows
        .iter()
        .map(|row| row.student_number.clone())
        .collect::<Vec<_>>();
    let (period_id, section_subject_id, resolved_students) = state
        .control_service
        .preview_secret_grade_targets(&ctx.0, schedule_id, &secret_numbers)
        .await?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let (job, rows) = state
        .assessment_service
        .stage_secret_grade_import(
            &ctx.0,
            ctx.tenant_id,
            schedule_id,
            period_id,
            section_subject_id,
            resolved_students,
            component_code,
            component_id,
            rows,
            Some(file_name),
            Some(digest),
        )
        .await?;
    Ok(ApiResponse::ok(grade_import_to_dto(job, rows)))
}

#[utoipa::path(
    get,
    path = "/api/v1/grades/imports/{id}",
    params(("id" = Uuid, Path, description = "Grade import job id")),
    responses((status = 200, body = GradeImportDto)),
    security(("bearer" = [])),
    tag = "Assessment"
)]
pub async fn get_grade_import(
    ctx: AuthContext,
    Path(id): Path<Uuid>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<GradeImportDto>>, ApiError> {
    let (job, rows) = state
        .assessment_service
        .get_grade_import(&ctx.0, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(grade_import_to_dto(job, rows)))
}

#[utoipa::path(
    post,
    path = "/api/v1/grades/imports/{id}/approve",
    params(("id" = Uuid, Path, description = "Secret grade import job id")),
    responses((status = 200, body = GradeImportDto)),
    security(("bearer" = [])),
    tag = "Assessment"
)]
pub async fn approve_secret_grade_import(
    ctx: AuthContext,
    Path(id): Path<Uuid>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<GradeImportDto>>, ApiError> {
    let (job, rows) = state
        .assessment_service
        .approve_secret_grade_import(&ctx.0, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(grade_import_to_dto(job, rows)))
}

#[utoipa::path(
    post,
    path = "/api/v1/grades/imports/{id}/commit",
    params(("id" = Uuid, Path, description = "Grade import job id")),
    responses((status = 200, body = GradeImportCommitDto)),
    security(("bearer" = [])),
    tag = "Assessment"
)]
pub async fn commit_grade_import(
    ctx: AuthContext,
    Path(id): Path<Uuid>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<GradeImportCommitDto>>, ApiError> {
    let (job, rows) = state
        .assessment_service
        .commit_grade_import(&ctx.0, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(GradeImportCommitDto {
        committed_count: rows.iter().filter(|row| row.grade_id.is_some()).count(),
        job: grade_import_to_dto(job, Vec::new()).job,
    }))
}

#[utoipa::path(delete, path = "/api/v1/grades/{id}",
    params(("id" = Uuid, Path, description = "Grade ID")),
    responses((status = 200, body = ())), security(("bearer" = [])), tag = "Assessment")]
pub async fn delete_grade(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state
        .assessment_service
        .delete_grade(&ctx, ctx.tenant_id, id)
        .await?;
    orbis_infra::adapters::report_adapter::invalidate_print_config_cache(ctx.tenant_id);
    Ok(ApiResponse::ok(()))
}

#[utoipa::path(get, path = "/api/v1/grades",
    responses((status = 200, body = Vec<GradeDto>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn list_grades(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<GradeQuery>,
) -> Result<Json<ApiResponse<Vec<GradeDto>>>, ApiError> {
    use orbis_domain::iam::{actor::Actor, permission::Permission};

    let is_academic_manager = state
        .permission_checker
        .check(&ctx, Permission::SectionWrite)
        .await
        .is_ok();

    if !is_academic_manager {
        if let Some(section_subject_id) = q.section_subject_id {
            let Actor::User(actor_id) = ctx.actor else {
                return Err(ApiError::forbidden("Subject grade access denied"));
            };
            let employee = state
                .employee_repo
                .find_by_user_id(ctx.tenant_id, actor_id)
                .await?
                .ok_or_else(|| ApiError::forbidden("Subject grade access denied"))?;
            let ss = state
                .assessment_service
                .section_subject_repo
                .find_by_id(section_subject_id)
                .await?
                .ok_or_else(|| ApiError::not_found("Section subject not found"))?;
            let emp_id = employee.id;
            let is_assigned_teacher = ss.instructor_id == Some(emp_id)
                || ss.assistant_instructor_id == Some(emp_id)
                || ss.substitute_instructor_id == Some(emp_id);
            if !is_assigned_teacher {
                return Err(ApiError::forbidden("Not assigned to teach this subject"));
            }
        }
    }

    let grades = state
        .assessment_service
        .list_grades_for_request(&ctx, q.student_id, q.section_subject_id)
        .await?;
    let dtos = grades.into_iter().map(grade_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(post, path = "/api/v1/grades/actions/calculate", request_body = CalculateGradesRequest,
    responses((status = 200, body = CalculationResultDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn calculate_grades(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CalculateGradesRequest>,
) -> Result<Json<ApiResponse<CalculationResultDto>>, ApiError> {
    let section_subject_id = p.section_subject_id.unwrap_or_else(Uuid::nil);
    let score = state
        .assessment_service
        .calculate_scheme_grades(&ctx, p.scheme_id, p.student_id, section_subject_id)
        .await?;
    Ok(ApiResponse::ok(CalculationResultDto {
        final_score: score,
        message: "Grade calculated successfully".into(),
    }))
}

#[utoipa::path(post, path = "/api/v1/grades/actions/calculate-gpa", request_body = CalculateGpaRequest,
    responses((status = 200, body = CumulativeGpaRecordDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn calculate_gpa(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CalculateGpaRequest>,
) -> Result<Json<ApiResponse<CumulativeGpaRecordDto>>, ApiError> {
    let record = state
        .assessment_service
        .calculate_gpa(&ctx, ctx.tenant_id, p.period_id, p.student_id)
        .await?;
    Ok(ApiResponse::ok(CumulativeGpaRecordDto {
        id: record.id,
        org_id: record.org_id,
        student_id: record.student_id,
        period_id: record.period_id,
        term_attempted_credits: record.term_attempted_credits,
        term_earned_credits: record.term_earned_credits,
        term_points: record.term_points,
        term_gpa: record.term_gpa,
        cumulative_attempted_credits: record.cumulative_attempted_credits,
        cumulative_earned_credits: record.cumulative_earned_credits,
        cumulative_points: record.cumulative_points,
        cumulative_gpa: record.cumulative_gpa,
        standing: format!("{:?}", record.standing),
        calculated_at: record.calculated_at,
    }))
}

#[utoipa::path(post, path = "/api/v1/grades/actions/calculate-rankings", request_body = CalculateRankingsRequest,
    responses((status = 200, body = Vec<RankingItemDto>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn calculate_rankings(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CalculateRankingsRequest>,
) -> Result<Json<ApiResponse<Vec<RankingItemDto>>>, ApiError> {
    state
        .assessment_service
        .authorize_grade_analytics(&ctx)
        .await?;
    use orbis_app::services::calculation_engine::AcademicCalculationEngine;
    let tie_policy = p.tie_policy.unwrap_or_default();

    let items_tuples: Vec<(Uuid, Decimal)> = p.items.into_iter().map(|i| (i.id, i.score)).collect();
    let rankings = AcademicCalculationEngine::compute_rankings(&items_tuples, tie_policy);

    let dtos = rankings
        .into_iter()
        .map(|(id, rank)| RankingItemDto { id, rank })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(post, path = "/api/v1/attendance", request_body = MarkAttendanceRequest,
    responses((status = 201, body = AttendanceDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn mark_attendance(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<MarkAttendanceRequest>,
) -> Result<Json<ApiResponse<AttendanceDto>>, ApiError> {
    let a = state
        .assessment_service
        .mark_attendance(
            &ctx,
            ctx.tenant_id,
            Uuid::nil(),
            p.student_id,
            Some(p.section_id),
            None,
            p.date,
            p.status,
            p.notes,
        )
        .await?;
    Ok(ApiResponse::ok(attendance_to_dto(a)))
}

#[utoipa::path(post, path = "/api/v1/attendance/batch", request_body = BatchMarkAttendanceRequest,
    responses((status = 200, body = BatchMarkAttendanceResponseDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn batch_mark_attendance(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<BatchMarkAttendanceRequest>,
) -> Result<Json<ApiResponse<BatchMarkAttendanceResponseDto>>, ApiError> {
    let items = p
        .items
        .into_iter()
        .map(|i| BatchAttendanceItem {
            student_id: i.student_id,
            status: i.status,
            notes: i.notes,
            section_subject_id: i.section_subject_id,
            scheduled_lesson_id: i.scheduled_lesson_id,
        })
        .collect();

    let list = state
        .assessment_service
        .batch_mark_attendance(&ctx, ctx.tenant_id, p.section_id, p.date, items)
        .await?;
    let dtos: Vec<AttendanceDto> = list.into_iter().map(attendance_to_dto).collect();
    let count = dtos.len();

    Ok(ApiResponse::ok(BatchMarkAttendanceResponseDto {
        attendances: dtos,
        count,
    }))
}

#[utoipa::path(delete, path = "/api/v1/attendance/{id}",
    params(("id" = Uuid, Path, description = "Attendance ID")),
    responses((status = 200, body = ())), security(("bearer" = [])), tag = "Assessment")]
pub async fn delete_attendance(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state
        .assessment_service
        .delete_attendance(&ctx, ctx.tenant_id, id)
        .await?;
    orbis_infra::adapters::report_adapter::invalidate_print_config_cache(ctx.tenant_id);
    Ok(ApiResponse::ok(()))
}

#[utoipa::path(get, path = "/api/v1/attendance",
    responses((status = 200, body = Vec<AttendanceDto>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn list_attendance(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<AttendanceQuery>,
) -> Result<Json<ApiResponse<Vec<AttendanceDto>>>, ApiError> {
    let list = state
        .assessment_service
        .list_section_attendance(&ctx, q.section_id, q.date)
        .await?;
    let dtos = list.into_iter().map(attendance_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/students/{id}/attendance",
    params(("id" = Uuid, Path, description = "Student ID")),
    responses((status = 200, body = Vec<AttendanceDto>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn list_student_attendance(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(student_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<AttendanceDto>>>, ApiError> {
    let list = state
        .assessment_service
        .list_student_attendance(&ctx, student_id)
        .await?;
    let dtos = list.into_iter().map(attendance_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(post, path = "/api/v1/behavior", request_body = RecordBehaviorRequest,
    responses((status = 201, body = BehaviorRecordDto)), security(("bearer" = [])), tag = "Assessment")]
pub async fn record_behavior(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<RecordBehaviorRequest>,
) -> Result<Json<ApiResponse<BehaviorRecordDto>>, ApiError> {
    let r = state
        .assessment_service
        .record_behavior(
            &ctx,
            ctx.tenant_id,
            p.student_id,
            p.record_type,
            p.description,
            p.points,
        )
        .await?;
    Ok(ApiResponse::ok(BehaviorRecordDto {
        id: r.id,
        student_id: r.student_id,
        org_id: r.org_id,
        reporter_id: r.reporter_id,
        record_type: r.record_type,
        description: r.description,
        points: r.points,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }))
}

#[utoipa::path(delete, path = "/api/v1/behavior/{id}",
    params(("id" = Uuid, Path, description = "Behavior Record ID")),
    responses((status = 200, body = ())), security(("bearer" = [])), tag = "Assessment")]
pub async fn delete_behavior(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state
        .assessment_service
        .delete_behavior(&ctx, ctx.tenant_id, id)
        .await?;
    orbis_infra::adapters::report_adapter::invalidate_print_config_cache(ctx.tenant_id);
    Ok(ApiResponse::ok(()))
}

#[utoipa::path(get, path = "/api/v1/behavior",
    responses((status = 200, body = Vec<BehaviorRecordDto>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn list_all_behavior(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<BehaviorRecordDto>>>, ApiError> {
    let list = state
        .assessment_service
        .list_behavior_records(&ctx, ctx.tenant_id)
        .await?;
    let dtos = list
        .into_iter()
        .map(|r| BehaviorRecordDto {
            id: r.id,
            student_id: r.student_id,
            org_id: r.org_id,
            reporter_id: r.reporter_id,
            record_type: r.record_type,
            description: r.description,
            points: r.points,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/students/{id}/behavior",
    params(("id" = Uuid, Path, description = "Student ID")),
    responses((status = 200, body = Vec<BehaviorRecordDto>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn list_student_behavior(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(student_id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<BehaviorRecordDto>>>, ApiError> {
    let list = state
        .assessment_service
        .list_student_behavior_records(&ctx, student_id)
        .await?;
    let dtos = list
        .into_iter()
        .map(|r| BehaviorRecordDto {
            id: r.id,
            student_id: r.student_id,
            org_id: r.org_id,
            reporter_id: r.reporter_id,
            record_type: r.record_type,
            description: r.description,
            points: r.points,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[derive(Deserialize, ToSchema)]
pub struct StudentTermResultQuery {
    pub period_id: Uuid,
    pub section_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct StudentAnnualResultQuery {
    pub year_id: Uuid,
    pub section_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct ClassTermResultQuery {
    pub period_id: Uuid,
}

#[derive(Deserialize, ToSchema)]
pub struct ClassAnnualResultQuery {
    pub year_id: Uuid,
}

#[derive(Deserialize, ToSchema)]
pub struct StudentCertificateResultQuery {
    pub calendar_id: Uuid,
    pub section_id: Option<Uuid>,
    /// "basic_grade9" or "secondary_thanawiya"
    pub certificate_type: String,
}

#[utoipa::path(get, path = "/api/v1/students/{id}/term-results",
    params(
        ("id" = Uuid, Path, description = "Student ID"),
        ("period_id" = Uuid, Query, description = "Term Period ID"),
        ("class_id" = Option<Uuid>, Query, description = "Optional Class ID"),
    ),
    responses((status = 200, body = StudentTermReportCard)), security(("bearer" = [])), tag = "Assessment")]
pub async fn get_student_term_results(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(student_id): Path<Uuid>,
    Query(q): Query<StudentTermResultQuery>,
) -> Result<Json<ApiResponse<StudentTermReportCard>>, ApiError> {
    let report = state
        .assessment_service
        .calculate_student_term_report_card(
            &ctx,
            ctx.tenant_id,
            student_id,
            q.period_id,
            q.section_id,
            None,
        )
        .await?;
    Ok(ApiResponse::ok(report))
}

#[utoipa::path(get, path = "/api/v1/students/{id}/annual-results",
    params(
        ("id" = Uuid, Path, description = "Student ID"),
        ("year_id" = Uuid, Query, description = "Academic Year ID"),
        ("class_id" = Option<Uuid>, Query, description = "Optional Class ID"),
    ),
    responses((status = 200, body = StudentAnnualReportCard)), security(("bearer" = [])), tag = "Assessment")]
pub async fn get_student_annual_results(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(student_id): Path<Uuid>,
    Query(q): Query<StudentAnnualResultQuery>,
) -> Result<Json<ApiResponse<StudentAnnualReportCard>>, ApiError> {
    let report = state
        .assessment_service
        .calculate_student_annual_report_card(
            &ctx,
            ctx.tenant_id,
            student_id,
            q.year_id,
            q.section_id,
            None,
        )
        .await?;
    Ok(ApiResponse::ok(report))
}

#[utoipa::path(get, path = "/api/v1/students/{id}/certificate-results",
    params(
        ("id" = Uuid, Path, description = "Student ID"),
        ("calendar_id" = Uuid, Query, description = "Academic Year/Calendar ID"),
        ("section_id" = Option<Uuid>, Query, description = "Optional Class ID"),
        ("certificate_type" = String, Query, description = "Certificate type: basic_grade9 or secondary_thanawiya"),
    ),
    responses((status = 200, body = StudentCertificateReportCard)), security(("bearer" = [])), tag = "Assessment")]
pub async fn get_student_certificate_results(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(student_id): Path<Uuid>,
    Query(q): Query<StudentCertificateResultQuery>,
) -> Result<Json<ApiResponse<StudentCertificateReportCard>>, ApiError> {
    let report = state
        .assessment_service
        .calculate_student_certificate_report_card(
            &ctx,
            ctx.tenant_id,
            student_id,
            q.calendar_id,
            q.section_id,
            q.certificate_type,
            None,
        )
        .await?;
    Ok(ApiResponse::ok(report))
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/period-results",
    params(
        ("id" = Uuid, Path, description = "Class ID"),
        ("period_id" = Uuid, Query, description = "Monthly / Sub-Period ID"),
    ),
    responses((status = 200, body = Vec<orbis_domain::entities::academic_policy::StudentPeriodReportCard>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn get_class_period_results(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(section_id): Path<Uuid>,
    Query(q): Query<ClassTermResultQuery>,
) -> Result<
    Json<ApiResponse<Vec<orbis_domain::entities::academic_policy::StudentPeriodReportCard>>>,
    ApiError,
> {
    let reports = state
        .assessment_service
        .calculate_class_period_report_cards(&ctx, ctx.tenant_id, section_id, q.period_id, None)
        .await?;
    Ok(ApiResponse::ok(reports))
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/term-results",
    params(
        ("id" = Uuid, Path, description = "Class ID"),
        ("period_id" = Uuid, Query, description = "Term Period ID"),
    ),
    responses((status = 200, body = Vec<StudentTermReportCard>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn get_class_term_results(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(section_id): Path<Uuid>,
    Query(q): Query<ClassTermResultQuery>,
) -> Result<Json<ApiResponse<Vec<StudentTermReportCard>>>, ApiError> {
    let reports = state
        .assessment_service
        .calculate_class_term_report_cards(&ctx, ctx.tenant_id, section_id, q.period_id, None)
        .await?;
    Ok(ApiResponse::ok(reports))
}

#[utoipa::path(get, path = "/api/v1/classes/{id}/annual-results",
    params(
        ("id" = Uuid, Path, description = "Class ID"),
        ("year_id" = Uuid, Query, description = "Academic Year ID"),
    ),
    responses((status = 200, body = Vec<StudentAnnualReportCard>)), security(("bearer" = [])), tag = "Assessment")]
pub async fn get_class_annual_results(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(section_id): Path<Uuid>,
    Query(q): Query<ClassAnnualResultQuery>,
) -> Result<Json<ApiResponse<Vec<StudentAnnualReportCard>>>, ApiError> {
    let reports = state
        .assessment_service
        .calculate_class_annual_report_cards(&ctx, ctx.tenant_id, section_id, q.year_id, None)
        .await?;
    Ok(ApiResponse::ok(reports))
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ClassCertificateContextsRequest {
    pub mode: Option<String>,
    pub period_id: Option<Uuid>,
    pub year_id: Option<Uuid>,
    pub student_ids: Option<Vec<Uuid>>,
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ClassCertificateContextsResponse {
    pub document_type: String,
    pub contexts: Vec<serde_json::Value>,
}

fn dec_f64(value: Decimal) -> f64 {
    use rust_decimal::prelude::ToPrimitive;
    value.to_f64().unwrap_or(0.0)
}

fn localized_name(is_rtl: bool, name: &str, name_ar: Option<&str>) -> String {
    if is_rtl {
        name_ar
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(name)
            .to_string()
    } else {
        name.to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn build_certificate_context_envelope(
    student_id: Uuid,
    student_name: &str,
    student_name_ar: Option<&str>,
    student_number: Option<&str>,
    section_name: &str,
    rank_in_class: Option<u32>,
    rank_is_tied: bool,
    total_students_in_class: usize,
    status: &str,
    period_id: Option<Uuid>,
    period_type: &str,
    assessment_role: &str,
    assessment_scheme_id: Option<Uuid>,
    period_name: &str,
    year_id: Option<Uuid>,
    calendar_name: &str,
    total_score: Decimal,
    max_possible_score: Decimal,
    overall_percentage: Decimal,
    gpa: Option<Decimal>,
    subjects: Vec<serde_json::Value>,
) -> serde_json::Value {
    let rank_val = rank_in_class
        .map(|r| serde_json::json!(r))
        .unwrap_or_else(|| serde_json::json!("-"));
    let gpa_val = gpa
        .map(|g| serde_json::json!(dec_f64(g)))
        .unwrap_or_else(|| serde_json::json!("-"));

    serde_json::json!({
        "student": {
            "id": student_id,
            "name": student_name,
            "full_name": student_name,
            "fullName": student_name,
            "name_ar": student_name_ar.unwrap_or(student_name),
            "full_name_ar": student_name_ar.unwrap_or(student_name),
            "fullNameAr": student_name_ar.unwrap_or(student_name),
            "student_number": student_number.unwrap_or(""),
            "studentNumber": student_number.unwrap_or(""),
            "sectionName": section_name,
            "section_name": section_name,
            "rankInClass": rank_val,
            "rank_in_class": rank_val,
            "rankIsTied": rank_is_tied,
            "rank_is_tied": rank_is_tied,
            "totalStudentsInClass": total_students_in_class,
            "total_students_in_class": total_students_in_class,
            "status": status,
        },
        "report": {
            "periodId": period_id,
            "period_id": period_id,
            "periodType": period_type,
            "period_type": period_type,
            "assessmentRole": assessment_role,
            "assessment_role": assessment_role,
            "assessmentSchemeId": assessment_scheme_id,
            "assessment_scheme_id": assessment_scheme_id,
            "periodName": period_name,
            "period_name": period_name,
            "academicCalendarName": calendar_name,
            "academic_calendar_name": calendar_name,
            "totalScore": dec_f64(total_score),
            "total_score": dec_f64(total_score),
            "maxPossibleScore": dec_f64(max_possible_score),
            "max_possible_score": dec_f64(max_possible_score),
            "overallPercentage": dec_f64(overall_percentage),
            "overall_percentage": dec_f64(overall_percentage),
            "gpa": gpa_val,
            "status": status,
            "subjects": subjects,
        },
        "AcademicCalendar": {
            "id": year_id,
            "name": calendar_name,
        },
        "subjects": subjects,
        "items": subjects,
        "grades": subjects,
    })
}

fn period_card_to_context(
    card: StudentPeriodReportCard,
    is_rtl: bool,
    rank_is_tied: bool,
    period_type: &str,
    assessment_role: &str,
    assessment_scheme_id: Option<Uuid>,
    period_name: &str,
    year_id: Option<Uuid>,
    calendar_name: &str,
) -> serde_json::Value {
    let subjects = card
        .subjects
        .into_iter()
        .map(|subj| {
            let mut map = serde_json::Map::new();
            for comp in &subj.breakdown.components {
                map.insert(comp.code.clone(), serde_json::json!(dec_f64(comp.score)));
            }
            let total = dec_f64(subj.breakdown.total);
            map.insert(
                "subjectName".into(),
                serde_json::json!(localized_name(
                    is_rtl,
                    &subj.subject_name,
                    subj.subject_name_ar.as_deref()
                )),
            );
            map.insert("subjectCode".into(), serde_json::json!(subj.subject_code));
            map.insert("creditHours".into(), serde_json::json!(0));
            map.insert("courseworkScore".into(), serde_json::json!(total));
            map.insert("examScore".into(), serde_json::json!(0));
            map.insert("totalScore".into(), serde_json::json!(total));
            map.insert(
                "maxScore".into(),
                serde_json::json!(dec_f64(subj.breakdown.total_max)),
            );
            map.insert(
                "percentage".into(),
                serde_json::json!(dec_f64(subj.percentage)),
            );
            map.insert(
                "gradeLetter".into(),
                serde_json::json!(subj.letter_grade.unwrap_or_else(|| "-".to_string())),
            );
            map.insert("status".into(), serde_json::json!(subj.status.to_string()));
            map.insert("originalScore".into(), serde_json::Value::Null);
            map.insert("graceMarks".into(), serde_json::Value::Null);
            map.insert("isGraceApplied".into(), serde_json::json!(false));
            map.insert("isResit".into(), serde_json::json!(false));
            serde_json::Value::Object(map)
        })
        .collect();

    let localized_section_name =
        localized_name(is_rtl, &card.section_name, card.section_name_ar.as_deref());
    let localized_student_name =
        localized_name(is_rtl, &card.student_name, card.student_name_ar.as_deref());
    build_certificate_context_envelope(
        card.student_id,
        &localized_student_name,
        card.student_name_ar.as_deref(),
        card.student_number.as_deref(),
        &localized_section_name,
        card.rank_in_class,
        rank_is_tied,
        card.total_students_in_class,
        &card.status.to_string(),
        Some(card.period_id),
        period_type,
        assessment_role,
        assessment_scheme_id,
        period_name,
        year_id,
        calendar_name,
        card.total_score,
        card.max_possible_score,
        card.overall_percentage,
        None,
        subjects,
    )
}

fn term_card_to_context(
    card: StudentTermReportCard,
    is_rtl: bool,
    rank_is_tied: bool,
    period_type: &str,
    assessment_role: &str,
    assessment_scheme_id: Option<Uuid>,
    period_name: &str,
    year_id: Option<Uuid>,
    calendar_name: &str,
) -> serde_json::Value {
    let subjects = card
        .subjects
        .into_iter()
        .map(|subj| {
            let mut map = serde_json::Map::new();
            for period_res in &subj.monthly_results {
                for comp in &period_res.breakdown.components {
                    let prev = map.get(&comp.code).and_then(|v| v.as_f64()).unwrap_or(0.0);
                    map.insert(
                        comp.code.clone(),
                        serde_json::json!(prev + dec_f64(comp.score)),
                    );
                }
            }
            map.insert(
                "subjectName".into(),
                serde_json::json!(localized_name(
                    is_rtl,
                    &subj.subject_name,
                    subj.subject_name_ar.as_deref()
                )),
            );
            map.insert("subjectCode".into(), serde_json::json!(subj.subject_code));
            map.insert(
                "creditHours".into(),
                serde_json::json!(dec_f64(subj.credit_hours)),
            );
            map.insert(
                "courseworkScore".into(),
                serde_json::json!(dec_f64(subj.monthly_contribution)),
            );
            map.insert(
                "examScore".into(),
                serde_json::json!(subj.term_final_exam.map(dec_f64).unwrap_or(0.0)),
            );
            map.insert(
                "totalScore".into(),
                serde_json::json!(dec_f64(subj.term_total)),
            );
            map.insert("maxScore".into(), serde_json::json!(dec_f64(subj.term_max)));
            map.insert(
                "percentage".into(),
                serde_json::json!(dec_f64(subj.percentage)),
            );
            map.insert(
                "gradeLetter".into(),
                serde_json::json!(subj.letter_grade.unwrap_or_else(|| "-".to_string())),
            );
            map.insert("status".into(), serde_json::json!(subj.status.to_string()));
            map.insert("originalScore".into(), serde_json::Value::Null);
            map.insert("graceMarks".into(), serde_json::Value::Null);
            map.insert("isGraceApplied".into(), serde_json::json!(false));
            map.insert("isResit".into(), serde_json::json!(false));
            serde_json::Value::Object(map)
        })
        .collect();

    let localized_section_name =
        localized_name(is_rtl, &card.section_name, card.section_name_ar.as_deref());
    let localized_student_name =
        localized_name(is_rtl, &card.student_name, card.student_name_ar.as_deref());
    build_certificate_context_envelope(
        card.student_id,
        &localized_student_name,
        card.student_name_ar.as_deref(),
        card.student_number.as_deref(),
        &localized_section_name,
        card.rank_in_class,
        rank_is_tied,
        card.total_students_in_class,
        &card.status.to_string(),
        Some(card.period_id),
        period_type,
        assessment_role,
        assessment_scheme_id,
        period_name,
        year_id,
        calendar_name,
        card.total_score,
        card.max_possible_score,
        card.overall_percentage,
        card.gpa,
        subjects,
    )
}

fn annual_card_to_context(
    card: StudentAnnualReportCard,
    is_rtl: bool,
    rank_is_tied: bool,
    year_id: Uuid,
    calendar_name: &str,
) -> serde_json::Value {
    let cal_name = if calendar_name.is_empty() {
        card.academic_calendar_name.clone()
    } else {
        calendar_name.to_string()
    };

    let subjects = card
        .subjects
        .into_iter()
        .enumerate()
        .map(|(idx, subj)| {
            let mut map = serde_json::Map::new();
            let mut total_coursework = 0.0_f64;
            let mut total_exam = 0.0_f64;

            for term_entry in &subj.term_results {
                if let Some(res) = &term_entry.result {
                    total_coursework += dec_f64(res.monthly_contribution);
                    total_exam += res.term_final_exam.map(dec_f64).unwrap_or(0.0);
                    for period_res in &res.monthly_results {
                        for comp in &period_res.breakdown.components {
                            let prev = map.get(&comp.code).and_then(|v| v.as_f64()).unwrap_or(0.0);
                            map.insert(
                                comp.code.clone(),
                                serde_json::json!(prev + dec_f64(comp.score)),
                            );
                        }
                    }
                }
                let term_score = dec_f64(term_entry.weighted_contribution);
                map.insert(
                    format!("term_{}", term_entry.term_code),
                    serde_json::json!(term_score),
                );
            }

            let t1_cw = subj
                .term_1_result
                .as_ref()
                .map(|r| dec_f64(r.monthly_contribution))
                .unwrap_or(0.0);
            let t1_ex = subj
                .term_1_result
                .as_ref()
                .and_then(|r| r.term_final_exam)
                .map(dec_f64)
                .unwrap_or(0.0);
            let t1_total = subj
                .term_1_result
                .as_ref()
                .map(|r| dec_f64(r.term_total))
                .unwrap_or(0.0);
            let t2_cw = subj
                .term_2_result
                .as_ref()
                .map(|r| dec_f64(r.monthly_contribution))
                .unwrap_or(0.0);
            let t2_ex = subj
                .term_2_result
                .as_ref()
                .and_then(|r| r.term_final_exam)
                .map(dec_f64)
                .unwrap_or(0.0);
            let t2_total = subj
                .term_2_result
                .as_ref()
                .map(|r| dec_f64(r.term_total))
                .unwrap_or(0.0);

            if subj.term_results.is_empty() {
                total_coursework = t1_cw + t2_cw;
                total_exam = t1_ex + t2_ex;
            }

            let annual_total = dec_f64(subj.annual_total);
            let annual_max = dec_f64(subj.annual_max);
            let annual_min = if annual_max > 0.0 {
                (annual_max * 0.5 * 100.0).round() / 100.0
            } else {
                50.0
            };
            let subject_name =
                localized_name(is_rtl, &subj.subject_name, subj.subject_name_ar.as_deref());
            map.extend(serde_json::Map::from_iter([
                ("subject_id".into(), serde_json::json!(subj.subject_id)),
                ("subjectId".into(), serde_json::json!(subj.subject_id)),
                (
                    "subject_name_ar".into(),
                    serde_json::json!(
                        subj.subject_name_ar
                            .as_deref()
                            .unwrap_or(&subj.subject_name)
                    ),
                ),
                (
                    "term1_coursework".into(),
                    serde_json::json!(subj.term_1_result.as_ref().map(|_| t1_cw)),
                ),
                (
                    "term1_exam".into(),
                    serde_json::json!(
                        subj.term_1_result
                            .as_ref()
                            .and_then(|result| result.term_final_exam)
                            .map(dec_f64)
                    ),
                ),
                (
                    "term1_total".into(),
                    serde_json::json!(subj.term_1_result.as_ref().map(|_| t1_total)),
                ),
                (
                    "term2_coursework".into(),
                    serde_json::json!(subj.term_2_result.as_ref().map(|_| t2_cw)),
                ),
                (
                    "term2_exam".into(),
                    serde_json::json!(
                        subj.term_2_result
                            .as_ref()
                            .and_then(|result| result.term_final_exam)
                            .map(dec_f64)
                    ),
                ),
                (
                    "term2_total".into(),
                    serde_json::json!(subj.term_2_result.as_ref().map(|_| t2_total)),
                ),
                ("annual_max".into(), serde_json::json!(annual_max)),
            ]));
            let grade_letter = subj.letter_grade.unwrap_or_else(|| "-".to_string());

            map.insert("seq".into(), serde_json::json!(idx + 1));
            map.insert("subjectName".into(), serde_json::json!(subject_name));
            map.insert("subject_name".into(), serde_json::json!(subject_name));
            map.insert("subjectCode".into(), serde_json::json!(subj.subject_code));
            map.insert(
                "creditHours".into(),
                serde_json::json!(dec_f64(subj.credit_hours)),
            );
            map.insert("max_score".into(), serde_json::json!(annual_max));
            map.insert("min_score".into(), serde_json::json!(annual_min));
            map.insert(
                "courseworkScore".into(),
                serde_json::json!(total_coursework),
            );
            map.insert("examScore".into(), serde_json::json!(total_exam));
            map.insert("term1Coursework".into(), serde_json::json!(t1_cw));
            map.insert("term1Exam".into(), serde_json::json!(t1_ex));
            map.insert("term1Score".into(), serde_json::json!(t1_total));
            map.insert("term2Coursework".into(), serde_json::json!(t2_cw));
            map.insert("term2Exam".into(), serde_json::json!(t2_ex));
            map.insert("term2Score".into(), serde_json::json!(t2_total));
            map.insert("t1_coursework".into(), serde_json::json!(t1_cw));
            map.insert("t1_exam".into(), serde_json::json!(t1_ex));
            map.insert("t1_total".into(), serde_json::json!(t1_total));
            map.insert("t2_coursework".into(), serde_json::json!(t2_cw));
            map.insert("t2_exam".into(), serde_json::json!(t2_ex));
            map.insert("t2_total".into(), serde_json::json!(t2_total));
            map.insert("totalScore".into(), serde_json::json!(annual_total));
            map.insert("annual_total".into(), serde_json::json!(annual_total));
            map.insert("maxScore".into(), serde_json::json!(annual_max));
            map.insert(
                "percentage".into(),
                serde_json::json!(dec_f64(subj.percentage)),
            );
            map.insert("letter_grade".into(), serde_json::json!(grade_letter));
            map.insert("gradeLetter".into(), serde_json::json!(grade_letter));
            map.insert("appreciation".into(), serde_json::json!(grade_letter));
            map.insert("status".into(), serde_json::json!(subj.status.to_string()));
            map.insert(
                "originalScore".into(),
                serde_json::json!(subj.original_score.map(dec_f64)),
            );
            map.insert(
                "graceMarks".into(),
                serde_json::json!(subj.grace_marks_applied.map(dec_f64)),
            );
            map.insert(
                "isGraceApplied".into(),
                serde_json::json!(subj.grace_marks_applied.is_some()),
            );
            map.insert("isResit".into(), serde_json::json!(subj.is_resit));
            serde_json::Value::Object(map)
        })
        .collect();

    let localized_section_name =
        localized_name(is_rtl, &card.section_name, card.section_name_ar.as_deref());
    let localized_student_name =
        localized_name(is_rtl, &card.student_name, card.student_name_ar.as_deref());
    let mut context = build_certificate_context_envelope(
        card.student_id,
        &localized_student_name,
        card.student_name_ar.as_deref(),
        card.student_number.as_deref(),
        &localized_section_name,
        card.rank_in_class,
        rank_is_tied,
        card.total_students_in_class,
        &card.status.to_string(),
        None,
        "annual",
        "annual_final_exam",
        None,
        &cal_name,
        Some(year_id),
        &cal_name,
        card.total_score,
        card.max_possible_score,
        card.overall_percentage,
        card.cumulative_gpa,
        subjects,
    );
    context["student"]["section_name_ar"] = serde_json::json!(
        card.section_name_ar
            .as_deref()
            .unwrap_or(&card.section_name)
    );
    context["student"]["section_name_en"] = serde_json::json!(card.section_name);
    context
}

#[utoipa::path(post, path = "/api/v1/classes/{id}/certificate-contexts",
    request_body = ClassCertificateContextsRequest,
    responses((status = 200, body = ClassCertificateContextsResponse)),
    security(("bearer" = [])), tag = "Assessment")]
pub async fn get_class_certificate_contexts(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(section_id): Path<Uuid>,
    Json(req): Json<ClassCertificateContextsRequest>,
) -> Result<Json<ApiResponse<ClassCertificateContextsResponse>>, ApiError> {
    let response = resolve_class_certificate_contexts(&state, &ctx, section_id, req).await?;
    Ok(ApiResponse::ok(response))
}

pub(crate) async fn resolve_class_certificate_contexts(
    state: &AppState,
    ctx: &orbis_app::context::RequestContext,
    section_id: Uuid,
    req: ClassCertificateContextsRequest,
) -> Result<ClassCertificateContextsResponse, ApiError> {
    let is_rtl = orbis_domain::entities::report::ReportLocale::from_str(
        req.locale.as_deref().unwrap_or("ar"),
    )
    .is_rtl();
    let student_filter: Option<std::collections::HashSet<Uuid>> = req
        .student_ids
        .filter(|ids| !ids.is_empty())
        .map(|ids| ids.into_iter().collect());

    let mode = req.mode.as_deref().unwrap_or(if req.period_id.is_some() {
        "period"
    } else {
        "annual"
    });

    if mode == "annual" {
        let year_id = req.year_id.ok_or_else(|| {
            ApiError::bad_request("year_id is required when mode is annual".to_string())
        })?;
        let years = state.calendar_service.list_years(ctx.tenant_id).await?;
        let cal_name = years
            .into_iter()
            .find(|y| y.id == year_id)
            .map(|y| localized_name(is_rtl, &y.name, y.name_ar.as_deref()))
            .unwrap_or_default();

        let cards = state
            .assessment_service
            .calculate_class_annual_report_cards(ctx, ctx.tenant_id, section_id, year_id, None)
            .await?;

        let mut rank_counts: HashMap<u32, usize> = HashMap::new();
        for c in &cards {
            if let Some(r) = c.rank_in_class {
                *rank_counts.entry(r).or_insert(0) += 1;
            }
        }

        let ids: Vec<_> = cards
            .iter()
            .filter(|card| {
                student_filter
                    .as_ref()
                    .is_none_or(|set| set.contains(&card.student_id))
            })
            .map(|card| card.student_id)
            .collect();
        let details: HashMap<_, _> = if ids.is_empty() {
            HashMap::new()
        } else {
            state
                .student_repo
                .find_details_by_ids(&ids)
                .await?
                .into_iter()
                .filter(|detail| detail.student.org_id == ctx.tenant_id)
                .map(|detail| (detail.student.id, detail))
                .collect()
        };
        let section = state
            .section_repo
            .find_by_id(section_id)
            .await?
            .filter(|section| section.org_id == ctx.tenant_id);
        let contexts = cards
            .into_iter()
            .filter(|c| {
                student_filter
                    .as_ref()
                    .is_none_or(|set| set.contains(&c.student_id))
            })
            .map(|c| {
                let is_tied = c
                    .rank_in_class
                    .is_some_and(|r| rank_counts.get(&r).copied().unwrap_or(0) > 1);
                let detail = details.get(&c.student_id);
                let mut context = annual_card_to_context(c, is_rtl, is_tied, year_id, &cal_name);
                let fields = &mut context["student"];
                if let Some(level) = section.as_ref().and_then(|s| s.level.as_deref()) {
                    fields["grade_level"] = serde_json::json!(level);
                }
                if let Some(detail) = detail {
                    let person = &detail.person;
                    fields["name_ar"] = serde_json::json!(
                        person.full_name_ar().unwrap_or_else(|| person.full_name())
                    );
                    let name_en = person.full_name();
                    if !name_en
                        .chars()
                        .any(|ch| ('\u{0600}'..='\u{06ff}').contains(&ch))
                    {
                        fields["name_en"] = serde_json::json!(name_en);
                    }
                    let (sex_ar, sex_en) = match person
                        .gender
                        .as_deref()
                        .map(str::to_ascii_lowercase)
                        .as_deref()
                    {
                        Some("male" | "m" | "ذكر") => ("ذكر", "Male"),
                        Some("female" | "f" | "أنثى") => ("أنثى", "Female"),
                        _ => ("", ""),
                    };
                    fields["sex_ar"] = serde_json::json!(sex_ar);
                    fields["sex_en"] = serde_json::json!(sex_en);
                    fields["birth_date"] =
                        serde_json::json!(person.birth_date.map(|d| d.to_string()));
                    fields["birth_place"] = serde_json::json!(person.place_of_birth);
                    fields["nationality"] = serde_json::json!(person.nationality);
                    fields["school_number"] = detail
                        .student
                        .meta
                        .get("school_number")
                        .cloned()
                        .unwrap_or_default();
                }
                context
            })
            .collect();

        return Ok(ClassCertificateContextsResponse {
            document_type: "ANNUAL_CERTIFICATE".to_string(),
            contexts,
        });
    }

    let period_id = req.period_id.ok_or_else(|| {
        ApiError::bad_request("period_id is required when mode is period".to_string())
    })?;
    let period = state
        .period_repo
        .find_by_id(period_id)
        .await?
        .filter(|p| p.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found(format!("Academic period {period_id} not found")))?;

    let years = state.calendar_service.list_years(ctx.tenant_id).await?;
    let cal_name = years
        .into_iter()
        .find(|y| y.id == period.year_id)
        .map(|y| localized_name(is_rtl, &y.name, y.name_ar.as_deref()))
        .unwrap_or_default();

    let period_type_str = period.period_type.to_string();
    let role_str = period.assessment_role().unwrap_or_default().to_string();
    let scheme_id = period.assessment_scheme_id();
    let period_name = localized_name(is_rtl, &period.name, period.name_ar.as_deref());
    let is_monthly = period.period_type.is_sub_period()
        || matches!(role_str.as_str(), "monthly_assessment" | "monthly_exam");

    if is_monthly {
        let cards = state
            .assessment_service
            .calculate_class_period_report_cards(ctx, ctx.tenant_id, section_id, period_id, None)
            .await?;

        let mut rank_counts: HashMap<u32, usize> = HashMap::new();
        for c in &cards {
            if let Some(r) = c.rank_in_class {
                *rank_counts.entry(r).or_insert(0) += 1;
            }
        }

        let contexts = cards
            .into_iter()
            .filter(|c| {
                student_filter
                    .as_ref()
                    .is_none_or(|set| set.contains(&c.student_id))
            })
            .map(|c| {
                let is_tied = c
                    .rank_in_class
                    .is_some_and(|r| rank_counts.get(&r).copied().unwrap_or(0) > 1);
                period_card_to_context(
                    c,
                    is_rtl,
                    is_tied,
                    &period_type_str,
                    &role_str,
                    scheme_id,
                    &period_name,
                    Some(period.year_id),
                    &cal_name,
                )
            })
            .collect();

        return Ok(ClassCertificateContextsResponse {
            document_type: "MONTHLY_CERTIFICATE".to_string(),
            contexts,
        });
    }

    let cards = state
        .assessment_service
        .calculate_class_term_report_cards(ctx, ctx.tenant_id, section_id, period_id, None)
        .await?;

    let mut rank_counts: HashMap<u32, usize> = HashMap::new();
    for c in &cards {
        if let Some(r) = c.rank_in_class {
            *rank_counts.entry(r).or_insert(0) += 1;
        }
    }

    let contexts = cards
        .into_iter()
        .filter(|c| {
            student_filter
                .as_ref()
                .is_none_or(|set| set.contains(&c.student_id))
        })
        .map(|c| {
            let is_tied = c
                .rank_in_class
                .is_some_and(|r| rank_counts.get(&r).copied().unwrap_or(0) > 1);
            term_card_to_context(
                c,
                is_rtl,
                is_tied,
                &period_type_str,
                &role_str,
                scheme_id,
                &period_name,
                Some(period.year_id),
                &cal_name,
            )
        })
        .collect();

    Ok(ClassCertificateContextsResponse {
        document_type: "TERM_CERTIFICATE".to_string(),
        contexts,
    })
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/assessment-schemes",
            post(create_scheme).get(list_schemes),
        )
        .route(
            "/api/v1/assessment-schemes/:id",
            get(get_scheme).put(update_scheme).delete(delete_scheme),
        )
        .route("/api/v1/academic-policy", get(get_current_academic_policy))
        .route(
            "/api/v1/academic-results/preview",
            post(preview_academic_result),
        )
        .route(
            "/api/v1/academic-results/snapshots",
            get(list_result_snapshots),
        )
        .route(
            "/api/v1/academic-results/snapshots/history",
            get(list_result_snapshot_history),
        )
        .route(
            "/api/v1/academic-results/approve",
            post(approve_result_snapshots),
        )
        .route(
            "/api/v1/academic-results/publish",
            post(publish_result_snapshots),
        )
        .route(
            "/api/v1/academic-results/revise",
            post(revise_result_snapshots),
        )
        .route("/api/v1/grades", post(record_grade).get(list_grades))
        .route(
            "/api/v1/grades/batch",
            post(batch_record_grades).layer(DefaultBodyLimit::max(32 * 1024 * 1024)),
        )
        .route(
            "/api/v1/grades/bulk",
            post(bulk_record_grades).layer(DefaultBodyLimit::max(32 * 1024 * 1024)),
        )
        .route("/api/v1/grades/imports/preview", post(preview_grade_import))
        .route("/api/v1/grades/imports/:id", get(get_grade_import))
        .route(
            "/api/v1/grades/imports/:id/commit",
            post(commit_grade_import),
        )
        .route(
            "/api/v1/grades/imports/:id/approve",
            post(approve_secret_grade_import),
        )
        .route(
            "/api/v1/exams/schedules/:schedule_id/secret-grades",
            get(list_secret_grades).post(record_secret_grade),
        )
        .route(
            "/api/v1/exams/schedules/:schedule_id/secret-grades/batch",
            post(batch_record_secret_grades),
        )
        .route(
            "/api/v1/exams/schedules/:schedule_id/secret-grades/imports/preview-file",
            post(preview_secret_grade_import_file).layer(DefaultBodyLimit::max(
                crate::api::grade_import_parser::MAX_GRADE_IMPORT_FILE_BYTES + 512 * 1024,
            )),
        )
        .route("/api/v1/grades/:id", delete(delete_grade))
        .route("/api/v1/grades/actions/calculate", post(calculate_grades))
        .route("/api/v1/grades/actions/calculate-gpa", post(calculate_gpa))
        .route(
            "/api/v1/grades/actions/calculate-rankings",
            post(calculate_rankings),
        )
        .route(
            "/api/v1/attendance",
            post(mark_attendance).get(list_attendance),
        )
        .route("/api/v1/attendance/batch", post(batch_mark_attendance))
        .route("/api/v1/attendance/:id", delete(delete_attendance))
        .route(
            "/api/v1/students/:id/attendance",
            get(list_student_attendance),
        )
        .route(
            "/api/v1/students/:id/term-results",
            get(get_student_term_results),
        )
        .route(
            "/api/v1/students/:id/annual-results",
            get(get_student_annual_results),
        )
        .route(
            "/api/v1/classes/:id/period-results",
            get(get_class_period_results),
        )
        .route(
            "/api/v1/classes/:id/term-results",
            get(get_class_term_results),
        )
        .route(
            "/api/v1/classes/:id/annual-results",
            get(get_class_annual_results),
        )
        .route(
            "/api/v1/classes/:id/certificate-contexts",
            post(get_class_certificate_contexts),
        )
        .route(
            "/api/v1/behavior",
            post(record_behavior).get(list_all_behavior),
        )
        .route("/api/v1/behavior/:id", delete(delete_behavior))
        .route("/api/v1/students/:id/behavior", get(list_student_behavior))
        .route(
            "/api/v1/students/:id/certificate-results",
            get(get_student_certificate_results),
        )
}
