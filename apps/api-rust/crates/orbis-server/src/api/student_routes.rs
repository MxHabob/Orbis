//! Student routes — Registrations, Enrollments, Study Mode changes, Status updates, Guardians, Bulk registration.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get, patch, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_app::ports::gateways::{NotificationPort, NotificationRequest};
use orbis_app::services::notification_service::CreateNotificationInput;
use orbis_domain::entities::audit::AuditEvent;
use orbis_domain::entities::enrollment::{Enrollment, EnrollmentStatus, StudyMode};
use orbis_domain::entities::settings::{
    StudentSortCriterion, StudentSortDirection, StudentSortField,
};
use orbis_domain::entities::student::{AcademicStanding, StudentDetail, StudentStatus};
use orbis_domain::errors::DomainError;
use orbis_domain::queries::filters::{
    EnrollmentFilter, PaginatedList, PaginationParams, StudentFilter,
};

async fn record_audit_event(
    state: &AppState,
    ctx: &AuthContext,
    entity_type: &str,
    entity_id: Uuid,
    org_unit_id: Option<Uuid>,
    action: &str,
    details: serde_json::Value,
) -> Result<(), ApiError> {
    let actor_id = ctx.user_id();
    let event = AuditEvent {
        id: Uuid::new_v4(),
        org_id: ctx.tenant_id,
        actor_id,
        actor_type: if actor_id.is_some() { "user" } else { "system" }.into(),
        action: action.to_string(),
        entity_type: entity_type.to_string(),
        entity_id,
        org_unit_id,
        request_id: None,
        source: "api".into(),
        changes: None,
        metadata: Some(details),
        created_at: Utc::now(),
    };
    state
        .audit_event_repo
        .save(&event)
        .await
        .map_err(|error| ApiError::internal(format!("Failed to record audit event: {error}")))
}

#[derive(ToSchema)]
pub struct StudentPageResponse {
    pub data: StudentPage,
    pub request_id: Option<String>,
}

#[derive(ToSchema)]
pub struct StudentPage {
    pub items: Vec<StudentDto>,
    pub total_count: u64,
    pub page: u64,
    pub page_size: u64,
    pub total_pages: u64,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct StudentDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub person_id: Uuid,
    pub user_id: Option<Uuid>,
    pub student_number: String,
    pub national_id: Option<String>,
    pub passport_number: Option<String>,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub last_name: String,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub name_ar: Option<String>,
    pub first_name_ar: Option<String>,
    pub middle_name_ar: Option<String>,
    pub last_name_ar: Option<String>,
    pub display_name: Option<String>,
    pub gender: String,
    pub date_of_birth: Option<NaiveDate>,
    pub place_of_birth: Option<String>,
    pub nationality: Option<String>,
    pub blood_type: Option<String>,
    pub medical_notes: Option<String>,
    pub special_needs_notes: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub avatar_url: Option<String>,
    pub status: String,
    pub standing: String,
    pub admitted_at: DateTime<Utc>,
    pub graduated_at: Option<DateTime<Utc>>,
    pub org_unit_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub updated_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing_warning: Option<String>,
}

