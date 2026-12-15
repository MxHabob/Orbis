//! Academic routes — Subjects, Classes, SectionSubjects.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_app::services::academic_service::{
    AssignSectionSubjectInput, BatchUpdateSectionSubjectsInput, CopyPeriodSectionSubjectsInput,
    CreateSectionInput, CreateSubjectInput, UpdateSectionInput, UpdateSectionSubjectInput,
    UpdateSubjectInput,
};
use orbis_domain::queries::filters::{SectionFilter, SectionSubjectFilter};

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;

// ── DTOs ────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct SubjectDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub unit_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub subject_type: String,
    pub credit_hours: Option<Decimal>,
    pub workload_units: Option<Decimal>,
    pub theory_hours: Option<Decimal>,
    pub practical_hours: Option<Decimal>,
    pub is_core: bool,
    pub is_elective: bool,
    pub is_lab_required: bool,
    pub max_students_per_section: Option<u32>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i32>,
    pub default_scheme_id: Option<Uuid>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateSubjectRequest {
    pub unit_id: Option<Uuid>,
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub code: String,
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
    pub description: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub subject_type: Option<String>,
    pub credit_hours: Option<Decimal>,
    pub workload_units: Option<Decimal>,
    pub theory_hours: Option<Decimal>,
    pub practical_hours: Option<Decimal>,
    pub is_core: Option<bool>,
    pub is_elective: Option<bool>,
    pub is_lab_required: Option<bool>,
    pub max_students_per_section: Option<u32>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub color: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub icon: Option<String>,
    pub sort_order: Option<i32>,
    #[serde(default)]
    pub default_scheme_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateSubjectRequest {
    pub unit_id: Option<Uuid>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub code: Option<String>,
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
    pub description: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub subject_type: Option<String>,
    pub credit_hours: Option<Decimal>,
    pub workload_units: Option<Decimal>,
    pub theory_hours: Option<Decimal>,
    pub practical_hours: Option<Decimal>,
    pub is_core: Option<bool>,
    pub is_elective: Option<bool>,
    pub is_lab_required: Option<bool>,
    pub max_students_per_section: Option<u32>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub color: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub icon: Option<String>,
    pub sort_order: Option<i32>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_nullable_field"
    )]
    #[schema(value_type = Option<Uuid>)]
    pub default_scheme_id: Option<Option<Uuid>>,
    pub is_active: Option<bool>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct SectionDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub unit_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
    pub section_type: String,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub level: Option<String>,
    pub division: Option<String>,
    pub track: Option<String>,
    pub homeroom_teacher_id: Option<Uuid>,
    pub capacity: Option<i32>,
    pub current_students: Option<i32>,
    pub room_id: Option<Uuid>,
    pub color: Option<String>,
    pub assessment_scheme_id: Option<Uuid>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct SectionSummaryItemDto {
    pub section: SectionDto,
    pub active_students: i64,
    pub subject_count: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct SectionsSummaryDto {
    pub period_id: Option<Uuid>,
    pub total_sections: i64,
    pub total_enrolled_students: i64,
    pub average_section_size: i64,
    pub total_capacity: i64,
    pub branch_capacity: i64,
    pub effective_capacity: i64,
    pub occupancy_rate: f64,
    pub total_subjects: i64,
    pub total_rooms: i64,
    pub rooms_capacity: i64,
    pub items: Vec<SectionSummaryItemDto>,
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct SectionsSummaryQuery {
    pub period_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateSectionRequest {
    pub unit_id: Option<Uuid>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub section_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub code: Option<String>,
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
    pub level: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub track: Option<String>,
    pub capacity: Option<i32>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub color: Option<String>,
    #[serde(default)]
    pub assessment_scheme_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateSectionRequest {
    pub unit_id: Option<Uuid>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub section_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub code: Option<String>,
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
    pub level: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub track: Option<String>,
    pub capacity: Option<i32>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub color: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_nullable_field"
    )]
    #[schema(value_type = Option<Uuid>)]
    pub assessment_scheme_id: Option<Option<Uuid>>,
    pub is_active: Option<bool>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct SectionSubjectDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub section_id: Uuid,
    pub subject_id: Uuid,
    pub period_id: Uuid,
    pub instructor_id: Option<Uuid>,
    pub assistant_instructor_id: Option<Uuid>,
    pub substitute_instructor_id: Option<Uuid>,
    pub scheme_id: Option<Uuid>,
    pub weekly_hours: Option<i32>,
    pub theory_hours: Option<i32>,
    pub practical_hours: Option<i32>,
    pub assessment_config: Option<serde_json::Value>,
    pub grade_groups: Option<serde_json::Value>,
    pub capacity: Option<i32>,
    pub status: String,
    pub is_active: bool,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, ToSchema)]
pub struct AssignSectionSubjectRequest {
    pub section_id: Uuid,
    pub subject_id: Uuid,
    pub period_id: Uuid,
    pub instructor_id: Option<Uuid>,
    pub assistant_instructor_id: Option<Uuid>,
    pub substitute_instructor_id: Option<Uuid>,
    pub scheme_id: Option<Uuid>,
    pub weekly_hours: Option<i32>,
    pub theory_hours: Option<i32>,
    pub practical_hours: Option<i32>,
    pub assessment_config: Option<serde_json::Value>,
    pub grade_groups: Option<serde_json::Value>,
    pub capacity: Option<i32>,
    pub status: Option<String>,
}

use super::serde_helpers::deserialize_nullable_field;

#[derive(Deserialize, ToSchema)]
pub struct UpdateSectionSubjectRequest {
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub instructor_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub assistant_instructor_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub substitute_instructor_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub scheme_id: Option<Option<Uuid>>,
    pub weekly_hours: Option<i32>,
    pub theory_hours: Option<i32>,
    pub practical_hours: Option<i32>,
    pub assessment_config: Option<serde_json::Value>,
    pub grade_groups: Option<serde_json::Value>,
    pub capacity: Option<i32>,
    pub status: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
pub struct BatchUpdateSectionSubjectsRequest {
    pub ids: Vec<Uuid>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub instructor_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub assistant_instructor_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub substitute_instructor_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub scheme_id: Option<Option<Uuid>>,
    pub weekly_hours: Option<i32>,
    pub status: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
pub struct CopyPeriodSectionSubjectsRequest {
    pub source_period_id: Uuid,
    pub target_period_id: Uuid,
    pub section_ids: Option<Vec<Uuid>>,
    #[serde(default = "default_true")]
    pub include_teachers: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, ToSchema)]
pub struct CopyPeriodSectionSubjectsResponse {
    pub copied_count: usize,
    pub skipped_count: usize,
    pub items: Vec<SectionSubjectDto>,
}

// ── Helpers ─────────────────────────────────────────────────────

fn subject_to_dto(s: orbis_domain::entities::subject::Subject) -> SubjectDto {
    SubjectDto {
        id: s.id,
        org_id: s.org_id,
        unit_id: s.unit_id,
        code: s.code,
        name: s.name,
        name_ar: s.name_ar,
        description: s.description,
        subject_type: s.subject_type,
        credit_hours: s.credit_units,
        workload_units: s.workload_units,
        theory_hours: s.theory_hours,
        practical_hours: s.practical_hours,
        is_core: s.is_core,
        is_elective: s.is_elective,
        is_lab_required: s.is_lab_required,
        max_students_per_section: s.max_students_per_section,
        color: s.color,
        icon: s.icon,
        sort_order: s.sort_order,
        default_scheme_id: s.default_scheme_id,
        is_active: s.is_active,
        created_at: s.created_at,
        updated_at: s.updated_at,
    }
}

fn section_to_dto(c: orbis_domain::entities::section::Section) -> SectionDto {
    SectionDto {
        id: c.id,
        org_id: c.org_id,
        unit_id: c.org_unit_id,
        period_id: None,
        section_type: c.section_type.clone(),
        code: c.code.clone(),
        name: c.name,
        name_ar: c.name_ar,
        level: c.level,
        division: c.track.clone(),
        track: c.track,
        homeroom_teacher_id: None,
        capacity: c.capacity,
        current_students: None,
        room_id: None,
        color: c.color,
        assessment_scheme_id: c.assessment_scheme_id,
        is_active: c.is_active,
        created_at: c.created_at,
        updated_at: c.updated_at,
    }
}

fn section_subject_to_dto(
    cs: orbis_domain::entities::section_subject::SectionSubject,
) -> SectionSubjectDto {
    SectionSubjectDto {
        id: cs.id,
        org_id: cs.org_id,
        section_id: cs.section_id,
        subject_id: cs.subject_id,
        period_id: cs.period_id,
        instructor_id: cs.instructor_id,
        assistant_instructor_id: cs.assistant_instructor_id,
        substitute_instructor_id: cs.substitute_instructor_id,
        scheme_id: cs.scheme_id,
        weekly_hours: cs.weekly_hours,
        theory_hours: cs.theory_hours,
        practical_hours: cs.practical_hours,
        assessment_config: cs.assessment_config,
        grade_groups: cs.grade_groups,
        capacity: cs.capacity,
        status: cs.status,
        is_active: cs.is_active,
        created_at: cs.created_at,
        updated_at: cs.updated_at,
    }
}

// ── Handlers ────────────────────────────────────────────────────

#[utoipa::path(post, path = "/api/v1/subjects", request_body = CreateSubjectRequest,
    responses((status = 201, body = SubjectDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn create_subject(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateSubjectRequest>,
) -> Result<Json<ApiResponse<SubjectDto>>, ApiError> {
    let s = state
        .academic_service
        .create_subject(
            &ctx,
            ctx.tenant_id,
            CreateSubjectInput {
                unit_id: p.unit_id,
                code: p.code,
                name: p.name,
                name_ar: p.name_ar,
                description: p.description,
                subject_type: p.subject_type,
                credit_hours: p.credit_hours,
                workload_units: p.workload_units,
                theory_hours: p.theory_hours,
                practical_hours: p.practical_hours,
                is_core: p.is_core,
                is_elective: p.is_elective,
                is_lab_required: p.is_lab_required,
                max_students_per_section: p.max_students_per_section,
                color: p.color,
                icon: p.icon,
                sort_order: p.sort_order,
                default_scheme_id: p.default_scheme_id,
            },
        )
        .await?;
    Ok(ApiResponse::ok(subject_to_dto(s)))
}

#[utoipa::path(put, path = "/api/v1/subjects/{id}",
    params(("id" = Uuid, Path, description = "Subject ID")),
    request_body = UpdateSubjectRequest,
    responses((status = 200, body = SubjectDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn update_subject(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateSubjectRequest>,
) -> Result<Json<ApiResponse<SubjectDto>>, ApiError> {
    let s = state
        .academic_service
        .update_subject(
            &ctx,
            id,
            UpdateSubjectInput {
                unit_id: p.unit_id,
                code: p.code,
                name: p.name,
                name_ar: p.name_ar,
                description: p.description,
                subject_type: p.subject_type,
                credit_hours: p.credit_hours,
                workload_units: p.workload_units,
                theory_hours: p.theory_hours,
                practical_hours: p.practical_hours,
                is_core: p.is_core,
                is_elective: p.is_elective,
                is_lab_required: p.is_lab_required,
                max_students_per_section: p.max_students_per_section,
                color: p.color,
                icon: p.icon,
                sort_order: p.sort_order,
                default_scheme_id: p.default_scheme_id,
                is_active: p.is_active,
            },
        )
        .await?;
    Ok(ApiResponse::ok(subject_to_dto(s)))
}

#[utoipa::path(get, path = "/api/v1/subjects",
    responses((status = 200, body = Vec<SubjectDto>)),
    security(("bearer" = [])), tag = "Academic")]
async fn list_subjects(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<SubjectDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::SubjectRead)
        .await?;
    let subjects = state
        .academic_service
        .list_all_subjects(ctx.tenant_id)
        .await?;
    let dtos = subjects.into_iter().map(subject_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/subjects/{id}",
    params(("id" = Uuid, Path, description = "Subject ID")),
    responses((status = 200, body = SubjectDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn get_subject(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<SubjectDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::SubjectRead)
        .await?;
    let s = state
        .academic_service
        .get_subject(id)
        .await?
        .filter(|subject| subject.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found(format!("Subject {} not found", id)))?;
    Ok(ApiResponse::ok(subject_to_dto(s)))
}

#[utoipa::path(post, path = "/api/v1/sections", request_body = CreateSectionRequest,
    responses((status = 201, body = SectionDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn create_section(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateSectionRequest>,
) -> Result<Json<ApiResponse<SectionDto>>, ApiError> {
    let c = state
        .academic_service
        .create_section(
            &ctx,
            ctx.tenant_id,
            CreateSectionInput {
                unit_id: p.unit_id,
                section_type: p.section_type,
                code: p.code,
                name: p.name,
                name_ar: p.name_ar,
                level: p.level,
                track: p.track,
                capacity: p.capacity,
                color: p.color,
                assessment_scheme_id: p.assessment_scheme_id,
            },
        )
        .await?;
    Ok(ApiResponse::ok(section_to_dto(c)))
}

#[utoipa::path(put, path = "/api/v1/sections/{id}",
    params(("id" = Uuid, Path, description = "Section ID")),
    request_body = UpdateSectionRequest,
    responses((status = 200, body = SectionDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn update_section(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateSectionRequest>,
) -> Result<Json<ApiResponse<SectionDto>>, ApiError> {
    let c = state
        .academic_service
        .update_section(
            &ctx,
            id,
            UpdateSectionInput {
                unit_id: p.unit_id,
                section_type: p.section_type,
                code: p.code,
                name: p.name,
                name_ar: p.name_ar,
                level: p.level,
                track: p.track,
                capacity: p.capacity,
                color: p.color,
                assessment_scheme_id: p.assessment_scheme_id,
                is_active: p.is_active,
            },
        )
        .await?;
    Ok(ApiResponse::ok(section_to_dto(c)))
}

#[utoipa::path(get, path = "/api/v1/sections",
    responses((status = 200, body = Vec<SectionDto>)),
    security(("bearer" = [])), tag = "Academic")]
async fn list_sections(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<SectionDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::SectionRead)
        .await?;
    let (classes, summary) = tokio::try_join!(
        state
            .academic_service
            .list_sections(ctx.tenant_id, SectionFilter::default()),
        state
            .academic_service
            .get_sections_summary(ctx.tenant_id, None),
    )?;
    let counts: std::collections::HashMap<Uuid, i32> = summary
        .items
        .into_iter()
        .map(|item| (item.section.id, item.active_students as i32))
        .collect();
    let dtos = classes
        .items
        .into_iter()
        .map(|section| {
            let mut dto = section_to_dto(section);
            dto.period_id = summary.period_id;
            dto.current_students = Some(counts.get(&dto.id).copied().unwrap_or(0));
            dto
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/sections/summary",
    params(SectionsSummaryQuery),
    responses((status = 200, body = SectionsSummaryDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn get_sections_summary(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<SectionsSummaryQuery>,
) -> Result<Json<ApiResponse<SectionsSummaryDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::SectionRead)
        .await?;
    let summary = state
        .academic_service
        .get_sections_summary(ctx.tenant_id, q.period_id)
        .await?;
    let total_sections = summary.items.len() as i64;
    let total_enrolled_students = summary.total_enrolled_students as i64;
    let average_section_size = if total_sections > 0 {
        (total_enrolled_students as f64 / total_sections as f64).round() as i64
    } else {
        0
    };
    let items = summary
        .items
        .into_iter()
        .map(|item| {
            let mut dto = section_to_dto(item.section);
            dto.period_id = summary.period_id;
            dto.current_students = Some(item.active_students as i32);
            SectionSummaryItemDto {
                section: dto,
                active_students: item.active_students as i64,
                subject_count: item.subject_count as i64,
            }
        })
        .collect();
    Ok(ApiResponse::ok(SectionsSummaryDto {
        period_id: summary.period_id,
        total_sections,
        total_enrolled_students,
        average_section_size,
        total_capacity: summary.total_capacity as i64,
        branch_capacity: summary.branch_capacity as i64,
        effective_capacity: summary.effective_capacity as i64,
        occupancy_rate: summary.occupancy_rate,
        total_subjects: summary.total_subjects as i64,
        total_rooms: summary.total_rooms as i64,
        rooms_capacity: summary.rooms_capacity as i64,
        items,
    }))
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct AcademicIntelligenceQuery {
    pub period_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
}

#[derive(Serialize, Deserialize, ToSchema, Default, Clone)]
pub struct GradeDistributionDto {
    pub a_plus: i64,
    pub a: i64,
    pub b_plus: i64,
    pub b: i64,
    pub c_plus: i64,
    pub c: i64,
    pub d_plus: i64,
    pub d: i64,
    pub f: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Default, Clone)]
pub struct GenderDistributionDto {
    pub male: i64,
    pub female: i64,
    pub other: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct AttendanceTrendPointDto {
    pub date: String,
    pub rate: f64,
    pub present: i64,
    pub total: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct AcademicIntelligenceDto {
    pub period_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub passing_threshold: f64,
    pub excellence_threshold: f64,
    pub graded_records_count: i64,
    pub graded_students_count: i64,
    pub average_score: Option<f64>,
    pub pass_rate: Option<f64>,
    pub excellence_rate: Option<f64>,
    pub at_risk_students_count: i64,
    pub grade_distribution: GradeDistributionDto,
    pub gender_distribution: GenderDistributionDto,
    pub attendance_records_count: i64,
    pub attendance_rate: Option<f64>,
    pub attendance_trend: Vec<AttendanceTrendPointDto>,
    pub behavior_records_count: i64,
    pub behavior_positive_count: i64,
    pub behavior_negative_count: i64,
    pub behavior_health_rate: Option<f64>,
    pub behavior_net_points: i64,
}

#[utoipa::path(get, path = "/api/v1/academics/intelligence",
    params(AcademicIntelligenceQuery),
    responses((status = 200, body = AcademicIntelligenceDto)),
    security(("bearer" = [])), tag = "Academic")]
pub async fn get_academic_intelligence(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<AcademicIntelligenceQuery>,
) -> Result<Json<ApiResponse<AcademicIntelligenceDto>>, ApiError> {
    use rust_decimal::prelude::ToPrimitive;
    use sea_orm::{ConnectionTrait, Statement};

    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::SectionRead)
        .await?;

    let settings = state.settings_repo.get_settings(ctx.tenant_id).await.ok();
    let passing_threshold = settings
        .as_ref()
        .and_then(|s| s.academic.passing_threshold_percentage.to_f64())
        .unwrap_or(50.0);
    let excellence_threshold = settings
        .as_ref()
        .and_then(|s| s.academic.honors_threshold_percentage.to_f64())
        .unwrap_or(85.0);

    let backend = state.db.get_database_backend();

    let grade_sql = r#"
        WITH RECURSIVE period_tree AS (
            SELECT id FROM academic_periods
            WHERE org_id = $1 AND id = $2
            UNION ALL
            SELECT ap.id FROM academic_periods ap
            INNER JOIN period_tree pt ON ap.parent_id = pt.id
            WHERE ap.org_id = $1
        ),
        scoped_grades AS (
            SELECT
                g.student_id,
                g.letter_grade,
                CASE
                    WHEN g.max_score IS NOT NULL AND g.max_score > 0
                    THEN (CAST(g.score AS REAL) * 100.0) / CAST(g.max_score AS REAL)
                    ELSE NULL
                END AS pct
            FROM grades g
            LEFT JOIN section_subjects ss ON g.section_subject_id = ss.id
            WHERE g.org_id = $1
              AND ($2 IS NULL OR g.period_id IN (SELECT id FROM period_tree))
              AND ($3 IS NULL OR ss.section_id = $3)
        )
        SELECT
            COUNT(*) AS graded_records_count,
            COUNT(DISTINCT student_id) AS graded_students_count,
            AVG(pct) AS avg_pct,
            COALESCE(SUM(CASE WHEN pct IS NOT NULL AND pct >= $4 THEN 1 ELSE 0 END), 0) AS pass_count,
            COALESCE(SUM(CASE WHEN pct IS NOT NULL AND pct >= $5 THEN 1 ELSE 0 END), 0) AS excellence_count,
            COUNT(DISTINCT CASE WHEN pct IS NOT NULL AND pct < $4 THEN student_id END) AS at_risk_students_count,
            COALESCE(SUM(CASE WHEN UPPER(COALESCE(letter_grade, '')) = 'A+' OR (COALESCE(letter_grade, '') = '' AND pct >= 95) THEN 1 ELSE 0 END), 0) AS a_plus,
            COALESCE(SUM(CASE WHEN UPPER(COALESCE(letter_grade, '')) = 'A' OR (COALESCE(letter_grade, '') = '' AND pct >= 90 AND pct < 95) THEN 1 ELSE 0 END), 0) AS a,
            COALESCE(SUM(CASE WHEN UPPER(COALESCE(letter_grade, '')) = 'B+' OR (COALESCE(letter_grade, '') = '' AND pct >= 85 AND pct < 90) THEN 1 ELSE 0 END), 0) AS b_plus,
            COALESCE(SUM(CASE WHEN UPPER(COALESCE(letter_grade, '')) = 'B' OR (COALESCE(letter_grade, '') = '' AND pct >= 80 AND pct < 85) THEN 1 ELSE 0 END), 0) AS b,
            COALESCE(SUM(CASE WHEN UPPER(COALESCE(letter_grade, '')) = 'C+' OR (COALESCE(letter_grade, '') = '' AND pct >= 75 AND pct < 80) THEN 1 ELSE 0 END), 0) AS c_plus,
            COALESCE(SUM(CASE WHEN UPPER(COALESCE(letter_grade, '')) = 'C' OR (COALESCE(letter_grade, '') = '' AND pct >= 70 AND pct < 75) THEN 1 ELSE 0 END), 0) AS c,
            COALESCE(SUM(CASE WHEN UPPER(COALESCE(letter_grade, '')) = 'D+' OR (COALESCE(letter_grade, '') = '' AND pct >= 60 AND pct < 70) THEN 1 ELSE 0 END), 0) AS d_plus,
            COALESCE(SUM(CASE WHEN UPPER(COALESCE(letter_grade, '')) = 'D' OR (COALESCE(letter_grade, '') = '' AND pct >= $4 AND pct < 60) THEN 1 ELSE 0 END), 0) AS d,
            COALESCE(SUM(CASE WHEN UPPER(COALESCE(letter_grade, '')) = 'F' OR (COALESCE(letter_grade, '') = '' AND pct IS NOT NULL AND pct < $4) THEN 1 ELSE 0 END), 0) AS f
        FROM scoped_grades
    "#;

    let grade_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            grade_sql,
            vec![
                ctx.tenant_id.into(),
                q.period_id.into(),
                q.section_id.into(),
                passing_threshold.into(),
                excellence_threshold.into(),
            ],
        ))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let (
        graded_records_count,
        graded_students_count,
        average_score,
        pass_rate,
        excellence_rate,
        at_risk_students_count,
        grade_distribution,
    ) = if let Some(row) = grade_row {
        let records: i64 = row.try_get("", "graded_records_count").unwrap_or(0);
        let students: i64 = row.try_get("", "graded_students_count").unwrap_or(0);
        let avg_opt: Option<f64> = row.try_get("", "avg_pct").ok().flatten();
        let pass_count: i64 = row.try_get("", "pass_count").unwrap_or(0);
        let excel_count: i64 = row.try_get("", "excellence_count").unwrap_or(0);
        let at_risk: i64 = row.try_get("", "at_risk_students_count").unwrap_or(0);
        let dist = GradeDistributionDto {
            a_plus: row.try_get("", "a_plus").unwrap_or(0),
            a: row.try_get("", "a").unwrap_or(0),
            b_plus: row.try_get("", "b_plus").unwrap_or(0),
            b: row.try_get("", "b").unwrap_or(0),
            c_plus: row.try_get("", "c_plus").unwrap_or(0),
            c: row.try_get("", "c").unwrap_or(0),
            d_plus: row.try_get("", "d_plus").unwrap_or(0),
            d: row.try_get("", "d").unwrap_or(0),
            f: row.try_get("", "f").unwrap_or(0),
        };
        let avg_rounded = avg_opt.map(|v| (v * 10.0).round() / 10.0);
        let pass_pct = if records > 0 {
            Some(((pass_count as f64 / records as f64) * 1000.0).round() / 10.0)
        } else {
            None
        };
        let excel_pct = if records > 0 {
            Some(((excel_count as f64 / records as f64) * 1000.0).round() / 10.0)
        } else {
            None
        };
        (
            records,
            students,
            avg_rounded,
            pass_pct,
            excel_pct,
            at_risk,
            dist,
        )
    } else {
        (0, 0, None, None, None, 0, GradeDistributionDto::default())
    };

    let attendance_sql = r#"
        WITH RECURSIVE period_tree AS (
            SELECT id FROM academic_periods
            WHERE org_id = $1 AND id = $2
            UNION ALL
            SELECT ap.id FROM academic_periods ap
            INNER JOIN period_tree pt ON ap.parent_id = pt.id
            WHERE ap.org_id = $1
        )
        SELECT
            COUNT(*) AS total_count,
            COALESCE(SUM(CASE WHEN LOWER(a.status) IN ('present', 'late') THEN 1 ELSE 0 END), 0) AS present_count
        FROM attendances a
        WHERE a.org_id = $1
          AND ($3 IS NULL OR a.section_id = $3)
          AND (
              $2 IS NULL
              OR a.student_id IN (
                  SELECT e.student_id FROM enrollments e
                  WHERE e.org_id = $1
                    AND e.period_id IN (SELECT id FROM period_tree)
                    AND ($3 IS NULL OR e.section_id = $3)
              )
          )
    "#;

    let att_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            attendance_sql,
            vec![
                ctx.tenant_id.into(),
                q.period_id.into(),
                q.section_id.into(),
            ],
        ))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let (attendance_records_count, attendance_rate) = if let Some(row) = att_row {
        let total: i64 = row.try_get("", "total_count").unwrap_or(0);
        let present: i64 = row.try_get("", "present_count").unwrap_or(0);
        let rate = if total > 0 {
            Some(((present as f64 / total as f64) * 1000.0).round() / 10.0)
        } else {
            None
        };
        (total, rate)
    } else {
        (0, None)
    };

    let behavior_sql = r#"
        WITH RECURSIVE period_tree AS (
            SELECT id FROM academic_periods
            WHERE org_id = $1 AND id = $2
            UNION ALL
            SELECT ap.id FROM academic_periods ap
            INNER JOIN period_tree pt ON ap.parent_id = pt.id
            WHERE ap.org_id = $1
        )
        SELECT
            COUNT(*) AS total_count,
            COALESCE(SUM(CASE WHEN LOWER(b.record_type) IN ('positive', 'merit') THEN 1 ELSE 0 END), 0) AS positive_count,
            COALESCE(SUM(CASE WHEN LOWER(b.record_type) NOT IN ('positive', 'merit') THEN 1 ELSE 0 END), 0) AS negative_count,
            COALESCE(SUM(b.points), 0) AS net_points
        FROM behavior_records b
        WHERE b.org_id = $1
          AND (
              ($2 IS NULL AND $3 IS NULL)
              OR b.student_id IN (
                  SELECT e.student_id FROM enrollments e
                  WHERE e.org_id = $1
                    AND ($2 IS NULL OR e.period_id IN (SELECT id FROM period_tree))
                    AND ($3 IS NULL OR e.section_id = $3)
              )
          )
    "#;

    let beh_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            behavior_sql,
            vec![
                ctx.tenant_id.into(),
                q.period_id.into(),
                q.section_id.into(),
            ],
        ))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let (
        behavior_records_count,
        behavior_positive_count,
        behavior_negative_count,
        behavior_health_rate,
        behavior_net_points,
    ) = if let Some(row) = beh_row {
        let total: i64 = row.try_get("", "total_count").unwrap_or(0);
        let pos: i64 = row.try_get("", "positive_count").unwrap_or(0);
        let neg: i64 = row.try_get("", "negative_count").unwrap_or(0);
        let pts: i64 = row.try_get("", "net_points").unwrap_or(0);
        let health = if total > 0 {
            Some(((pos as f64 / total as f64) * 1000.0).round() / 10.0)
        } else {
            None
        };
        (total, pos, neg, health, pts)
    } else {
        (0, 0, 0, None, 0)
    };

    let gender_sql = r#"
        WITH RECURSIVE period_tree AS (
            SELECT id FROM academic_periods
            WHERE org_id = $1 AND id = $2
            UNION ALL
            SELECT ap.id FROM academic_periods ap
            INNER JOIN period_tree pt ON ap.parent_id = pt.id
            WHERE ap.org_id = $1
        )
        SELECT
            COALESCE(SUM(CASE WHEN LOWER(COALESCE(p.gender, '')) IN ('male', 'm', 'ذكر') THEN 1 ELSE 0 END), 0) AS male_count,
            COALESCE(SUM(CASE WHEN LOWER(COALESCE(p.gender, '')) IN ('female', 'f', 'أنثى', 'انثى') THEN 1 ELSE 0 END), 0) AS female_count,
            COALESCE(SUM(CASE WHEN LOWER(COALESCE(p.gender, '')) NOT IN ('male', 'm', 'ذكر', 'female', 'f', 'أنثى', 'انثى') THEN 1 ELSE 0 END), 0) AS other_count
        FROM students s
        INNER JOIN persons p ON s.person_id = p.id
        WHERE s.org_id = $1
          AND s.is_deleted = FALSE
          AND (
              ($2 IS NULL AND $3 IS NULL)
              OR s.id IN (
                  SELECT e.student_id FROM enrollments e
                  WHERE e.org_id = $1
                    AND ($2 IS NULL OR e.period_id IN (SELECT id FROM period_tree))
                    AND ($3 IS NULL OR e.section_id = $3)
              )
          )
    "#;

    let gender_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            gender_sql,
            vec![
                ctx.tenant_id.into(),
                q.period_id.into(),
                q.section_id.into(),
            ],
        ))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let gender_distribution = if let Some(row) = gender_row {
        GenderDistributionDto {
            male: row.try_get("", "male_count").unwrap_or(0),
            female: row.try_get("", "female_count").unwrap_or(0),
            other: row.try_get("", "other_count").unwrap_or(0),
        }
    } else {
        GenderDistributionDto::default()
    };

    let att_trend_sql = r#"
        WITH RECURSIVE period_tree AS (
            SELECT id FROM academic_periods
            WHERE org_id = $1 AND id = $2
            UNION ALL
            SELECT ap.id FROM academic_periods ap
            INNER JOIN period_tree pt ON ap.parent_id = pt.id
            WHERE ap.org_id = $1
        )
        SELECT
            CAST(a.attendance_date AS TEXT) AS day_date,
            COUNT(*) AS total_count,
            COALESCE(SUM(CASE WHEN LOWER(a.status) IN ('present', 'late') THEN 1 ELSE 0 END), 0) AS present_count
        FROM attendances a
        WHERE a.org_id = $1
          AND ($3 IS NULL OR a.section_id = $3)
          AND (
              $2 IS NULL
              OR a.student_id IN (
                  SELECT e.student_id FROM enrollments e
                  WHERE e.org_id = $1
                    AND e.period_id IN (SELECT id FROM period_tree)
                    AND ($3 IS NULL OR e.section_id = $3)
              )
          )
        GROUP BY a.attendance_date
        ORDER BY a.attendance_date DESC
        LIMIT 14
    "#;

    let att_trend_rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            backend,
            att_trend_sql,
            vec![
                ctx.tenant_id.into(),
                q.period_id.into(),
                q.section_id.into(),
            ],
        ))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let mut attendance_trend: Vec<AttendanceTrendPointDto> = att_trend_rows
        .into_iter()
        .filter_map(|row| {
            let date: String = row.try_get("", "day_date").ok()?;
            let total: i64 = row.try_get("", "total_count").unwrap_or(0);
            let present: i64 = row.try_get("", "present_count").unwrap_or(0);
            let rate = if total > 0 {
                ((present as f64 / total as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            Some(AttendanceTrendPointDto {
                date,
                rate,
                present,
                total,
            })
        })
        .collect();
    attendance_trend.reverse();

    Ok(ApiResponse::ok(AcademicIntelligenceDto {
        period_id: q.period_id,
        section_id: q.section_id,
        passing_threshold,
        excellence_threshold,
        graded_records_count,
        graded_students_count,
        average_score,
        pass_rate,
        excellence_rate,
        at_risk_students_count,
        grade_distribution,
        gender_distribution,
        attendance_records_count,
        attendance_rate,
        attendance_trend,
        behavior_records_count,
        behavior_positive_count,
        behavior_negative_count,
        behavior_health_rate,
        behavior_net_points,
    }))
}

#[utoipa::path(get, path = "/api/v1/sections/{id}",
    params(("id" = Uuid, Path, description = "Section ID")),
    responses((status = 200, body = SectionDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn get_section(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<SectionDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::SectionRead)
        .await?;
    let c = state
        .academic_service
        .get_section(id)
        .await?
        .filter(|section| section.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found(format!("Section {} not found", id)))?;
    Ok(ApiResponse::ok(section_to_dto(c)))
}

#[utoipa::path(delete, path = "/api/v1/sections/{id}",
    params(("id" = Uuid, Path, description = "Section ID")),
    responses((status = 200, body = bool)),
    security(("bearer" = [])), tag = "Academic")]
async fn delete_section(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state.academic_service.delete_section(&ctx, id).await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(post, path = "/api/v1/sections/{id}/restore",
    params(("id" = Uuid, Path, description = "Section ID")),
    responses((status = 200, body = SectionDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn restore_section(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<SectionDto>>, ApiError> {
    let section = state.academic_service.restore_section(&ctx, id).await?;
    Ok(ApiResponse::ok(section_to_dto(section)))
}

#[utoipa::path(get, path = "/api/v1/sections/trash",
    responses((status = 200, body = Vec<SectionDto>)),
    security(("bearer" = [])), tag = "Academic")]
async fn list_trash_sections(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<SectionDto>>>, ApiError> {
    let sections = state.academic_service.list_deleted_sections(&ctx).await?;
    Ok(ApiResponse::ok(
        sections.into_iter().map(section_to_dto).collect(),
    ))
}

#[utoipa::path(post, path = "/api/v1/section-subjects", request_body = AssignSectionSubjectRequest,
    responses((status = 201, body = SectionSubjectDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn assign_section_subject(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<AssignSectionSubjectRequest>,
) -> Result<Json<ApiResponse<SectionSubjectDto>>, ApiError> {
    let cs = state
        .academic_service
        .assign_section_subject(
            &ctx,
            AssignSectionSubjectInput {
                section_id: p.section_id,
                subject_id: p.subject_id,
                period_id: p.period_id,
                instructor_id: p.instructor_id,
                assistant_instructor_id: p.assistant_instructor_id,
                substitute_instructor_id: p.substitute_instructor_id,
                scheme_id: p.scheme_id,
                weekly_hours: p.weekly_hours,
                theory_hours: p.theory_hours,
                practical_hours: p.practical_hours,
                assessment_config: p.assessment_config,
                grade_groups: p.grade_groups,
                capacity: p.capacity,
                status: p.status,
            },
        )
        .await?;
    Ok(ApiResponse::ok(section_subject_to_dto(cs)))
}

#[utoipa::path(get, path = "/api/v1/section-subjects/{id}",
    params(("id" = Uuid, Path, description = "SectionSubject ID")),
    responses((status = 200, body = SectionSubjectDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn get_section_subject(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<SectionSubjectDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::SectionRead)
        .await?;
    let cs = state
        .academic_service
        .get_section_subject(id)
        .await?
        .filter(|section_subject| section_subject.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found(format!("SectionSubject {} not found", id)))?;
    Ok(ApiResponse::ok(section_subject_to_dto(cs)))
}

#[utoipa::path(put, path = "/api/v1/section-subjects/{id}",
    params(("id" = Uuid, Path, description = "SectionSubject ID")),
    request_body = UpdateSectionSubjectRequest,
    responses((status = 200, body = SectionSubjectDto)),
    security(("bearer" = [])), tag = "Academic")]
async fn update_section_subject(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateSectionSubjectRequest>,
) -> Result<Json<ApiResponse<SectionSubjectDto>>, ApiError> {
    let cs = state
        .academic_service
        .update_section_subject(
            &ctx,
            id,
            UpdateSectionSubjectInput {
                instructor_id: p.instructor_id,
                assistant_instructor_id: p.assistant_instructor_id,
                substitute_instructor_id: p.substitute_instructor_id,
                scheme_id: p.scheme_id,
                weekly_hours: p.weekly_hours,
                theory_hours: p.theory_hours,
                practical_hours: p.practical_hours,
                assessment_config: p.assessment_config,
                grade_groups: p.grade_groups,
                capacity: p.capacity,
                status: p.status,
                is_active: p.is_active,
            },
        )
        .await?;
    Ok(ApiResponse::ok(section_subject_to_dto(cs)))
}

#[utoipa::path(get, path = "/api/v1/section-subjects",
    params(("section_id" = Option<Uuid>, Query, description = "Section ID"), ("period_id" = Option<Uuid>, Query, description = "Period ID")),
    responses((status = 200, body = Vec<SectionSubjectDto>)),
    security(("bearer" = [])), tag = "Academic")]
async fn list_section_subjects(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Query(params): axum::extract::Query<SectionSubjectQuery>,
) -> Result<Json<ApiResponse<Vec<SectionSubjectDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::SectionRead)
        .await?;
    let filter = SectionSubjectFilter {
        section_id: params.section_id,
        period_id: params.period_id,
        ..Default::default()
    };
    let mut items = state
        .academic_service
        .list_all_section_subjects(ctx.tenant_id, filter)
        .await?;

    // Non-admin teachers should only receive section subjects they are assigned to teach
    let is_section_manager = state
        .permission_checker
        .check(
            &ctx,
            orbis_domain::iam::permission::Permission::SectionWrite,
        )
        .await
        .is_ok();
    if !is_section_manager {
        if let orbis_domain::iam::actor::Actor::User(actor_id) = ctx.actor {
            if let Ok(Some(employee)) = state
                .employee_repo
                .find_by_user_id(ctx.tenant_id, actor_id)
                .await
            {
                let emp_id = employee.id;
                let teaches_in_section = items.iter().any(|cs| {
                    cs.instructor_id == Some(emp_id)
                        || cs.assistant_instructor_id == Some(emp_id)
                        || cs.substitute_instructor_id == Some(emp_id)
                });
                if teaches_in_section {
                    items.retain(|cs| {
                        cs.instructor_id == Some(emp_id)
                            || cs.assistant_instructor_id == Some(emp_id)
                            || cs.substitute_instructor_id == Some(emp_id)
                    });
                }
            }
        }
    }

    let dtos = items.into_iter().map(section_subject_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(delete, path = "/api/v1/section-subjects/{id}",
    params(("id" = Uuid, Path, description = "SectionSubject ID")),
    responses((status = 200, body = bool)),
    security(("bearer" = [])), tag = "Academic")]
async fn delete_section_subject(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .academic_service
        .delete_section_subject(&ctx, id)
        .await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(post, path = "/api/v1/section-subjects/batch-update",
    request_body = BatchUpdateSectionSubjectsRequest,
    responses((status = 200, body = Vec<SectionSubjectDto>)),
    security(("bearer" = [])), tag = "Academic")]
async fn batch_update_section_subjects(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<BatchUpdateSectionSubjectsRequest>,
) -> Result<Json<ApiResponse<Vec<SectionSubjectDto>>>, ApiError> {
    let items = state
        .academic_service
        .batch_update_section_subjects(
            &ctx,
            BatchUpdateSectionSubjectsInput {
                ids: p.ids,
                instructor_id: p.instructor_id,
                assistant_instructor_id: p.assistant_instructor_id,
                substitute_instructor_id: p.substitute_instructor_id,
                scheme_id: p.scheme_id,
                weekly_hours: p.weekly_hours,
                status: p.status,
                is_active: p.is_active,
            },
        )
        .await?;
    let dtos = items.into_iter().map(section_subject_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(post, path = "/api/v1/section-subjects/copy-period",
    request_body = CopyPeriodSectionSubjectsRequest,
    responses((status = 200, body = CopyPeriodSectionSubjectsResponse)),
    security(("bearer" = [])), tag = "Academic")]
async fn copy_period_section_subjects(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CopyPeriodSectionSubjectsRequest>,
) -> Result<Json<ApiResponse<CopyPeriodSectionSubjectsResponse>>, ApiError> {
    let result = state
        .academic_service
        .copy_period_section_subjects(
            &ctx,
            CopyPeriodSectionSubjectsInput {
                source_period_id: p.source_period_id,
                target_period_id: p.target_period_id,
                section_ids: p.section_ids,
                include_teachers: p.include_teachers,
            },
        )
        .await?;
    Ok(ApiResponse::ok(CopyPeriodSectionSubjectsResponse {
        copied_count: result.copied_count,
        skipped_count: result.skipped_count,
        items: result
            .items
            .into_iter()
            .map(section_subject_to_dto)
            .collect(),
    }))
}

#[derive(Deserialize)]
pub struct SectionSubjectQuery {
    pub section_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
}

// ── Router ──────────────────────────────────────────────────────

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/subjects", post(create_subject).get(list_subjects))
        .route("/api/v1/subjects/:id", get(get_subject).put(update_subject))
        .route("/api/v1/sections", post(create_section).get(list_sections))
        .route("/api/v1/sections/summary", get(get_sections_summary))
        .route(
            "/api/v1/academics/intelligence",
            get(get_academic_intelligence),
        )
        .route("/api/v1/sections/trash", get(list_trash_sections))
        .route(
            "/api/v1/sections/:id",
            get(get_section).put(update_section).delete(delete_section),
        )
        .route("/api/v1/sections/:id/restore", post(restore_section))
        .route(
            "/api/v1/section-subjects",
            post(assign_section_subject).get(list_section_subjects),
        )
        .route(
            "/api/v1/section-subjects/batch-update",
            post(batch_update_section_subjects),
        )
        .route(
            "/api/v1/section-subjects/copy-period",
            post(copy_period_section_subjects),
        )
        .route(
            "/api/v1/section-subjects/:id",
            get(get_section_subject)
                .put(update_section_subject)
                .delete(delete_section_subject),
        )
}