impl From<StudentDetail> for StudentDto {
    fn from(d: StudentDetail) -> Self {
        let s = d.student;
        let p = d.person;
        let full_name = p.full_name();
        let full_name_ar = p.full_name_ar();
        Self {
            billing_warning: None,
            id: s.id,
            org_id: s.org_id,
            person_id: s.person_id,
            user_id: s.user_id,
            student_number: s.student_number,
            national_id: p.national_id,
            passport_number: p.passport_number,
            first_name: p.first_name,
            middle_name: p.middle_name,
            last_name: p.last_name,
            full_name,
            full_name_ar: full_name_ar.clone(),
            name_ar: full_name_ar,
            first_name_ar: p.first_name_ar,
            middle_name_ar: p.middle_name_ar,
            last_name_ar: p.last_name_ar,
            display_name: p.display_name,
            gender: p.gender.unwrap_or_else(|| "male".into()),
            date_of_birth: p.birth_date,
            place_of_birth: p.place_of_birth,
            nationality: p.nationality,
            blood_type: p.blood_type,
            medical_notes: p.medical_notes,
            special_needs_notes: p.special_needs_notes,
            phone: p.phone,
            email: p.email,
            address: p.address,
            avatar_url: p.avatar_url,
            status: s.status.to_string(),
            standing: s.standing.to_string(),
            admitted_at: s.admitted_at,
            graduated_at: s.graduated_at,
            org_unit_id: s.org_unit_id,
            created_by: s.created_by,
            updated_by: s.updated_by,
            created_at: s.created_at,
            updated_at: s.updated_at,
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct RegisterStudentRequest {
    pub person_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub student_number: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub national_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub passport_number: Option<String>,
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub first_name: String,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub middle_name: Option<String>,
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub last_name: String,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub first_name_ar: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub middle_name_ar: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub last_name_ar: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name_ar: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub display_name: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub gender: Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub birth_date: Option<NaiveDate>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub place_of_birth: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub nationality: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub blood_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub medical_notes: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub special_needs_notes: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub phone: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub email: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub address: Option<String>,
    pub avatar_url: Option<String>,
    pub initial_period_id: Option<Uuid>,
    #[serde(alias = "initial_class_id")]
    pub initial_section_id: Option<Uuid>,
    pub study_mode: Option<String>,
    #[serde(default)]
    pub is_draft: bool,
    pub discount_template_id: Option<Uuid>,
    pub discount_amount: Option<rust_decimal::Decimal>,
    #[serde(default)]
    pub optional_fees: std::collections::BTreeMap<Uuid, rust_decimal::Decimal>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateStudentProfileRequest {
    pub first_name: Option<String>,
    pub middle_name: Option<String>,
    pub last_name: Option<String>,
    pub first_name_ar: Option<String>,
    pub middle_name_ar: Option<String>,
    pub last_name_ar: Option<String>,
    pub display_name: Option<String>,
    pub national_id: Option<String>,
    pub passport_number: Option<String>,
    pub gender: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub place_of_birth: Option<String>,
    pub nationality: Option<String>,
    pub blood_type: Option<String>,
    pub medical_notes: Option<String>,
    pub special_needs_notes: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct EnrollmentDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub section_id: Option<Uuid>,
    pub student_number: String,
    pub study_mode: String,
    pub status: String,
    pub is_attendance_exempt: bool,
    pub is_grade_exempt: bool,
    pub enrollment_date: DateTime<Utc>,
    pub withdrawal_date: Option<DateTime<Utc>>,
    pub withdrawal_reason: Option<String>,
    pub created_by: Option<Uuid>,
    pub updated_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing_warning: Option<String>,
}

impl From<Enrollment> for EnrollmentDto {
    fn from(e: Enrollment) -> Self {
        Self {
            id: e.id,
            billing_warning: e
                .meta
                .get("billing_warning")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            org_id: e.org_id,
            period_id: e.period_id,
            student_id: e.student_id,
            section_id: e.section_id,
            student_number: e.student_number,
            study_mode: e.study_mode.to_string(),
            status: e.status.to_string(),
            is_attendance_exempt: e.is_attendance_exempt,
            is_grade_exempt: e.is_grade_exempt,
            enrollment_date: e.enrolled_at,
            withdrawal_date: e.withdrawn_at,
            withdrawal_reason: e.withdrawal_reason,
            created_by: e.created_by,
            updated_by: e.updated_by,
            created_at: e.created_at,
            updated_at: e.updated_at,
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct EnrollStudentRequest {
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub section_id: Option<Uuid>,
    pub student_number: String,
    pub study_mode: Option<String>,
    pub discount_template_id: Option<Uuid>,
    pub discount_amount: Option<rust_decimal::Decimal>,
    #[serde(default)]
    pub optional_fees: std::collections::BTreeMap<Uuid, rust_decimal::Decimal>,
}

#[derive(Deserialize, ToSchema)]
pub struct ChangeStudyModeRequest {
    pub new_mode: String,
    pub reason: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct TransferClassRequest {
    pub target_section_id: Uuid,
    pub reason: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateStudentStatusRequest {
    pub status: String,
    pub reason: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct AssignGuardianRequest {
    pub student_id: Uuid,
    pub guardian_id: Uuid,
    pub relationship: String,
    pub relationship_ar: Option<String>,
    pub is_primary: Option<bool>,
    pub is_emergency_contact: Option<bool>,
    pub is_authorized_pickup: Option<bool>,
    pub is_payer: Option<bool>,
    pub payment_share_percent: Option<f64>,
    pub occupation: Option<String>,
    pub employer: Option<String>,
    pub work_phone: Option<String>,
    pub notes: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct GuardianDto {
    pub id: Uuid,
    pub student_id: Uuid,
    pub guardian_id: Uuid,
    pub relationship: String,
    pub relationship_ar: Option<String>,
    pub is_primary: bool,
    pub is_emergency_contact: bool,
    pub is_authorized_pickup: bool,
    pub is_payer: bool,
    pub payment_share_percent: Option<f64>,
    pub occupation: Option<String>,
    pub employer: Option<String>,
    pub work_phone: Option<String>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct StudentQuery {
    pub period_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub study_mode: Option<orbis_domain::entities::enrollment::StudyMode>,
    pub status: Option<String>,
    pub enrollment_status: Option<String>,
    pub standing: Option<String>,
    pub search: Option<String>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct EnrollmentQuery {
    pub period_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct GuardianQuery {
    pub student_id: Uuid,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DuplicateCheckRequest {
    pub national_id: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub full_name: Option<String>,
    pub first_name: Option<String>,
    pub middle_name: Option<String>,
    pub last_name: Option<String>,
    pub first_name_ar: Option<String>,
    pub middle_name_ar: Option<String>,
    pub last_name_ar: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub exclude_student_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DuplicateMatchDto {
    pub field: String,
    pub value: String,
    pub matched_person_id: Uuid,
    pub matched_person_name: String,
    pub student_id: Option<Uuid>,
    pub student_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DuplicateCheckResponse {
    pub has_duplicate: bool,
    pub matches: Vec<DuplicateMatchDto>,
}

#[derive(Deserialize, ToSchema)]
pub struct BulkRegisterStudentItem {
    pub row_index: usize,
    pub registration: RegisterStudentRequest,
    pub guardian_name: Option<String>,
    pub guardian_phone: Option<String>,
    pub guardian_relationship: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct BulkRegisterStudentsRequest {
    pub items: Vec<BulkRegisterStudentItem>,
    pub atomic: Option<bool>,
    pub dry_run: Option<bool>,
}

#[derive(Serialize, ToSchema)]
pub struct BulkRegisterItemResultDto {
    pub row_index: usize,
    pub success: bool,
    pub student_id: Option<Uuid>,
    pub student_number: Option<String>,
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing_warning: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct BulkRegisterStudentsResponse {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub is_atomic: bool,
    pub is_dry_run: bool,
    pub items: Vec<BulkRegisterItemResultDto>,
    pub override_targets: Vec<PeriodOverrideTargetDto>,
}

#[derive(Serialize, ToSchema)]
pub struct PeriodOverrideTargetDto {
    pub override_type: &'static str,
    pub entity_type: &'static str,
    pub entity_id: Uuid,
    pub period_id: Uuid,
}

#[derive(Deserialize, ToSchema)]
pub struct BulkTransferClassItem {
    pub enrollment_id: Uuid,
    pub target_section_id: Uuid,
    pub reason: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct BulkTransferClassesRequest {
    pub items: Vec<BulkTransferClassItem>,
    pub atomic: Option<bool>,
}

#[derive(Serialize, ToSchema)]
pub struct BulkTransferClassItemResult {
    pub enrollment_id: Uuid,
    pub success: bool,
    pub error: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct BulkTransferClassesResponse {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub items: Vec<BulkTransferClassItemResult>,
}

// ── Helpers ──────────────────────────────────────────────────────

fn parse_study_mode(mode_str: Option<&str>) -> StudyMode {
    let normalized = mode_str
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    match normalized.as_deref() {
        Some("homeschooled" | "homeschool" | "منازل" | "تعليم منزلي") => {
            StudyMode::Homeschooled
        }
        Some("auditor" | "مستمع") => StudyMode::Auditor,
        Some("visiting" | "زائر") => StudyMode::Visiting,
        Some("distance_learning" | "distance" | "عن بعد" | "تعليم عن بعد") => {
            StudyMode::DistanceLearning
        }
        Some("part_time" | "parttime" | "جزئي" | "جزءي" | "دوام جزئي") => {
            StudyMode::PartTime
        }
        Some("exchange" | "تبادل") => StudyMode::Exchange,
        Some("special_needs" | "احتياجات خاصة" | "ذوي الاحتياجات الخاصة") => {
            StudyMode::SpecialNeeds
        }
        _ => StudyMode::Regular,
    }
}

fn try_parse_study_mode(mode: &str) -> Option<StudyMode> {
    match mode {
        "regular" => Some(StudyMode::Regular),
        "homeschooled" | "homeschool" => Some(StudyMode::Homeschooled),
        "auditor" => Some(StudyMode::Auditor),
        "visiting" => Some(StudyMode::Visiting),
        "distance_learning" => Some(StudyMode::DistanceLearning),
        "part_time" => Some(StudyMode::PartTime),
        "exchange" => Some(StudyMode::Exchange),
        "special_needs" => Some(StudyMode::SpecialNeeds),
        _ => None,
    }
}

// ── Handlers ────────────────────────────────────────────────────

#[utoipa::path(post, path = "/api/v1/students", request_body = RegisterStudentRequest,
    responses((status = 201, body = StudentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn register_student(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<RegisterStudentRequest>,
) -> Result<Json<ApiResponse<StudentDto>>, ApiError> {
    let student_num = p.student_number.and_then(|sn| {
        let trimmed = sn.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    });

    let birth_date = p.birth_date.or(p.date_of_birth);
    let first_name_ar = p.first_name_ar.or(p.name_ar);
    let study_mode = p.study_mode.as_deref().map(|s| parse_study_mode(Some(s)));

    let input = orbis_app::services::RegisterStudentInput {
        person_id: p.person_id,
        user_id: p.user_id,
        student_number: student_num,
        first_name: p.first_name,
        middle_name: p.middle_name,
        last_name: p.last_name,
        first_name_ar,
        middle_name_ar: p.middle_name_ar,
        last_name_ar: p.last_name_ar,
        display_name: p.display_name,
        national_id: p.national_id,
        passport_number: p.passport_number,
        gender: p.gender,
        birth_date,
        place_of_birth: p.place_of_birth,
        nationality: p.nationality,
        blood_type: p.blood_type,
        medical_notes: p.medical_notes,
        special_needs_notes: p.special_needs_notes,
        phone: p.phone,
        email: p.email,
        address: p.address,
        avatar_url: p.avatar_url,
        initial_period_id: p.initial_period_id,
        initial_section_id: p.initial_section_id,
        study_mode,
        is_draft: p.is_draft,
        discount_template_id: p.discount_template_id,
        discount_amount: p.discount_amount,
        optional_fees: p.optional_fees,
    };

    let result = state
        .student_service
        .register_student(&ctx, ctx.tenant_id, input)
        .await?;
    record_audit_event(
        &state,
        &ctx,
        "student",
        result.student.student.id,
        result.student.student.org_unit_id,
        "student.created",
        serde_json::json!({}),
    )
    .await?;
    let mut student = StudentDto::from(result.student);
    student.billing_warning = result.billing_warning;
    Ok(ApiResponse::ok(student))
}

#[utoipa::path(get, path = "/api/v1/students",
    params(StudentQuery),
    responses((status = 200, body = StudentPageResponse)),
    security(("bearer" = [])), tag = "Student")]
pub async fn list_students(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<StudentQuery>,
) -> Result<Json<ApiResponse<PaginatedList<StudentDto>>>, ApiError> {
    let domain_filter = student_list_filter(&state, &ctx.0, q).await?;
    let paginated = state
        .student_service
        .list_students(ctx.tenant_id, domain_filter)
        .await?;
    let dtos: Vec<StudentDto> = paginated.items.into_iter().map(Into::into).collect();
    let response = PaginatedList::new(
        dtos,
        paginated.total_count,
        paginated.page,
        paginated.page_size,
    );
    Ok(ApiResponse::ok(response))
}

pub(super) async fn student_list_filter(
    state: &AppState,
    ctx: &orbis_app::context::RequestContext,
    q: StudentQuery,
) -> Result<StudentFilter, ApiError> {
    let has_sort_override = q.sort_by.is_some() || q.sort_dir.is_some();
    let requested_sort_field = q.sort_by.as_deref().and_then(StudentSortField::from_key);
    let requested_sort_direction = q
        .sort_dir
        .as_deref()
        .and_then(StudentSortDirection::from_key);
    let default_sort = if requested_sort_field.is_none() || requested_sort_direction.is_none() {
        Some(
            state
                .settings_repo
                .get_settings(ctx.tenant_id)
                .await?
                .student_sort,
        )
    } else {
        None
    };
    let default_sort = default_sort.unwrap_or_default();
    let sort_criteria = if has_sort_override {
        vec![StudentSortCriterion {
            field: requested_sort_field.unwrap_or(default_sort.field),
            direction: requested_sort_direction.unwrap_or(default_sort.direction),
        }]
    } else {
        default_sort.criteria()
    };
    let primary_sort = sort_criteria[0];

    Ok(StudentFilter {
        period_id: q.period_id,
        study_mode: q.study_mode,
        section_id: q.section_id,
        status: q.status.as_deref().and_then(|s| match s {
            "active" => Some(StudentStatus::Active),
            "inactive" => Some(StudentStatus::Inactive),
            "on_leave" => Some(StudentStatus::OnLeave),
            "suspended" => Some(StudentStatus::Suspended),
            "withdrawn" => Some(StudentStatus::Withdrawn),
            "transferred_out" => Some(StudentStatus::TransferredOut),
            "graduated" => Some(StudentStatus::Graduated),
            "expelled" => Some(StudentStatus::Expelled),
            _ => None,
        }),
        enrollment_status: q.enrollment_status.as_deref().and_then(|s| match s {
            "active" => Some(EnrollmentStatus::Active),
            "pending_approval" => Some(EnrollmentStatus::PendingApproval),
            "on_hold" => Some(EnrollmentStatus::OnHold),
            "withdrawn" => Some(EnrollmentStatus::Withdrawn),
            "transferred" => Some(EnrollmentStatus::Transferred),
            "completed" => Some(EnrollmentStatus::Completed),
            "failed" => Some(EnrollmentStatus::Failed),
            "graduated" => Some(EnrollmentStatus::Graduated),
            "suspended" => Some(EnrollmentStatus::Suspended),
            _ => None,
        }),
        standing: q.standing.as_deref().and_then(|s| match s {
            "good_standing" => Some(AcademicStanding::GoodStanding),
            "honor_list" => Some(AcademicStanding::HonorList),
            "warning_1" => Some(AcademicStanding::AcademicWarning1),
            "warning_2" => Some(AcademicStanding::AcademicWarning2),
            "warning_3" => Some(AcademicStanding::AcademicWarning3),
            "probation" => Some(AcademicStanding::Probation),
            "dismissed" => Some(AcademicStanding::Dismissed),
            _ => None,
        }),
        search: q.search.filter(|s| !s.trim().is_empty()),
        pagination: Some(PaginationParams {
            page: q.page,
            page_size: q.page_size,
            sort_by: Some(primary_sort.field.key().to_string()),
            sort_dir: Some(primary_sort.direction.key().to_string()),
        }),
        sort_criteria: Some(sort_criteria),
    })
}

#[utoipa::path(get, path = "/api/v1/students/me",
    responses((status = 200, body = StudentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn get_my_student(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<StudentDto>>, ApiError> {
    let user_id = ctx
        .user_id()
        .ok_or_else(|| ApiError::unauthorized("No user identity in token"))?;
    let student = state
        .student_service
        .student_repo
        .find_by_user_id(ctx.tenant_id, user_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Student profile not found"))?;
    let detail = state
        .student_service
        .student_repo
        .find_detail_by_id(student.id)
        .await?
        .ok_or_else(|| ApiError::not_found("Student profile not found"))?;

    Ok(ApiResponse::ok(detail.into()))
}

#[utoipa::path(get, path = "/api/v1/students/{id}",
    params(("id" = Uuid, Path, description = "Student ID")),
    responses((status = 200, body = StudentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn get_student(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<StudentDto>>, ApiError> {
    let detail = state
        .student_service
        .get_student_detail(&ctx, id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Student {} not found", id)))?;
    Ok(ApiResponse::ok(detail.into()))
}

#[utoipa::path(patch, path = "/api/v1/students/{id}/status", request_body = UpdateStudentStatusRequest,
    params(("id" = Uuid, Path, description = "Student ID")),
    responses((status = 200, body = StudentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn update_student_status(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateStudentStatusRequest>,
) -> Result<Json<ApiResponse<StudentDto>>, ApiError> {
    let new_status = match p.status.as_str() {
        "active" => StudentStatus::Active,
        "inactive" => StudentStatus::Inactive,
        "on_leave" => StudentStatus::OnLeave,
        "suspended" => StudentStatus::Suspended,
        "withdrawn" => StudentStatus::Withdrawn,
        "transferred_out" => StudentStatus::TransferredOut,
        "graduated" => StudentStatus::Graduated,
        "expelled" => StudentStatus::Expelled,
        _ => {
            return Err(ApiError::bad_request(format!(
                "Unsupported student status: {}",
                p.status
            )));
        }
    };

    let reason = p.reason;
    let student = state
        .student_service
        .update_student_status(&ctx, id, new_status, reason)
        .await?;
    let person = state
        .person_repo
        .find_by_id(student.person_id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Person {} not found", student.person_id)))?;
    let detail = StudentDetail { student, person };
    Ok(ApiResponse::ok(detail.into()))
}

#[utoipa::path(patch, path = "/api/v1/students/{id}/profile", request_body = UpdateStudentProfileRequest,
    params(("id" = Uuid, Path, description = "Student ID")),
    responses((status = 200, body = StudentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn update_student_profile(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateStudentProfileRequest>,
) -> Result<Json<ApiResponse<StudentDto>>, ApiError> {
    let input = orbis_app::services::student_service::UpdateStudentProfileInput {
        first_name: p.first_name,
        middle_name: p.middle_name,
        last_name: p.last_name,
        first_name_ar: p.first_name_ar,
        middle_name_ar: p.middle_name_ar,
        last_name_ar: p.last_name_ar,
        display_name: p.display_name,
        national_id: p.national_id,
        passport_number: p.passport_number,
        gender: p.gender,
        birth_date: p.birth_date,
        place_of_birth: p.place_of_birth,
        nationality: p.nationality,
        blood_type: p.blood_type,
        medical_notes: p.medical_notes,
        special_needs_notes: p.special_needs_notes,
        phone: p.phone,
        email: p.email,
        address: p.address,
        avatar_url: p.avatar_url,
    };

    let detail = state
        .student_service
        .update_student_profile(&ctx, id, input)
        .await?;
    Ok(ApiResponse::ok(detail.into()))
}

#[utoipa::path(delete, path = "/api/v1/students/{id}",
    params(("id" = Uuid, Path, description = "Student ID")),
    responses((status = 200, body = bool)),
    security(("bearer" = [])), tag = "Student")]
pub async fn delete_student(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state.student_service.soft_delete_student(&ctx, id).await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(post, path = "/api/v1/students/{id}/restore",
    params(("id" = Uuid, Path, description = "Student ID")),
    responses((status = 200, body = StudentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn restore_student(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<StudentDto>>, ApiError> {
    let student = state.student_service.restore_student(&ctx, id).await?;
    let person = state
        .person_repo
        .find_by_id(student.person_id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Person {} not found", student.person_id)))?;
    let detail = StudentDetail { student, person };
    Ok(ApiResponse::ok(detail.into()))
}

#[utoipa::path(get, path = "/api/v1/students/trash",
    responses((status = 200, body = Vec<StudentDto>)),
    security(("bearer" = [])), tag = "Student")]
pub async fn list_trash_students(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<StudentDto>>>, ApiError> {
    let students = state.student_service.list_deleted_students(&ctx).await?;
    Ok(ApiResponse::ok(
        students.into_iter().map(Into::into).collect(),
    ))
}

fn map_bulk_register_student_items(
    items: Vec<BulkRegisterStudentItem>,
) -> Vec<orbis_app::services::student_service::BulkRegisterItemInput> {
    let mut domain_items = Vec::with_capacity(items.len());
    for item in items {
        let student_num = item.registration.student_number.and_then(|sn| {
            let trimmed = sn.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        });

        let birth_date = item
            .registration
            .birth_date
            .or(item.registration.date_of_birth);
        let first_name_ar = item
            .registration
            .first_name_ar
            .or(item.registration.name_ar);
        let study_mode = item
            .registration
            .study_mode
            .as_deref()
            .map(|s| parse_study_mode(Some(s)));

        let input = orbis_app::services::student_service::RegisterStudentInput {
            person_id: item.registration.person_id,
            user_id: item.registration.user_id,
            student_number: student_num,
            first_name: item.registration.first_name,
            middle_name: item.registration.middle_name,
            last_name: item.registration.last_name,
            first_name_ar,
            middle_name_ar: item.registration.middle_name_ar,
            last_name_ar: item.registration.last_name_ar,
            display_name: item.registration.display_name,
            national_id: item.registration.national_id,
            passport_number: item.registration.passport_number,
            gender: item.registration.gender,
            birth_date,
            place_of_birth: item.registration.place_of_birth,
            nationality: item.registration.nationality,
            blood_type: item.registration.blood_type,
            medical_notes: item.registration.medical_notes,
            special_needs_notes: item.registration.special_needs_notes,
            phone: item.registration.phone,
            email: item.registration.email,
            address: item.registration.address,
            avatar_url: item.registration.avatar_url,
            initial_period_id: item.registration.initial_period_id,
            initial_section_id: item.registration.initial_section_id,
            study_mode,
            is_draft: item.registration.is_draft,
            discount_template_id: item.registration.discount_template_id,
            discount_amount: item.registration.discount_amount,
            optional_fees: item.registration.optional_fees,
        };

        domain_items.push(
            orbis_app::services::student_service::BulkRegisterItemInput {
                row_index: item.row_index,
                registration: input,
                guardian_name: item.guardian_name,
                guardian_phone: item.guardian_phone,
                guardian_relationship: item.guardian_relationship,
            },
        );
    }
    domain_items
}

fn to_bulk_register_students_response(
    res: orbis_app::services::student_service::BulkRegisterStudentResult,
) -> BulkRegisterStudentsResponse {
    let items_dto = res
        .items
        .into_iter()
        .map(|it| BulkRegisterItemResultDto {
            row_index: it.row_index,
            success: it.success,
            student_id: it.student_id,
            student_number: it.student_number,
            error: it.error,
            billing_warning: it.billing_warning,
        })
        .collect();

    BulkRegisterStudentsResponse {
        total: res.total,
        succeeded: res.succeeded,
        failed: res.failed,
        is_atomic: res.is_atomic,
        is_dry_run: res.is_dry_run,
        items: items_dto,
        override_targets: res
            .override_targets
            .into_iter()
            .map(|target| PeriodOverrideTargetDto {
                override_type: target.override_type,
                entity_type: target.entity_type,
                entity_id: target.entity_id,
                period_id: target.period_id,
            })
            .collect(),
    }
}

#[utoipa::path(post, path = "/api/v1/students/bulk-register", request_body = BulkRegisterStudentsRequest,
    responses((status = 200, body = BulkRegisterStudentsResponse)),
    security(("bearer" = [])), tag = "Student")]
pub async fn bulk_register_students(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<BulkRegisterStudentsRequest>,
) -> Result<Json<ApiResponse<BulkRegisterStudentsResponse>>, ApiError> {
    let domain_items = map_bulk_register_student_items(p.items);

    let res = state
        .student_service
        .bulk_register_students(
            &ctx,
            ctx.tenant_id,
            orbis_app::services::student_service::BulkRegisterStudentsInput {
                items: domain_items,
                atomic: p.atomic,
                dry_run: p.dry_run,
            },
        )
        .await?;

    Ok(ApiResponse::ok(to_bulk_register_students_response(res)))
}

pub async fn start_bulk_register_students_job(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<BulkRegisterStudentsRequest>,
) -> Result<
    Json<ApiResponse<orbis_infra::repositories::job_persistence::BulkJobStatusRecord>>,
    ApiError,
> {
    let domain_items = map_bulk_register_student_items(p.items);
    let total = domain_items.len();
    let job = orbis_infra::repositories::job_persistence::create_running_job(
        &state.db,
        ctx.tenant_id,
        ctx.user_id(),
        "bulk_register_students",
        total,
    )
    .await
    .map_err(|err| ApiError::internal(format!("Failed to persist bulk job: {err}")))?;

    let job_id = job.id;
    let org_id = ctx.tenant_id;
    state.emit_invalidation(org_id, "jobs", "/api/v1/jobs/active");
    let atomic = p.atomic;
    let dry_run = p.dry_run;

    tokio::spawn(async move {
        let res = state
            .student_service
            .bulk_register_students(
                &ctx,
                org_id,
                orbis_app::services::student_service::BulkRegisterStudentsInput {
                    items: domain_items,
                    atomic,
                    dry_run,
                },
            )
            .await;

        match res {
            Ok(result) => {
                let dto = to_bulk_register_students_response(result);
                let override_targets = serde_json::to_value(&dto.override_targets).ok();
                let total = dto.total;
                let succeeded = dto.succeeded;
                let failed = dto.failed;
                let result_json = serde_json::to_value(&dto).unwrap_or_default();
                orbis_infra::repositories::job_persistence::complete_job(
                    &state.db,
                    job_id,
                    total,
                    succeeded,
                    failed,
                    result_json,
                    override_targets,
                )
                .await;
                state.emit_invalidation(org_id, "jobs", "/api/v1/jobs/active");
                state.emit_invalidation(org_id, "students", "/api/v1/students/bulk-register");
            }
            Err(err) => {
                orbis_infra::repositories::job_persistence::fail_job(
                    &state.db,
                    job_id,
                    total,
                    err.to_string(),
                    None,
                )
                .await;
                state.emit_invalidation(org_id, "jobs", "/api/v1/jobs/active");
            }
        }
    });

    Ok(ApiResponse::ok(job))
}

pub async fn get_bulk_register_students_job(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<
    Json<ApiResponse<orbis_infra::repositories::job_persistence::BulkJobStatusRecord>>,
    ApiError,
> {
    let job = orbis_infra::repositories::job_persistence::get_job_status(
        &state.db,
        ctx.tenant_id,
        id,
        "bulk_register_students",
    )
    .await
    .map_err(|err| ApiError::internal(format!("Failed to load bulk job: {err}")))?
    .ok_or_else(|| ApiError::not_found("Bulk import job not found"))?;
    Ok(ApiResponse::ok(job))
}

#[utoipa::path(post, path = "/api/v1/enrollments", request_body = EnrollStudentRequest,
    responses((status = 201, body = EnrollmentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn enroll_student(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<EnrollStudentRequest>,
) -> Result<Json<ApiResponse<EnrollmentDto>>, ApiError> {
    let study_mode = parse_study_mode(p.study_mode.as_deref());

    let e = state
        .student_service
        .enroll_student(
            &ctx,
            ctx.tenant_id,
            p.period_id,
            p.student_id,
            p.section_id,
            p.student_number,
            study_mode,
            p.discount_template_id,
            p.discount_amount,
            p.optional_fees,
        )
        .await?;

    Ok(ApiResponse::ok(e.into()))
}

#[utoipa::path(get, path = "/api/v1/enrollments",
    params(EnrollmentQuery),
    responses((status = 200, body = Vec<EnrollmentDto>)),
    security(("bearer" = [])), tag = "Student")]
pub async fn list_enrollments(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<EnrollmentQuery>,
) -> Result<Json<ApiResponse<Vec<EnrollmentDto>>>, ApiError> {
    let enrollments = if q.period_id.is_some() || q.section_id.is_some() || q.student_id.is_some() {
        state
            .student_service
            .list_enrollments(
                ctx.tenant_id,
                EnrollmentFilter {
                    period_id: q.period_id,
                    section_id: q.section_id,
                    student_id: q.student_id,
                    pagination: Some(PaginationParams {
                        page: q.page,
                        page_size: q.page_size.or(Some(100)),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await?
            .items
    } else {
        Vec::new()
    };
    let dtos = enrollments.into_iter().map(Into::into).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/enrollments/{id}",
    params(("id" = Uuid, Path, description = "Enrollment ID")),
    responses((status = 200, body = EnrollmentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn get_enrollment(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<EnrollmentDto>>, ApiError> {
    let e = state.student_service.get_enrollment(&ctx, id).await?;
    Ok(ApiResponse::ok(e.into()))
}

#[utoipa::path(get, path = "/api/v1/enrollments/{id}/assess-fees",
    params(("id" = Uuid, Path, description = "Enrollment ID")),
    responses((status = 200, description = "Durable billing job status")),
    security(("bearer" = [])), tag = "Finance")]
pub async fn enrollment_billing_status(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, ApiError> {
    let status = state
        .student_service
        .enrollment_billing_status(&ctx, id)
        .await?;
    Ok(ApiResponse::ok(serde_json::to_value(status).map_err(
        |error| orbis_domain::errors::DomainError::Internal(error.to_string()),
    )?))
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct AssessFeesQuery {
    #[serde(default)]
    current: bool,
}

#[utoipa::path(post, path = "/api/v1/enrollments/{id}/assess-fees",
    params(("id" = Uuid, Path, description = "Enrollment ID"), AssessFeesQuery),
    responses((status = 200, description = "Idempotent mandatory-fee assessment")),
    security(("bearer" = [])), tag = "Finance")]
pub async fn assess_enrollment_fees(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Query(query): Query<AssessFeesQuery>,
) -> Result<Json<ApiResponse<serde_json::Value>>, ApiError> {
    if !query.current
        && state
            .student_service
            .retry_enrollment_billing(&ctx, id)
            .await?
    {
        return Ok(ApiResponse::ok(serde_json::json!({
            "assessed_count": 0, "fees": [], "queued": true,
        })));
    }
    let fees = state
        .student_service
        .assess_enrollment_fees(&ctx, id, query.current)
        .await?;
    Ok(ApiResponse::ok(serde_json::json!({
        "assessed_count": fees.len(),
        "fees": fees,
    })))
}

#[utoipa::path(patch, path = "/api/v1/enrollments/{id}/study-mode", request_body = ChangeStudyModeRequest,
    params(("id" = Uuid, Path, description = "Enrollment ID")),
    responses((status = 200, body = EnrollmentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn change_study_mode(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<ChangeStudyModeRequest>,
) -> Result<Json<ApiResponse<EnrollmentDto>>, ApiError> {
    let new_mode = try_parse_study_mode(&p.new_mode)
        .ok_or_else(|| ApiError::bad_request(format!("Unsupported study mode: {}", p.new_mode)))?;
    let reason = p.reason;
    let e = state
        .student_service
        .change_study_mode(&ctx, id, new_mode, reason)
        .await?;
    Ok(ApiResponse::ok(e.into()))
}

#[utoipa::path(post, path = "/api/v1/enrollments/{id}/transfer-class", request_body = TransferClassRequest,
    params(("id" = Uuid, Path, description = "Enrollment ID")),
    responses((status = 200, body = EnrollmentDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn transfer_class(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<TransferClassRequest>,
) -> Result<Json<ApiResponse<EnrollmentDto>>, ApiError> {
    let e = state
        .student_service
        .transfer_class(&ctx, id, p.target_section_id, p.reason)
        .await?;
    Ok(ApiResponse::ok(e.into()))
}

#[utoipa::path(post, path = "/api/v1/student-guardians", request_body = AssignGuardianRequest,
    responses((status = 201, body = GuardianDto)),
    security(("bearer" = [])), tag = "Student")]
pub async fn assign_guardian(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<AssignGuardianRequest>,
) -> Result<Json<ApiResponse<GuardianDto>>, ApiError> {
    let g = state
        .student_service
        .assign_guardian_full(
            &ctx,
            p.student_id,
            p.guardian_id,
            p.relationship,
            p.relationship_ar,
            p.is_primary.unwrap_or(false),
            p.is_emergency_contact,
            p.is_authorized_pickup,
            p.is_payer,
            p.payment_share_percent,
            p.occupation,
            p.employer,
            p.work_phone,
            p.notes,
        )
        .await?;

    Ok(ApiResponse::ok(GuardianDto {
        id: g.id,
        student_id: g.student_id,
        guardian_id: g.guardian_id,
        relationship: g.relationship,
        relationship_ar: g.relationship_ar,
        is_primary: g.is_primary,
        is_emergency_contact: g.is_emergency_contact,
        is_authorized_pickup: g.is_authorized_pickup,
        is_payer: g.is_payer,
        payment_share_percent: g.payment_share_percent,
        occupation: g.occupation,
        employer: g.employer,
        work_phone: g.work_phone,
        notes: g.notes,
        created_at: g.created_at,
        updated_at: g.updated_at,
    }))
}

#[utoipa::path(get, path = "/api/v1/student-guardians",
    params(GuardianQuery),
    responses((status = 200, body = Vec<GuardianDto>)),
    security(("bearer" = [])), tag = "Student")]
pub async fn list_guardians(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<GuardianQuery>,
) -> Result<Json<ApiResponse<Vec<GuardianDto>>>, ApiError> {
    let guardians = state
        .student_service
        .get_student_guardians(&ctx, q.student_id)
        .await?;
    let dtos = guardians
        .into_iter()
        .map(|g| GuardianDto {
            id: g.id,
            student_id: g.student_id,
            guardian_id: g.guardian_id,
            relationship: g.relationship,
            relationship_ar: g.relationship_ar,
            is_primary: g.is_primary,
            is_emergency_contact: g.is_emergency_contact,
            is_authorized_pickup: g.is_authorized_pickup,
            is_payer: g.is_payer,
            payment_share_percent: g.payment_share_percent,
            occupation: g.occupation,
            employer: g.employer,
            work_phone: g.work_phone,
            notes: g.notes,
            created_at: g.created_at,
            updated_at: g.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(delete, path = "/api/v1/students/{student_id}/guardians/{guardian_id}",
    params(
        ("student_id" = Uuid, Path, description = "Student ID"),
        ("guardian_id" = Uuid, Path, description = "Guardian ID")
    ),
    responses((status = 200, body = bool)),
    security(("bearer" = [])), tag = "Student")]
pub async fn remove_guardian(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path((student_id, guardian_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .student_service
        .remove_guardian(&ctx, student_id, guardian_id)
        .await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(post, path = "/api/v1/students/check-duplicate", request_body = DuplicateCheckRequest,
    responses((status = 200, body = DuplicateCheckResponse)),
    security(("bearer" = [])), tag = "Student")]
pub async fn check_duplicate(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<DuplicateCheckRequest>,
) -> Result<Json<ApiResponse<DuplicateCheckResponse>>, ApiError> {
    let input = orbis_app::services::student_service::DuplicateCheckInput {
        national_id: p.national_id,
        phone: p.phone,
        email: p.email,
        full_name: p.full_name,
        first_name: p.first_name,
        middle_name: p.middle_name,
        last_name: p.last_name,
        first_name_ar: p.first_name_ar,
        middle_name_ar: p.middle_name_ar,
        last_name_ar: p.last_name_ar,
        birth_date: p.birth_date,
        exclude_student_id: p.exclude_student_id,
    };

    let result = state
        .student_service
        .check_duplicate(&ctx, ctx.tenant_id, input)
        .await?;
    let matches = result
        .matches
        .into_iter()
        .map(|m| DuplicateMatchDto {
            field: m.field,
            value: m.value,
            matched_person_id: m.matched_person_id,
            matched_person_name: m.matched_person_name,
            student_id: m.student_id,
            student_number: m.student_number,
            reason: m.reason,
            confidence: m.confidence,
        })
        .collect();

    Ok(ApiResponse::ok(DuplicateCheckResponse {
        has_duplicate: result.has_duplicate,
        matches,
    }))
}

#[utoipa::path(post, path = "/api/v1/enrollments/bulk-transfer", request_body = BulkTransferClassesRequest,
    responses((status = 200, body = BulkTransferClassesResponse)),
    security(("bearer" = [])), tag = "Student")]
pub async fn bulk_transfer_classes(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(request): Json<BulkTransferClassesRequest>,
) -> Result<Json<ApiResponse<BulkTransferClassesResponse>>, ApiError> {
    let items = request
        .items
        .into_iter()
        .map(
            |item| orbis_app::services::student_service::BulkTransferStudentItem {
                enrollment_id: item.enrollment_id,
                target_section_id: item.target_section_id,
                reason: item.reason,
            },
        )
        .collect();
    let result = state
        .student_service
        .bulk_transfer_classes(&ctx, ctx.tenant_id, items, request.atomic.unwrap_or(true))
        .await?;

    Ok(ApiResponse::ok(BulkTransferClassesResponse {
        total: result.total,
        succeeded: result.succeeded,
        failed: result.failed,
        items: result
            .items
            .into_iter()
            .map(|item| BulkTransferClassItemResult {
                enrollment_id: item.enrollment_id,
                success: item.success,
                error: item.error,
            })
            .collect(),
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NotifyGuardianRequest {
    pub channel: String,
    pub recipient: String,
    pub subject: Option<String>,
    pub body: String,
    pub integration_id: Option<Uuid>,
    pub guardian_user_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NotifyGuardianResponse {
    pub status: String,
    pub channel: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/students/{id}/notify-guardian",
    params(("id" = Uuid, Path, description = "Student ID")),
    request_body = NotifyGuardianRequest,
    responses((status = 200, body = NotifyGuardianResponse)),
    security(("bearer" = [])),
    tag = "Student"
)]
pub async fn notify_guardian(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<NotifyGuardianRequest>,
) -> Result<Json<ApiResponse<NotifyGuardianResponse>>, ApiError> {
    let detail = state
        .student_service
        .get_student(id)
        .await?
        .ok_or_else(|| DomainError::NotFound(format!("Student {id} not found")))?;
    if detail.student.org_id != ctx.tenant_id {
        return Err(DomainError::NotFound(format!("Student {id} not found")).into());
    }

    let body = p.body.trim().to_string();
    if body.is_empty() {
        return Err(DomainError::Validation("Notification message body is required".into()).into());
    }

    let channel = p.channel.trim().to_ascii_lowercase();
    match channel.as_str() {
        "in_app" => {
            let user_id = p.guardian_user_id.ok_or_else(|| {
                DomainError::Validation(
                    "Guardian user account is required for in-app notification".into(),
                )
            })?;
            let title = p
                .subject
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("School Contact Request")
                .to_string();
            state
                .notification_service
                .create(CreateNotificationInput {
                    org_id: ctx.tenant_id,
                    recipient_user_id: user_id,
                    category: "student_contact".into(),
                    priority: "high".into(),
                    title: title.clone(),
                    title_ar: Some(title),
                    body: body.clone(),
                    body_ar: Some(body),
                    entity_type: Some("student".into()),
                    entity_id: Some(id),
                    action_route: Some(format!("/students/{id}")),
                    source_event: "guardian.contact_requested".into(),
                    correlation_id: format!("guardian-notify-{id}-{}", Uuid::new_v4()),
                    expires_at: None,
                })
                .await?;
        }
        "whatsapp" | "sms" | "email" => {
            let recipient = p.recipient.trim().to_string();
            if recipient.is_empty() {
                return Err(
                    DomainError::Validation("Notification recipient is required".into()).into(),
                );
            }
            state
                .notification_adapter
                .send(
                    &ctx,
                    &NotificationRequest {
                        channel: channel.clone(),
                        recipient,
                        subject: p
                            .subject
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string),
                        body,
                        integration_id: p.integration_id,
                    },
                )
                .await?;
        }
        _ => {
            return Err(DomainError::Validation(format!(
                "Unsupported notification channel '{channel}'"
            ))
            .into());
        }
    }

    Ok(ApiResponse::ok(NotifyGuardianResponse {
        status: "sent".into(),
        channel,
    }))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/students",
            post(register_student).get(list_students),
        )
        .route(
            "/api/v1/students/bulk-register",
            post(bulk_register_students),
        )
        .route(
            "/api/v1/students/bulk-register/jobs",
            post(start_bulk_register_students_job),
        )
        .route(
            "/api/v1/students/bulk-register/jobs/:id",
            get(get_bulk_register_students_job),
        )
        .route("/api/v1/students/me", get(get_my_student))
        .route("/api/v1/students/trash", get(list_trash_students))
        .route("/api/v1/students/check-duplicate", post(check_duplicate))
        .route(
            "/api/v1/students/:id",
            get(get_student).delete(delete_student),
        )
        .route("/api/v1/students/:id/status", patch(update_student_status))
        .route(
            "/api/v1/students/:id/profile",
            patch(update_student_profile),
        )
        .route("/api/v1/students/:id/restore", post(restore_student))
        .route(
            "/api/v1/students/:student_id/guardians/:guardian_id",
            delete(remove_guardian),
        )
        .route(
            "/api/v1/enrollments",
            post(enroll_student).get(list_enrollments),
        )
        .route("/api/v1/enrollments/:id", get(get_enrollment))
        .route(
            "/api/v1/enrollments/:id/assess-fees",
            post(assess_enrollment_fees).get(enrollment_billing_status),
        )
        .route(
            "/api/v1/enrollments/:id/study-mode",
            patch(change_study_mode),
        )
        .route(
            "/api/v1/enrollments/:id/transfer-class",
            post(transfer_class),
        )
        .route(
            "/api/v1/enrollments/bulk-transfer",
            post(bulk_transfer_classes),
        )
        .route(
            "/api/v1/student-guardians",
            post(assign_guardian).get(list_guardians),
        )
        .route(
            "/api/v1/students/:id/notify-guardian",
            post(notify_guardian),
        )
}
