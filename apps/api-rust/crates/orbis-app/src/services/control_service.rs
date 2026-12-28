use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use chrono::{NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use orbis_domain::arabic::{
    compare_natural_student_number, compare_student_and_person, normalize_arabic,
};
use orbis_domain::entities::{
    academic_period::AcademicPeriod,
    attendance::Attendance,
    enrollment::{Enrollment, EnrollmentStatus},
    exam_committee::{ExamCommittee, ExamCommitteeAssignment},
    exam_control_ops::ExamCustodyLog,
    exam_schedule::ExamSchedule,
    exam_session::{ControlPolicy, ExamSession},
    grade::Grade,
    person::Person,
    seating_number::SeatingNumber,
    secret_number::SecretNumber,
    section::Section,
    settings::StudentSortSettings,
    student::Student,
};
use orbis_domain::errors::DomainError;
use orbis_domain::iam::permission::Permission;

use crate::context::RequestContext;
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::repositories::{
    AcademicPeriodRepository, AttendanceRepository, EmployeeRepository, EnrollmentRepository,
    ExamCommitteeAssignmentRepository, ExamCommitteeRepository, ExamCustodyLogRepository,
    ExamProctorRepository, ExamScheduleRepository, ExamSessionRepository, GradeRepository,
    OrganizationRepository, PersonRepository, PolicyRepository, RoomRepository,
    SeatingNumberRepository, SecretNumberRepository, SectionRepository, SectionSubjectRepository,
    StudentRepository, SubjectRepository,
};

// ============================================================================
// DTOs & Configuration Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateControlSessionInput {
    pub period_id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub session_type: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub control_policy: Option<ControlPolicy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateControlSessionInput {
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub session_type: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub status: Option<String>,
    pub control_policy: Option<ControlPolicy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlScheduleInput {
    pub section_subject_id: Option<Uuid>,
    pub subject_id: Option<Uuid>,
    pub grade_level_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub exam_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub max_score: Option<f64>,
    pub passing_score: Option<f64>,
    pub exam_type: Option<String>,
    pub component_code: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeatingGenerationConfig {
    /// `"global_sequential"` | `"per_grade_sequential"`
    #[serde(default = "default_global_seq")]
    pub numbering_mode: String,
    #[serde(default = "default_start_num")]
    pub start_number: u32,
    #[serde(default = "default_grade_step")]
    pub grade_step: u32,
    #[serde(default)]
    pub grade_start_numbers: HashMap<String, u32>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    #[serde(default)]
    pub pad_length: usize,
    /// `"alphabetical_ar"` | `"alphabetical_en"` | `"student_code"`
    #[serde(default = "default_ordering")]
    pub ordering: String,
    /// `"skip_existing"` | `"fill_gaps"` | `"regenerate_all"`
    #[serde(default = "default_skip_existing")]
    pub conflict_mode: String,
    #[serde(default)]
    pub include_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub exclude_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub include_levels: Vec<String>,
    #[serde(default)]
    pub exclude_levels: Vec<String>,
    #[serde(default = "default_true")]
    pub exclude_deprived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeatingPreviewItem {
    pub student_id: Uuid,
    pub student_number: String,
    pub student_name: String,
    pub student_name_ar: Option<String>,
    pub section_id: Option<Uuid>,
    pub section_name: Option<String>,
    pub level: Option<String>,
    pub seating_number: String,
    pub sort_order: i32,
    pub status: String, // "new" | "existing" | "updated"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeatingPreviewResponse {
    pub total_candidates: usize,
    pub already_assigned: usize,
    pub to_assign: usize,
    pub excluded_count: usize,
    pub warnings: Vec<String>,
    pub items: Vec<SeatingPreviewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretGenerationConfig {
    /// `"session"` | `"schedule"`
    #[serde(default = "default_schedule_scope")]
    pub scope: String,
    pub exam_schedule_id: Option<Uuid>,
    /// `"numeric"` | `"alphabetic"` | `"alphanumeric"`
    #[serde(default = "default_numeric_fmt")]
    pub format: String,
    /// `"random"` | `"sequential"`
    #[serde(default = "default_random_mode")]
    pub generation_mode: String,
    #[serde(default = "default_secret_length")]
    pub length: usize,
    #[serde(default = "default_secret_start")]
    pub start_number: u64,
    #[serde(default = "default_one")]
    pub step: u64,
    #[serde(default = "default_true")]
    pub shuffle_sequential: bool,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    #[serde(default = "default_true")]
    pub exclude_ambiguous_chars: bool,
    /// `"skip_existing"` | `"regenerate_all"`
    #[serde(default = "default_skip_existing")]
    pub conflict_mode: String,
    #[serde(default)]
    pub include_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub exclude_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub include_levels: Vec<String>,
    #[serde(default)]
    pub exclude_levels: Vec<String>,
    #[serde(default = "default_true")]
    pub exclude_deprived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretPreviewItem {
    pub student_id: Uuid,
    pub student_number: String,
    pub student_name: String,
    pub student_name_ar: Option<String>,
    pub section_name: Option<String>,
    pub level: Option<String>,
    pub secret_number: String,
    pub status: String, // "new" | "existing"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretPreviewResponse {
    pub scope: String,
    pub total_candidates: usize,
    pub already_assigned: usize,
    pub to_assign: usize,
    pub excluded_count: usize,
    pub warnings: Vec<String>,
    pub items: Vec<SecretPreviewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitteeDistributionRule {
    pub name: String,
    /// `"independent_per_grade"` | `"independent_per_section"` | `"mixed_groups"`
    pub mode: String,
    /// Grade/level labels included in this rule (e.g. ["kg1", "kg2", "grade_1"] or ["grade_4", "grade_5"]).
    #[serde(default)]
    pub levels: Vec<String>,
    /// Optional explicit section IDs included in this rule.
    #[serde(default)]
    pub section_ids: Vec<Uuid>,
    /// Max students per committee when auto-creating or filling.
    #[serde(default = "default_committee_cap")]
    pub max_capacity: i32,
    /// For `"mixed_groups"`: how many distinct grades/groups share one committee (default 2).
    #[serde(default = "default_two")]
    pub max_groups_per_committee: usize,
    /// `"balanced_columns"` | `"interleaved"` | `"sequential"`
    #[serde(default = "default_balanced_cols")]
    pub strategy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitteeDistributionConfig {
    pub exam_schedule_id: Option<Uuid>,
    #[serde(default = "default_true")]
    pub auto_create_committees: bool,
    #[serde(default = "default_one_i32")]
    pub start_committee_number: i32,
    #[serde(default)]
    pub rules: Vec<CommitteeDistributionRule>,
    #[serde(default)]
    pub exclude_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub exclude_levels: Vec<String>,
    #[serde(default)]
    pub allow_capacity_override: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitteePreviewSummary {
    pub committee_code: String,
    pub committee_name: String,
    pub committee_name_ar: Option<String>,
    pub committee_type: String,
    pub capacity: i32,
    pub assigned_count: usize,
    pub subgroups: Vec<CommitteeSubgroupCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitteeSubgroupCount {
    pub label: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitteeDistributionPreview {
    pub total_candidates: usize,
    pub assigned_count: usize,
    pub unassigned_count: usize,
    pub shortfall_count: usize,
    pub warnings: Vec<String>,
    pub committees: Vec<CommitteePreviewSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationScheduleSummary {
    pub exam_schedule_id: Uuid,
    pub exam_date: NaiveDate,
    pub total_candidates: usize,
    pub present_count: usize,
    pub absent_count: usize,
    pub excused_count: usize,
    pub deprived_count: usize,
    pub custody_paper_count: i32,
    pub graded_count: usize,
    pub passed_count: usize,
    pub failed_count: usize,
    pub discrepancies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationSummary {
    pub exam_session_id: Uuid,
    pub status: String,
    pub is_approved: bool,
    pub total_schedules: usize,
    pub schedules: Vec<ReconciliationScheduleSummary>,
    pub discrepancies: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CandidateRecord {
    pub student: Student,
    pub person: Option<Person>,
    pub enrollment: Enrollment,
    pub section: Option<Section>,
    pub level_label: String,
    pub section_name: String,
    pub display_name_en: String,
    pub display_name_ar: String,
    pub is_deprived: bool,
}

fn default_global_seq() -> String {
    "global_sequential".to_string()
}
fn default_start_num() -> u32 {
    1001
}
fn default_grade_step() -> u32 {
    1000
}
fn default_ordering() -> String {
    "alphabetical_ar".to_string()
}
fn default_skip_existing() -> String {
    "skip_existing".to_string()
}
fn default_schedule_scope() -> String {
    "schedule".to_string()
}
fn default_numeric_fmt() -> String {
    "numeric".to_string()
}
fn default_random_mode() -> String {
    "random".to_string()
}
fn default_secret_length() -> usize {
    4
}
fn default_secret_start() -> u64 {
    100
}
fn default_one() -> u64 {
    1
}
fn default_true() -> bool {
    true
}
fn default_committee_cap() -> i32 {
    30
}
fn default_two() -> usize {
    2
}
fn default_one_i32() -> i32 {
    1
}
fn default_balanced_cols() -> String {
    "balanced_columns".to_string()
}

// ============================================================================
// ControlService
// ============================================================================

pub struct ControlService {
    pub org_repo: Arc<dyn OrganizationRepository>,
    pub period_repo: Arc<dyn AcademicPeriodRepository>,
    pub exam_session_repo: Arc<dyn ExamSessionRepository>,
    pub exam_schedule_repo: Arc<dyn ExamScheduleRepository>,
    pub seating_number_repo: Arc<dyn SeatingNumberRepository>,
    pub secret_number_repo: Arc<dyn SecretNumberRepository>,
    pub exam_proctor_repo: Arc<dyn ExamProctorRepository>,
    pub committee_repo: Arc<dyn ExamCommitteeRepository>,
    pub committee_assignment_repo: Arc<dyn ExamCommitteeAssignmentRepository>,
    pub attendance_repo: Arc<dyn AttendanceRepository>,
    pub custody_repo: Arc<dyn ExamCustodyLogRepository>,
    pub policy_repo: Arc<dyn PolicyRepository>,
    pub enrollment_repo: Arc<dyn EnrollmentRepository>,
    pub student_repo: Arc<dyn StudentRepository>,
    pub person_repo: Arc<dyn PersonRepository>,
    pub section_repo: Arc<dyn SectionRepository>,
    pub section_subject_repo: Arc<dyn SectionSubjectRepository>,
    pub subject_repo: Arc<dyn SubjectRepository>,
    pub room_repo: Arc<dyn RoomRepository>,
    pub employee_repo: Arc<dyn EmployeeRepository>,
    pub grade_repo: Arc<dyn GradeRepository>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
}

impl ControlService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        org_repo: Arc<dyn OrganizationRepository>,
        period_repo: Arc<dyn AcademicPeriodRepository>,
        exam_session_repo: Arc<dyn ExamSessionRepository>,
        exam_schedule_repo: Arc<dyn ExamScheduleRepository>,
        seating_number_repo: Arc<dyn SeatingNumberRepository>,
        secret_number_repo: Arc<dyn SecretNumberRepository>,
        exam_proctor_repo: Arc<dyn ExamProctorRepository>,
        committee_repo: Arc<dyn ExamCommitteeRepository>,
        committee_assignment_repo: Arc<dyn ExamCommitteeAssignmentRepository>,
        attendance_repo: Arc<dyn AttendanceRepository>,
        custody_repo: Arc<dyn ExamCustodyLogRepository>,
        policy_repo: Arc<dyn PolicyRepository>,
        enrollment_repo: Arc<dyn EnrollmentRepository>,
        student_repo: Arc<dyn StudentRepository>,
        person_repo: Arc<dyn PersonRepository>,
        section_repo: Arc<dyn SectionRepository>,
        section_subject_repo: Arc<dyn SectionSubjectRepository>,
        subject_repo: Arc<dyn SubjectRepository>,
        room_repo: Arc<dyn RoomRepository>,
        employee_repo: Arc<dyn EmployeeRepository>,
        grade_repo: Arc<dyn GradeRepository>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            org_repo,
            period_repo,
            exam_session_repo,
            exam_schedule_repo,
            seating_number_repo,
            secret_number_repo,
            exam_proctor_repo,
            committee_repo,
            committee_assignment_repo,
            attendance_repo,
            custody_repo,
            policy_repo,
            enrollment_repo,
            student_repo,
            person_repo,
            section_repo,
            section_subject_repo,
            subject_repo,
            room_repo,
            employee_repo,
            grade_repo,
            permission_checker,
        }
    }

    // ------------------------------------------------------------------------
    // 1. Sessions & Policies
    // ------------------------------------------------------------------------

    pub async fn create_session(
        &self,
        ctx: &RequestContext,
        input: CreateControlSessionInput,
    ) -> Result<ExamSession, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamSessionWrite)
            .await?;
        validate_session_type(&input.session_type)?;
        if input.end_date < input.start_date {
            return Err(DomainError::Validation(
                "Exam session end date must be on or after start date".into(),
            ));
        }
        let name = input.name.trim().to_owned();
        if name.is_empty()
            && input
                .name_ar
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            return Err(DomainError::Validation("Session name is required".into()));
        }
        let org = self
            .org_repo
            .find_by_id(ctx.tenant_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        let period = self
            .period_repo
            .find_by_id(input.period_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?;
        if period.org_id != ctx.tenant_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        let institution_scope = org.institution_type.clone();
        let policy_settings = self.policy_repo.get_settings(ctx.tenant_id).await.ok();
        let control_policy = input.control_policy.unwrap_or_else(|| {
            let mut base =
                ControlPolicy::default_for_institution(&institution_scope, &input.session_type);
            if let Some(settings) = policy_settings {
                if let Some(profile) = settings.entity_profile {
                    base.use_seating_numbers = profile.exams.seating_auto_assign;
                    base.use_secret_numbers = profile.exams.secret_numbers_enabled;
                    base.use_committees = profile.exams.committees_enabled;
                    base.allow_blind_grading = profile.exams.blind_grading_enabled;
                }
            }
            base
        });
        let now = Utc::now();
        let session = ExamSession {
            id: Uuid::new_v4(),
            org_id: ctx.tenant_id,
            period_id: input.period_id,
            name: if name.is_empty() {
                input.name_ar.clone().unwrap_or_default()
            } else {
                name
            },
            name_ar: input
                .name_ar
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            session_type: input.session_type,
            start_date: input.start_date,
            end_date: input.end_date,
            status: "draft".to_string(),
            institution_scope,
            control_policy,
            seating_locked: false,
            secrets_locked: false,
            grades_approved_at: None,
            grades_approved_by: None,
            results_published_at: None,
            created_at: now,
            updated_at: now,
        };
        self.exam_session_repo.save(ctx, &session).await?;
        Ok(session)
    }

    pub async fn list_sessions(
        &self,
        ctx: &RequestContext,
        period_id: Option<Uuid>,
    ) -> Result<Vec<ExamSession>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamSessionRead)
            .await?;
        let mut sessions = match period_id {
            Some(pid) => {
                self.exam_session_repo
                    .find_by_period(ctx.tenant_id, pid)
                    .await?
            }
            None => self.exam_session_repo.find_by_org(ctx.tenant_id).await?,
        };
        sessions.sort_by(|a, b| b.start_date.cmp(&a.start_date));
        Ok(sessions)
    }

    pub async fn get_session(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<ExamSession, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamSessionRead)
            .await?;
        let session = self
            .exam_session_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam session not found".into()))?;
        if session.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Exam session not found".into()));
        }
        Ok(session)
    }

    pub async fn update_session(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        input: UpdateControlSessionInput,
    ) -> Result<ExamSession, DomainError> {
        if input.status.is_some() {
            self.permission_checker
                .check(ctx, Permission::ExamSessionActivate)
                .await?;
        }
        if input.name.is_some()
            || input.name_ar.is_some()
            || input.session_type.is_some()
            || input.start_date.is_some()
            || input.end_date.is_some()
            || input.control_policy.is_some()
        {
            self.permission_checker
                .check(ctx, Permission::ExamSessionWrite)
                .await?;
        }

        let mut session = self.get_session(ctx, id).await?;
        if let Some(name) = input.name {
            let trimmed = name.trim().to_owned();
            if trimmed.is_empty() {
                return Err(DomainError::Validation(
                    "Session name cannot be empty".into(),
                ));
            }
            session.name = trimmed;
        }
        if let Some(name_ar) = input.name_ar {
            let trimmed = name_ar.trim().to_owned();
            session.name_ar = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            };
        }
        if let Some(st) = input.session_type {
            validate_session_type(&st)?;
            session.session_type = st;
        }
        if let Some(sd) = input.start_date {
            session.start_date = sd;
        }
        if let Some(ed) = input.end_date {
            session.end_date = ed;
        }
        if session.end_date < session.start_date {
            return Err(DomainError::Validation(
                "Exam session end date must be on or after start date".into(),
            ));
        }
        if let Some(policy) = input.control_policy {
            session.control_policy = policy;
        }
        if let Some(next_status) = input.status {
            validate_status_transition(&session, &next_status)?;
            session.status = next_status;
        }
        session.updated_at = Utc::now();
        self.exam_session_repo.save(ctx, &session).await?;
        Ok(session)
    }

    pub async fn delete_session(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamSessionDelete)
            .await?;
        let session = self.get_session(ctx, id).await?;
        if session.status != "draft" {
            return Err(DomainError::Conflict(
                "Only draft exam sessions can be deleted".into(),
            ));
        }
        if !self
            .exam_schedule_repo
            .find_by_session(id)
            .await?
            .is_empty()
        {
            return Err(DomainError::Conflict(
                "Remove exam schedules before deleting this session".into(),
            ));
        }
        if !self
            .seating_number_repo
            .find_by_session(id)
            .await?
            .is_empty()
        {
            return Err(DomainError::Conflict(
                "Clear seating numbers before deleting this session".into(),
            ));
        }
        if !self.committee_repo.find_by_session(id).await?.is_empty() {
            return Err(DomainError::Conflict(
                "Remove committees before deleting this session".into(),
            ));
        }
        self.exam_session_repo.delete(ctx, &session).await
    }

    pub async fn set_seating_lock(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        locked: bool,
    ) -> Result<ExamSession, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        let mut session = self.get_session(ctx, session_id).await?;
        session.seating_locked = locked;
        session.updated_at = Utc::now();
        self.exam_session_repo.save(ctx, &session).await?;
        Ok(session)
    }

    pub async fn set_secrets_lock(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        locked: bool,
    ) -> Result<ExamSession, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SecretNumberGenerate)
            .await?;
        let mut session = self.get_session(ctx, session_id).await?;
        session.secrets_locked = locked;
        session.updated_at = Utc::now();
        self.exam_session_repo.save(ctx, &session).await?;
        Ok(session)
    }

    // ------------------------------------------------------------------------
    // 2. Schedules
    // ------------------------------------------------------------------------

    pub async fn create_schedules_bulk(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        inputs: Vec<ControlScheduleInput>,
    ) -> Result<Vec<ExamSchedule>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamScheduleWrite)
            .await?;
        let session = self.get_session(ctx, session_id).await?;
        if !matches!(session.status.as_str(), "draft" | "scheduled") {
            return Err(DomainError::Conflict(
                "Exam schedules can only be added in draft or scheduled sessions".into(),
            ));
        }
        let existing = self.exam_schedule_repo.find_by_session(session_id).await?;
        let existing_by_ss: HashMap<Uuid, &ExamSchedule> = existing
            .iter()
            .filter_map(|s| s.section_subject_id.map(|ss_id| (ss_id, s)))
            .collect();
        let now = Utc::now();
        let mut schedules = Vec::with_capacity(inputs.len());
        for input in inputs {
            if input.section_subject_id.is_none() && input.subject_id.is_none() {
                return Err(DomainError::Validation(
                    "Each exam schedule requires either section_subject_id or subject_id".into(),
                ));
            }
            if input.exam_date < session.start_date || input.exam_date > session.end_date {
                return Err(DomainError::Validation(format!(
                    "Exam date {} is outside session range ({}..{})",
                    input.exam_date, session.start_date, session.end_date
                )));
            }
            if input.end_time <= input.start_time {
                return Err(DomainError::Validation(
                    "Exam end time must be after start time".into(),
                ));
            }
            let matched = input
                .section_subject_id
                .and_then(|ss_id| existing_by_ss.get(&ss_id).copied());
            schedules.push(ExamSchedule {
                id: matched.map(|m| m.id).unwrap_or_else(Uuid::new_v4),
                exam_session_id: session_id,
                section_subject_id: input.section_subject_id,
                org_id: Some(ctx.tenant_id),
                subject_id: input.subject_id,
                grade_level_id: input.grade_level_id,
                section_id: input.section_id,
                exam_date: input.exam_date,
                start_time: input.start_time,
                end_time: input.end_time,
                max_score: input.max_score,
                passing_score: input.passing_score,
                exam_type: input.exam_type.unwrap_or_else(|| "written".to_string()),
                component_code: input.component_code,
                notes: input.notes,
                created_at: matched.map(|m| m.created_at).unwrap_or(now),
                updated_at: now,
            });
        }
        self.exam_schedule_repo.save_bulk(ctx, &schedules).await?;
        Ok(schedules)
    }

    pub async fn list_schedules(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<Vec<ExamSchedule>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamScheduleRead)
            .await?;
        self.get_session(ctx, session_id).await?;
        let mut list = self.exam_schedule_repo.find_by_session(session_id).await?;
        list.sort_by(|a, b| (a.exam_date, a.start_time).cmp(&(b.exam_date, b.start_time)));
        Ok(list)
    }

    pub async fn delete_schedule(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamScheduleWrite)
            .await?;
        let schedule = self
            .exam_schedule_repo
            .find_by_id(schedule_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam schedule not found".into()))?;
        let session = self.get_session(ctx, schedule.exam_session_id).await?;
        if !matches!(session.status.as_str(), "draft" | "scheduled") {
            return Err(DomainError::Conflict(
                "Schedules cannot be deleted after session becomes active".into(),
            ));
        }
        if !self
            .exam_proctor_repo
            .find_by_schedule(schedule_id)
            .await?
            .is_empty()
        {
            return Err(DomainError::Conflict(
                "Remove proctor assignments for this schedule before deleting it".into(),
            ));
        }
        if !self
            .attendance_repo
            .find_by_exam_schedule(ctx.tenant_id, schedule_id)
            .await?
            .is_empty()
        {
            return Err(DomainError::Conflict(
                "Attendance records exist for this schedule".into(),
            ));
        }
        self.exam_schedule_repo.delete(ctx, &schedule).await
    }

    // ------------------------------------------------------------------------
    // 3. Candidate Resolution (Institution-aware)
    // ------------------------------------------------------------------------

    async fn resolve_student_sort(&self, org_id: Uuid) -> StudentSortSettings {
        self.org_repo
            .find_by_id(org_id)
            .await
            .ok()
            .flatten()
            .and_then(|org| org.settings)
            .and_then(|val| val.get("student_sort").cloned())
            .and_then(|v| serde_json::from_value::<StudentSortSettings>(v).ok())
            .unwrap_or_default()
    }

    async fn resolve_candidates(
        &self,
        ctx: &RequestContext,
        session: &ExamSession,
    ) -> Result<Vec<CandidateRecord>, DomainError> {
        let periods = self.period_repo.find_by_org(ctx.tenant_id).await?;
        let period_chain = collect_period_chain(&periods, session.period_id);
        let exam_schedules = self.exam_schedule_repo.find_by_session(session.id).await?;
        let mut scheduled_section_ids: HashSet<Uuid> = exam_schedules
            .iter()
            .filter_map(|sch| sch.section_id)
            .collect();
        let missing_ss_ids: Vec<Uuid> = exam_schedules
            .iter()
            .filter(|sch| sch.section_id.is_none())
            .filter_map(|sch| sch.section_subject_id)
            .collect();
        if !missing_ss_ids.is_empty() {
            let mut ss_section_map: HashMap<Uuid, Uuid> = HashMap::new();
            for pid in &period_chain {
                for ss in self.section_subject_repo.find_by_period(*pid).await? {
                    ss_section_map.insert(ss.id, ss.section_id);
                }
            }
            for ssid in missing_ss_ids {
                if let Some(sec_id) = ss_section_map.get(&ssid).copied() {
                    scheduled_section_ids.insert(sec_id);
                } else if let Some(ss) = self.section_subject_repo.find_by_id(ssid).await? {
                    scheduled_section_ids.insert(ss.section_id);
                }
            }
        }
        let students = self.student_repo.find_by_org(ctx.tenant_id).await?;
        let student_ids: Vec<Uuid> = students.iter().map(|s| s.id).collect();
        let enrollments = self
            .enrollment_repo
            .find_by_org_students_and_periods(ctx.tenant_id, &student_ids, &period_chain)
            .await?;
        let persons = self.person_repo.find_by_org(ctx.tenant_id).await?;
        let sections = self.section_repo.find_by_org(ctx.tenant_id).await?;

        let student_map: HashMap<Uuid, Student> = students.into_iter().map(|s| (s.id, s)).collect();
        let person_map: HashMap<Uuid, Person> = persons.into_iter().map(|p| (p.id, p)).collect();
        let section_map: HashMap<Uuid, Section> = sections.into_iter().map(|s| (s.id, s)).collect();

        // Pick the most specific active enrollment in the period chain per student.
        let period_rank: HashMap<Uuid, usize> = period_chain
            .iter()
            .enumerate()
            .map(|(i, id)| (*id, i))
            .collect();
        let mut best_enrollment: HashMap<Uuid, Enrollment> = HashMap::new();
        for e in enrollments {
            if e.org_id != ctx.tenant_id || !matches!(e.status, EnrollmentStatus::Active) {
                continue;
            }
            if !scheduled_section_ids.is_empty()
                && e.section_id
                    .is_none_or(|sid| !scheduled_section_ids.contains(&sid))
            {
                continue;
            }
            let Some(&rank) = period_rank.get(&e.period_id) else {
                continue;
            };
            let replace = best_enrollment
                .get(&e.student_id)
                .and_then(|cur| period_rank.get(&cur.period_id))
                .map(|&cur_rank| rank < cur_rank)
                .unwrap_or(true);
            if replace {
                best_enrollment.insert(e.student_id, e);
            }
        }

        let mut records = Vec::new();
        for (student_id, enrollment) in best_enrollment {
            let Some(student) = student_map.get(&student_id).cloned() else {
                continue;
            };
            if student.is_deleted {
                continue;
            }
            let person = person_map.get(&student.person_id).cloned();
            let section = enrollment
                .section_id
                .and_then(|sid| section_map.get(&sid).cloned());
            let level_label = section
                .as_ref()
                .and_then(|s| s.level.clone())
                .unwrap_or_else(|| "general".to_string());
            let section_name = section
                .as_ref()
                .map(|s| s.name_ar.clone().unwrap_or_else(|| s.name.clone()))
                .unwrap_or_else(|| "-".to_string());
            let (display_name_en, display_name_ar) = person
                .as_ref()
                .map(|p| {
                    let en = format!("{} {}", p.first_name, p.last_name)
                        .trim()
                        .to_string();
                    let ar = p.full_name_ar().unwrap_or_else(|| en.clone());
                    (en, ar)
                })
                .unwrap_or_else(|| {
                    (
                        student.student_number.clone(),
                        student.student_number.clone(),
                    )
                });
            let is_deprived = matches!(
                format!("{:?}", student.standing).to_lowercase().as_str(),
                "suspended" | "expelled" | "deprived"
            );

            records.push(CandidateRecord {
                student,
                person,
                enrollment,
                section,
                level_label,
                section_name,
                display_name_en,
                display_name_ar,
                is_deprived,
            });
        }
        let sort_settings = self.resolve_student_sort(ctx.tenant_id).await;
        records.sort_by(|a, b| {
            grade_rank(&a.level_label, &a.section_name)
                .cmp(&grade_rank(&b.level_label, &b.section_name))
                .then_with(|| compare_natural_student_number(&a.level_label, &b.level_label))
                .then_with(|| {
                    normalize_arabic(&a.section_name).cmp(&normalize_arabic(&b.section_name))
                })
                .then_with(|| {
                    compare_student_and_person(
                        &a.student,
                        a.person.as_ref(),
                        Some(&a.section_name),
                        &b.student,
                        b.person.as_ref(),
                        Some(&b.section_name),
                        &sort_settings,
                    )
                })
        });
        Ok(records)
    }

    // ------------------------------------------------------------------------
    // 4. Seating Numbers Engine (Preview & Generate)
    // ------------------------------------------------------------------------

    pub async fn preview_seating_numbers(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        config: &SeatingGenerationConfig,
    ) -> Result<SeatingPreviewResponse, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberRead)
            .await?;
        let session = self.get_session(ctx, session_id).await?;
        let candidates = self.resolve_candidates(ctx, &session).await?;
        let existing = self.seating_number_repo.find_by_session(session_id).await?;
        let sort_settings = self.resolve_student_sort(ctx.tenant_id).await;
        Ok(compute_seating_plan_with_sort(
            &session,
            &candidates,
            &existing,
            config,
            &sort_settings,
        ))
    }

    pub async fn generate_seating_numbers(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        config: &SeatingGenerationConfig,
    ) -> Result<Vec<SeatingNumber>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        let session = self.get_session(ctx, session_id).await?;
        if !session.control_policy.use_seating_numbers {
            return Err(DomainError::Validation(
                "Seating numbers are disabled in this session's Control Policy".into(),
            ));
        }
        if session.seating_locked {
            return Err(DomainError::Conflict(
                "Seating numbers are locked for this session. Unlock them before regenerating."
                    .into(),
            ));
        }
        if config.conflict_mode == "regenerate_all" && session.grades_approved_at.is_some() {
            return Err(DomainError::Conflict(
                "Cannot regenerate all seating numbers after final grades have been approved."
                    .into(),
            ));
        }
        let candidates = self.resolve_candidates(ctx, &session).await?;
        let existing = self.seating_number_repo.find_by_session(session_id).await?;
        let sort_settings = self.resolve_student_sort(ctx.tenant_id).await;
        let plan = compute_seating_plan_with_sort(
            &session,
            &candidates,
            &existing,
            config,
            &sort_settings,
        );

        let now = Utc::now();
        if config.conflict_mode == "regenerate_all" {
            self.seating_number_repo
                .delete_by_session(ctx, session_id)
                .await?;
        }

        let assignments = self
            .committee_assignment_repo
            .find_by_session(session_id)
            .await?;
        let committees = self.committee_repo.find_by_session(session_id).await?;
        let comm_room_map: HashMap<Uuid, Option<Uuid>> =
            committees.iter().map(|c| (c.id, c.room_id)).collect();
        let student_comm_map: HashMap<Uuid, (Uuid, Option<Uuid>)> = assignments
            .iter()
            .filter(|a| a.exam_schedule_id.is_none())
            .chain(assignments.iter().filter(|a| a.exam_schedule_id.is_some()))
            .fold(HashMap::new(), |mut acc, a| {
                acc.entry(a.student_id).or_insert((
                    a.committee_id,
                    comm_room_map.get(&a.committee_id).copied().flatten(),
                ));
                acc
            });

        let to_insert: Vec<SeatingNumber> = plan
            .items
            .into_iter()
            .filter(|item| item.status == "new" || config.conflict_mode == "regenerate_all")
            .map(|item| {
                let (committee_id, room_id) = student_comm_map
                    .get(&item.student_id)
                    .map(|(cid, rid)| (Some(*cid), *rid))
                    .unwrap_or((None, None));
                SeatingNumber {
                    id: Uuid::new_v4(),
                    exam_session_id: session_id,
                    student_id: item.student_id,
                    seating_number: item.seating_number,
                    room_id,
                    org_id: Some(ctx.tenant_id),
                    committee_id,
                    grade_level_id: None,
                    section_id: item.section_id,
                    sort_order: item.sort_order,
                    is_locked: false,
                    created_at: now,
                    updated_at: now,
                }
            })
            .collect();

        if !to_insert.is_empty() {
            self.seating_number_repo
                .insert_bulk(ctx, &to_insert)
                .await?;
        }
        self.seating_number_repo.find_by_session(session_id).await
    }

    pub async fn list_seating_numbers(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<Vec<SeatingNumber>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberRead)
            .await?;
        self.get_session(ctx, session_id).await?;
        let mut list = self.seating_number_repo.find_by_session(session_id).await?;
        if list
            .iter()
            .any(|s| s.committee_id.is_none() || s.room_id.is_none())
        {
            let assignments = self
                .committee_assignment_repo
                .find_by_session(session_id)
                .await?;
            if !assignments.is_empty() {
                let committees = self.committee_repo.find_by_session(session_id).await?;
                let comm_room_map: HashMap<Uuid, Option<Uuid>> =
                    committees.iter().map(|c| (c.id, c.room_id)).collect();
                let mut student_comm_map: HashMap<Uuid, (Uuid, Option<Uuid>)> = HashMap::new();
                for a in assignments {
                    student_comm_map.entry(a.student_id).or_insert((
                        a.committee_id,
                        comm_room_map.get(&a.committee_id).copied().flatten(),
                    ));
                }
                for s in &mut list {
                    if let Some((cid, rid)) = student_comm_map.get(&s.student_id) {
                        if s.committee_id.is_none() {
                            s.committee_id = Some(*cid);
                        }
                        if s.room_id.is_none() {
                            s.room_id = *rid;
                        }
                    }
                }
            }
        }
        list.sort_by_key(|s| s.sort_order);
        Ok(list)
    }

    pub async fn delete_seating_number(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        let seating = self
            .seating_number_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Seating number not found".into()))?;
        let session = self.get_session(ctx, seating.exam_session_id).await?;
        if session.seating_locked || seating.is_locked {
            return Err(DomainError::Conflict(
                "Seating numbers are locked for this session".into(),
            ));
        }
        self.seating_number_repo.delete(ctx, &seating).await
    }

    pub async fn delete_seating_numbers_bulk(
        &self,
        ctx: &RequestContext,
        ids: &[Uuid],
    ) -> Result<usize, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        let mut deleted = 0usize;
        let mut unlocked_sessions: HashSet<Uuid> = HashSet::new();
        for &id in ids {
            let Some(seating) = self.seating_number_repo.find_by_id(id).await? else {
                continue;
            };
            if !unlocked_sessions.contains(&seating.exam_session_id) {
                let session = self.get_session(ctx, seating.exam_session_id).await?;
                if session.seating_locked {
                    return Err(DomainError::Conflict(
                        "Seating numbers are locked for this session".into(),
                    ));
                }
                unlocked_sessions.insert(seating.exam_session_id);
            }
            if seating.is_locked {
                return Err(DomainError::Conflict(
                    "Seating numbers are locked for this session".into(),
                ));
            }
            self.seating_number_repo.delete(ctx, &seating).await?;
            deleted += 1;
        }
        Ok(deleted)
    }

    // ------------------------------------------------------------------------
    // 5. Secret Numbers Engine (Independent, Preview & Generate & Handover)
    // ------------------------------------------------------------------------

    pub async fn preview_secret_numbers(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        config: &SecretGenerationConfig,
    ) -> Result<SecretPreviewResponse, DomainError> {
        let can_reveal = self
            .permission_checker
            .check(ctx, Permission::SecretNumberReveal)
            .await
            .is_ok();
        if !can_reveal {
            self.permission_checker
                .check(ctx, Permission::SecretNumberGenerate)
                .await?;
        }
        let session = self.get_session(ctx, session_id).await?;
        let candidates = self.resolve_candidates(ctx, &session).await?;
        let existing: Vec<SecretNumber> = self
            .secret_number_repo
            .find_by_session(session_id)
            .await?
            .into_iter()
            .filter(|s| s.exam_schedule_id.is_none())
            .collect();
        let sort_settings = self.resolve_student_sort(ctx.tenant_id).await;
        let mut plan = compute_secret_plan_with_sort(
            &session,
            &candidates,
            &existing,
            config,
            &sort_settings,
        )?;
        if !can_reveal {
            for item in &mut plan.items {
                item.secret_number = "***".to_string();
            }
        }
        Ok(plan)
    }

    pub async fn generate_secret_numbers(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        config: &SecretGenerationConfig,
    ) -> Result<Vec<SecretNumber>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SecretNumberGenerate)
            .await?;
        let session = self.get_session(ctx, session_id).await?;
        if !session.control_policy.use_secret_numbers {
            return Err(DomainError::Validation(
                "Secret numbers are disabled in this session's Control Policy".into(),
            ));
        }
        if session.secrets_locked {
            return Err(DomainError::Conflict(
                "Secret numbers are locked for this session".into(),
            ));
        }
        if config.conflict_mode == "regenerate_all" {
            if session.grades_approved_at.is_some() {
                return Err(DomainError::Conflict(
                    "Cannot regenerate secret numbers after final grades have been approved."
                        .into(),
                ));
            }
            let target_schedules = self.exam_schedule_repo.find_by_session(session_id).await?;
            for sch in &target_schedules {
                if let Some(ss_id) = sch.section_subject_id {
                    let grades = self.grade_repo.find_by_section_subject(ss_id).await?;
                    if grades
                        .iter()
                        .any(|g| g.period_id == session.period_id && g.secret_number_id.is_some())
                    {
                        return Err(DomainError::Conflict(
                            "Cannot regenerate all secret numbers because secret grades have already been recorded. Use 'fill_missing_only' instead.".into(),
                        ));
                    }
                }
            }
        }
        let candidates = self.resolve_candidates(ctx, &session).await?;
        let existing: Vec<SecretNumber> = self
            .secret_number_repo
            .find_by_session(session_id)
            .await?
            .into_iter()
            .filter(|s| s.exam_schedule_id.is_none())
            .collect();
        let sort_settings = self.resolve_student_sort(ctx.tenant_id).await;
        let plan = compute_secret_plan_with_sort(
            &session,
            &candidates,
            &existing,
            config,
            &sort_settings,
        )?;

        if config.conflict_mode == "regenerate_all" {
            self.secret_number_repo
                .delete_by_session(ctx, session_id)
                .await?;
        }

        let now = Utc::now();
        let to_insert: Vec<SecretNumber> = plan
            .items
            .into_iter()
            .filter(|item| item.status == "new" || config.conflict_mode == "regenerate_all")
            .map(|item| SecretNumber {
                id: Uuid::new_v4(),
                org_id: Some(ctx.tenant_id),
                exam_session_id: Some(session_id),
                exam_schedule_id: None,
                student_id: item.student_id,
                secret_number: item.secret_number,
                format: config.format.clone(),
                is_delivered: false,
                delivered_at: None,
                delivered_by: None,
                is_locked: false,
                created_at: now,
                updated_at: now,
            })
            .collect();

        if !to_insert.is_empty() {
            self.secret_number_repo.insert_bulk(ctx, &to_insert).await?;
        }
        Ok(self
            .secret_number_repo
            .find_by_session(session_id)
            .await?
            .into_iter()
            .filter(|s| s.exam_schedule_id.is_none())
            .collect())
    }

    pub async fn mark_secrets_delivered(
        &self,
        ctx: &RequestContext,
        secret_ids: &[Uuid],
    ) -> Result<u64, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SecretNumberGenerate)
            .await?;
        let actor_id = match ctx.actor {
            orbis_domain::iam::actor::Actor::User(id) => id,
            _ => Uuid::nil(),
        };
        self.secret_number_repo
            .mark_delivered_bulk(ctx, secret_ids, actor_id)
            .await
    }

    pub async fn list_secret_numbers(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        schedule_id: Option<Uuid>,
    ) -> Result<Vec<SecretNumber>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SecretNumberReveal)
            .await?;
        self.get_session(ctx, session_id).await?;
        match schedule_id {
            Some(sid) => {
                let by_schedule = self.secret_number_repo.find_by_schedule(sid).await?;
                if !by_schedule.is_empty() {
                    Ok(by_schedule)
                } else {
                    Ok(self
                        .secret_number_repo
                        .find_by_session(session_id)
                        .await?
                        .into_iter()
                        .filter(|s| s.exam_schedule_id.is_none())
                        .collect())
                }
            }
            None => self.secret_number_repo.find_by_session(session_id).await,
        }
    }

    // ------------------------------------------------------------------------
    // 6. Committees & Distribution Engine
    // ------------------------------------------------------------------------

    pub async fn create_committee(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        code: String,
        name: String,
        name_ar: Option<String>,
        location: Option<String>,
        room_id: Option<Uuid>,
        capacity: i32,
        committee_type: String,
    ) -> Result<ExamCommittee, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        self.get_session(ctx, session_id).await?;
        if capacity <= 0 {
            return Err(DomainError::Validation(
                "Committee capacity must be greater than 0".into(),
            ));
        }
        let existing = self.committee_repo.find_by_session(session_id).await?;
        let now = Utc::now();
        let committee = ExamCommittee {
            id: Uuid::new_v4(),
            org_id: ctx.tenant_id,
            exam_session_id: session_id,
            room_id,
            code: code.trim().to_owned(),
            name: name.trim().to_owned(),
            name_ar: name_ar
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            location,
            capacity,
            committee_type,
            rule_group: None,
            sort_order: existing.len() as i32 + 1,
            notes: None,
            created_at: now,
            updated_at: now,
        };
        self.committee_repo.save(ctx, &committee).await?;
        Ok(committee)
    }

    pub async fn list_committees(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<Vec<ExamCommittee>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberRead)
            .await?;
        self.get_session(ctx, session_id).await?;
        self.committee_repo.find_by_session(session_id).await
    }

    pub async fn delete_committee(
        &self,
        ctx: &RequestContext,
        committee_id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        let committee = self
            .committee_repo
            .find_by_id(committee_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Committee not found".into()))?;
        if committee.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Committee not found".into()));
        }
        self.committee_repo.delete(ctx, &committee).await
    }

    async fn resolve_committees_for_distribution(
        &self,
        ctx: &RequestContext,
        session: &ExamSession,
    ) -> Result<(Vec<ExamCommittee>, Vec<ExamCommittee>), DomainError> {
        let existing = self.committee_repo.find_by_session(session.id).await?;
        if !existing.is_empty() {
            return Ok((existing, Vec::new()));
        }
        let mut halls: Vec<_> = self
            .room_repo
            .find_by_org(ctx.tenant_id)
            .await?
            .into_iter()
            .filter(|r| r.is_exam_hall)
            .collect();
        halls.sort_by(|a, b| a.name.cmp(&b.name));
        if halls.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }
        let now = Utc::now();
        let created: Vec<ExamCommittee> = halls
            .into_iter()
            .enumerate()
            .map(|(idx, hall)| {
                let num = (idx + 1) as i32;
                ExamCommittee {
                    id: Uuid::new_v4(),
                    org_id: session.org_id,
                    exam_session_id: session.id,
                    room_id: Some(hall.id),
                    code: num.to_string(),
                    name: hall.name.clone(),
                    name_ar: hall.name_ar.clone().or_else(|| Some(hall.name)),
                    location: None,
                    capacity: hall.capacity.max(1),
                    committee_type: "independent".to_string(),
                    rule_group: None,
                    sort_order: num,
                    notes: None,
                    created_at: now,
                    updated_at: now,
                }
            })
            .collect();
        Ok((created.clone(), created))
    }

    pub async fn preview_committee_distribution(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        config: &CommitteeDistributionConfig,
    ) -> Result<CommitteeDistributionPreview, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberRead)
            .await?;
        let session = self.get_session(ctx, session_id).await?;
        let candidates = self.resolve_candidates(ctx, &session).await?;
        let (committees, _) = self
            .resolve_committees_for_distribution(ctx, &session)
            .await?;
        let existing_assignments = self
            .committee_assignment_repo
            .find_by_session(session_id)
            .await?;
        let (preview, _, _) = compute_committee_distribution(
            &session,
            &candidates,
            &committees,
            &existing_assignments,
            config,
        );
        Ok(preview)
    }

    pub async fn distribute_committees(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        config: &CommitteeDistributionConfig,
    ) -> Result<CommitteeDistributionPreview, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        let session = self.get_session(ctx, session_id).await?;
        let candidates = self.resolve_candidates(ctx, &session).await?;
        let (existing_committees, hall_committees) = self
            .resolve_committees_for_distribution(ctx, &session)
            .await?;
        let existing_assignments = self
            .committee_assignment_repo
            .find_by_session(session_id)
            .await?;

        let (preview, mut new_committees, new_assignments) = compute_committee_distribution(
            &session,
            &candidates,
            &existing_committees,
            &existing_assignments,
            config,
        );
        if !hall_committees.is_empty() && new_committees.is_empty() {
            new_committees = hall_committees;
        }

        for committee in &new_committees {
            self.committee_repo.save(ctx, committee).await?;
        }
        self.committee_assignment_repo
            .replace_session_assignments(ctx, session_id, config.exam_schedule_id, &new_assignments)
            .await?;

        if config.exam_schedule_id.is_none() && !new_assignments.is_empty() {
            let mut seatings = self.seating_number_repo.find_by_session(session_id).await?;
            if !seatings.is_empty() {
                let all_committees = self.committee_repo.find_by_session(session_id).await?;
                let comm_room_map: HashMap<Uuid, Option<Uuid>> =
                    all_committees.iter().map(|c| (c.id, c.room_id)).collect();
                let assign_map: HashMap<Uuid, (Uuid, Option<Uuid>)> = new_assignments
                    .iter()
                    .map(|a| {
                        (
                            a.student_id,
                            (
                                a.committee_id,
                                comm_room_map.get(&a.committee_id).copied().flatten(),
                            ),
                        )
                    })
                    .collect();
                for s in &mut seatings {
                    if let Some((cid, rid)) = assign_map.get(&s.student_id) {
                        s.committee_id = Some(*cid);
                        s.room_id = *rid;
                        s.updated_at = Utc::now();
                        self.seating_number_repo.save(ctx, s).await?;
                    }
                }
            }
        }

        Ok(preview)
    }

    // ------------------------------------------------------------------------
    // 7. Exam Attendance, Custody, Blind Grading & Reconciliation / Approval
    // ------------------------------------------------------------------------

    pub async fn record_attendance_bulk(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        schedule_id: Uuid,
        entries: Vec<(Uuid, Option<Uuid>, String, Option<String>)>,
    ) -> Result<Vec<Attendance>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::AttendanceWrite)
            .await?;
        self.get_session(ctx, session_id).await?;
        let schedule = self
            .exam_schedule_repo
            .find_by_id(schedule_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam schedule not found".into()))?;
        let now = Utc::now();
        let actor_id = match ctx.actor {
            orbis_domain::iam::actor::Actor::User(id) => Some(id),
            _ => None,
        };
        let mut records = Vec::with_capacity(entries.len());
        for (student_id, committee_id, status, notes) in entries {
            if !["present", "absent", "excused", "deprived"].contains(&status.as_str()) {
                return Err(DomainError::Validation(format!(
                    "Invalid attendance status: {status}"
                )));
            }
            records.push(Attendance {
                id: Uuid::new_v4(),
                student_id,
                section_id: schedule.section_id,
                section_subject_id: schedule.section_subject_id,
                scheduled_lesson_id: None,
                exam_session_id: Some(session_id),
                exam_schedule_id: Some(schedule_id),
                committee_id,
                attendance_date: schedule.exam_date,
                status,
                notes,
                marked_by: actor_id,
                created_at: now,
                updated_at: now,
            });
        }
        self.attendance_repo.save_batch(&records, ctx).await?;
        self.attendance_repo
            .find_by_exam_schedule(ctx.tenant_id, schedule_id)
            .await
    }

    pub async fn record_custody_log(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        schedule_id: Uuid,
        committee_id: Option<Uuid>,
        event_type: String,
        envelope_code: Option<String>,
        seal_number: Option<String>,
        paper_count: i32,
        absent_count: i32,
        notes: Option<String>,
    ) -> Result<ExamCustodyLog, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamScheduleWrite)
            .await?;
        self.get_session(ctx, session_id).await?;
        if ![
            "envelope_open",
            "envelope_close",
            "control_receive",
            "grading_handover",
        ]
        .contains(&event_type.as_str())
        {
            return Err(DomainError::Validation("Invalid custody event type".into()));
        }
        let now = Utc::now();
        let log = ExamCustodyLog {
            id: Uuid::new_v4(),
            org_id: ctx.tenant_id,
            exam_session_id: session_id,
            exam_schedule_id: schedule_id,
            committee_id,
            event_type,
            envelope_code,
            seal_number,
            paper_count,
            absent_count,
            recorded_by: match ctx.actor {
                orbis_domain::iam::actor::Actor::User(id) => Some(id),
                _ => None,
            },
            verified_by: None,
            notes,
            occurred_at: now,
            created_at: now,
            updated_at: now,
        };
        self.custody_repo.save(ctx, &log).await?;
        Ok(log)
    }

    /// Resolves a secret number to `(student_id, secret_number_id, section_subject_id, period_id)`
    /// supporting BOTH per-schedule secret numbers AND session-wide secret numbers.
    pub async fn resolve_secret_grade_target(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        secret_number: &str,
    ) -> Result<(Uuid, Uuid, Option<Uuid>, Uuid), DomainError> {
        let schedule = self
            .exam_schedule_repo
            .find_by_id(schedule_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam schedule not found".into()))?;
        let session = self.get_session(ctx, schedule.exam_session_id).await?;

        let secret = if let Some(found) = self
            .secret_number_repo
            .find_by_schedule_and_secret_number(schedule_id, secret_number)
            .await?
        {
            found
        } else if let Some(found) = self
            .secret_number_repo
            .find_by_session_and_secret_number(session.id, secret_number)
            .await?
        {
            found
        } else {
            return Err(DomainError::NotFound(format!(
                "Secret number '{secret_number}' not found in this exam schedule or session"
            )));
        };

        Ok((
            secret.student_id,
            secret.id,
            schedule.section_subject_id,
            session.period_id,
        ))
    }

    pub async fn list_anonymous_secret_candidates(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
    ) -> Result<(Uuid, Uuid, Vec<(String, Uuid)>), DomainError> {
        let schedule = self
            .exam_schedule_repo
            .find_by_id(schedule_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam schedule not found".into()))?;
        let session = self.get_session(ctx, schedule.exam_session_id).await?;
        let section_subject_id = schedule
            .section_subject_id
            .ok_or_else(|| DomainError::Validation("Schedule has no section_subject_id".into()))?;
        let mut secrets = self
            .secret_number_repo
            .find_by_schedule(schedule_id)
            .await?;
        if secrets.is_empty() {
            secrets = self
                .secret_number_repo
                .find_by_session(session.id)
                .await?
                .into_iter()
                .filter(|s| s.exam_schedule_id.is_none())
                .collect();
        }
        secrets.sort_by(|a, b| a.secret_number.cmp(&b.secret_number));
        let pairs = secrets
            .into_iter()
            .map(|s| (s.secret_number, s.student_id))
            .collect();
        Ok((session.period_id, section_subject_id, pairs))
    }

    pub async fn resolve_secret_grade_targets(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        secret_numbers: &[String],
    ) -> Result<Vec<(Uuid, Uuid, Uuid)>, DomainError> {
        let mut results = Vec::with_capacity(secret_numbers.len());
        for num in secret_numbers {
            let (student_id, _, section_subject_id, period_id) = self
                .resolve_secret_grade_target(ctx, schedule_id, num)
                .await?;
            let ss_id = section_subject_id.ok_or_else(|| {
                DomainError::Validation("Schedule has no section_subject_id".into())
            })?;
            results.push((period_id, student_id, ss_id));
        }
        Ok(results)
    }

    pub async fn preview_secret_grade_targets(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        secret_numbers: &[String],
    ) -> Result<(Uuid, Uuid, Vec<Result<Uuid, String>>), DomainError> {
        let schedule = self
            .exam_schedule_repo
            .find_by_id(schedule_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam schedule not found".into()))?;
        let session = self.get_session(ctx, schedule.exam_session_id).await?;
        let ss_id = schedule
            .section_subject_id
            .ok_or_else(|| DomainError::Validation("Schedule has no section_subject_id".into()))?;
        let mut resolved = Vec::with_capacity(secret_numbers.len());
        for num in secret_numbers {
            match self
                .resolve_secret_grade_target(ctx, schedule_id, num)
                .await
            {
                Ok((student_id, _, _, _)) => resolved.push(Ok(student_id)),
                Err(e) => resolved.push(Err(e.to_string())),
            }
        }
        Ok((session.period_id, ss_id, resolved))
    }

    // ------------------------------------------------------------------------
    // Proctors
    // ------------------------------------------------------------------------

    pub async fn assign_proctor(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        room_id: Uuid,
        teacher_id: Uuid,
        is_chief: bool,
    ) -> Result<orbis_domain::entities::exam_proctor::ExamProctor, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProctorAssign)
            .await?;
        let schedule = self
            .exam_schedule_repo
            .find_by_id(schedule_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam schedule not found".into()))?;
        self.get_session(ctx, schedule.exam_session_id).await?;
        let now = Utc::now();
        let proctor = orbis_domain::entities::exam_proctor::ExamProctor {
            id: Uuid::new_v4(),
            exam_schedule_id: schedule_id,
            room_id,
            teacher_id,
            is_chief,
            created_at: now,
            updated_at: now,
        };
        self.exam_proctor_repo.save(ctx, &proctor).await?;
        Ok(proctor)
    }

    pub async fn list_proctors(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::exam_proctor::ExamProctor>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProctorRead)
            .await?;
        self.exam_proctor_repo.find_by_schedule(schedule_id).await
    }

    pub async fn delete_proctor(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProctorAssign)
            .await?;
        let proctor = self
            .exam_proctor_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Proctor assignment not found".into()))?;
        self.exam_proctor_repo.delete(ctx, &proctor).await
    }

    pub async fn get_reconciliation_summary(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<ReconciliationSummary, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamSessionRead)
            .await?;
        let session = self.get_session(ctx, session_id).await?;
        let schedules = self.exam_schedule_repo.find_by_session(session_id).await?;
        let candidates = self.resolve_candidates(ctx, &session).await?;
        let attendance = self
            .attendance_repo
            .find_by_exam_session(ctx.tenant_id, session_id)
            .await?;
        let custody = self.custody_repo.find_by_session(session_id).await?;

        let mut schedule_summaries = Vec::new();
        let mut session_discrepancies = Vec::new();

        for sch in &schedules {
            let sch_att: Vec<&Attendance> = attendance
                .iter()
                .filter(|a| a.exam_schedule_id == Some(sch.id))
                .collect();
            let present_count = sch_att.iter().filter(|a| a.status == "present").count();
            let absent_count = sch_att.iter().filter(|a| a.status == "absent").count();
            let excused_count = sch_att.iter().filter(|a| a.status == "excused").count();
            let deprived_count = sch_att.iter().filter(|a| a.status == "deprived").count();

            let custody_paper_count: i32 = custody
                .iter()
                .filter(|c| c.exam_schedule_id == sch.id && c.event_type == "envelope_close")
                .map(|c| c.paper_count)
                .sum();

            let grades: Vec<Grade> = if let Some(ss_id) = sch.section_subject_id {
                self.grade_repo
                    .find_by_org_and_section_subject(ctx.tenant_id, ss_id)
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|g| g.period_id == session.period_id)
                    .collect()
            } else {
                Vec::new()
            };
            let passing = sch.passing_score.unwrap_or(50.0);
            let graded_count = grades.len();
            let passed_count = grades
                .iter()
                .filter(|g| {
                    !g.is_absent
                        && !g.is_deprived
                        && g.score.to_string().parse::<f64>().unwrap_or(0.0) >= passing
                })
                .count();
            let failed_count = graded_count.saturating_sub(passed_count);

            let mut discrepancies = Vec::new();
            if custody_paper_count > 0 && graded_count as i32 != custody_paper_count {
                discrepancies.push(format!(
                    "Graded count ({graded_count}) does not match closed envelope paper count ({custody_paper_count})"
                ));
            }
            if present_count > 0 && graded_count < present_count {
                discrepancies.push(format!(
                    "Missing grades: {present_count} present students but only {graded_count} graded"
                ));
            }
            if !discrepancies.is_empty() {
                session_discrepancies.extend(discrepancies.clone());
            }

            schedule_summaries.push(ReconciliationScheduleSummary {
                exam_schedule_id: sch.id,
                exam_date: sch.exam_date,
                total_candidates: candidates.len(),
                present_count,
                absent_count,
                excused_count,
                deprived_count,
                custody_paper_count,
                graded_count,
                passed_count,
                failed_count,
                discrepancies,
            });
        }

        let is_approved = session.grades_approved_at.is_some();

        Ok(ReconciliationSummary {
            exam_session_id: session_id,
            status: session.status,
            is_approved,
            total_schedules: schedules.len(),
            schedules: schedule_summaries,
            discrepancies: session_discrepancies,
        })
    }

    pub async fn approve_session_grades(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        _discrepancy_notes: Option<String>,
    ) -> Result<ExamSession, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GradeApprove)
            .await?;
        let mut session = self.get_session(ctx, session_id).await?;
        let _summary = self.get_reconciliation_summary(ctx, session_id).await?;
        let now = Utc::now();
        let actor_id = match ctx.actor {
            orbis_domain::iam::actor::Actor::User(id) => Some(id),
            _ => None,
        };
        session.grades_approved_at = Some(now);
        session.grades_approved_by = actor_id;
        session.updated_at = now;
        self.exam_session_repo.save(ctx, &session).await?;
        Ok(session)
    }
}

// ============================================================================
// Pure Control Algorithms (Unit-Testable)
// ============================================================================

fn validate_session_type(session_type: &str) -> Result<(), DomainError> {
    if ![
        "final",
        "midterm",
        "quiz",
        "practical",
        "re_sit",
        "supplementary",
        "oral",
        "placement",
        "certification",
    ]
    .contains(&session_type)
    {
        return Err(DomainError::Validation(format!(
            "Invalid exam session type: {session_type}"
        )));
    }
    Ok(())
}

fn validate_status_transition(session: &ExamSession, next: &str) -> Result<(), DomainError> {
    let valid = matches!(
        (session.status.as_str(), next),
        ("draft", "scheduled" | "active")
            | ("scheduled", "draft" | "active")
            | ("active", "grading" | "completed")
            | ("grading", "active" | "completed")
            | ("completed", "archived" | "grading")
            | ("archived", "completed")
    ) || session.status == next;
    if !valid {
        return Err(DomainError::Conflict(format!(
            "Invalid exam session transition from '{}' to '{}'",
            session.status, next
        )));
    }
    if next == "completed"
        && session.control_policy.require_grade_approval
        && session.grades_approved_at.is_none()
    {
        return Err(DomainError::Conflict(
            "Grades must be approved by an authorized approver before completing this session"
                .into(),
        ));
    }
    Ok(())
}

fn collect_period_chain(periods: &[AcademicPeriod], period_id: Uuid) -> Vec<Uuid> {
    let map: HashMap<Uuid, &AcademicPeriod> = periods.iter().map(|p| (p.id, p)).collect();
    let mut chain = Vec::new();
    let mut current = Some(period_id);
    let mut visited = HashSet::new();
    while let Some(id) = current {
        if !visited.insert(id) {
            break;
        }
        chain.push(id);
        current = map.get(&id).and_then(|p| p.parent_id);
    }
    chain
}

fn filter_candidates<'a>(
    candidates: &'a [CandidateRecord],
    policy: &ControlPolicy,
    include_sections: &[Uuid],
    exclude_sections: &[Uuid],
    include_levels: &[String],
    exclude_levels: &[String],
    exclude_deprived: bool,
) -> (Vec<&'a CandidateRecord>, usize) {
    let inc_sec: HashSet<Uuid> = include_sections.iter().copied().collect();
    let mut exc_sec: HashSet<Uuid> = exclude_sections.iter().copied().collect();
    exc_sec.extend(policy.excluded_section_ids.iter().copied());
    let inc_lvl: HashSet<String> = include_levels
        .iter()
        .map(|s| s.trim().to_lowercase())
        .collect();
    let exc_lvl: HashSet<String> = exclude_levels
        .iter()
        .map(|s| s.trim().to_lowercase())
        .collect();

    let mut included = Vec::new();
    let mut excluded_count = 0usize;
    for c in candidates {
        if exclude_deprived && c.is_deprived {
            excluded_count += 1;
            continue;
        }
        if let Some(sid) = c.enrollment.section_id {
            if exc_sec.contains(&sid) || (!inc_sec.is_empty() && !inc_sec.contains(&sid)) {
                excluded_count += 1;
                continue;
            }
        } else if !inc_sec.is_empty() {
            excluded_count += 1;
            continue;
        }
        let lvl = c.level_label.trim().to_lowercase();
        if exc_lvl.contains(&lvl) || (!inc_lvl.is_empty() && !inc_lvl.contains(&lvl)) {
            excluded_count += 1;
            continue;
        }
        included.push(c);
    }
    (included, excluded_count)
}

fn grade_rank(level_label: &str, section_name: &str) -> i32 {
    let combined = format!(
        "{} {}",
        normalize_arabic(level_label),
        normalize_arabic(section_name)
    );
    if combined.contains("روضه") || combined.contains("تمهيدي") || combined.contains("kg")
    {
        return 0;
    }
    let digits: String = level_label.chars().filter(|c| c.is_ascii_digit()).collect();
    if let Ok(n) = digits.parse::<i32>() {
        return n;
    }
    let ordinals: &[(&str, i32)] = &[
        ("الثاني عشر", 12),
        ("الحادي عشر", 11),
        ("العاشر", 10),
        ("التاسع", 9),
        ("الثامن", 8),
        ("السابع", 7),
        ("السادس", 6),
        ("الخامس", 5),
        ("الرابع", 4),
        ("الثالث", 3),
        ("الثاني", 2),
        ("الاول", 1),
    ];
    for &(kw, rank) in ordinals {
        if combined.contains(kw) {
            return rank;
        }
    }
    999
}

fn sort_candidates(
    candidates: &mut [&CandidateRecord],
    ordering: &str,
    sort_settings: &StudentSortSettings,
) {
    candidates.sort_by(|a, b| {
        let group_cmp = grade_rank(&a.level_label, &a.section_name)
            .cmp(&grade_rank(&b.level_label, &b.section_name))
            .then_with(|| compare_natural_student_number(&a.level_label, &b.level_label))
            .then_with(|| {
                normalize_arabic(&a.section_name).cmp(&normalize_arabic(&b.section_name))
            });
        let inner_cmp = match ordering {
            "alphabetical_en" => a
                .display_name_en
                .to_lowercase()
                .cmp(&b.display_name_en.to_lowercase())
                .then_with(|| {
                    compare_natural_student_number(
                        &a.student.student_number,
                        &b.student.student_number,
                    )
                }),
            "student_code" => {
                compare_natural_student_number(&a.student.student_number, &b.student.student_number)
            }
            _ => compare_student_and_person(
                &a.student,
                a.person.as_ref(),
                Some(&a.section_name),
                &b.student,
                b.person.as_ref(),
                Some(&b.section_name),
                sort_settings,
            ),
        };
        group_cmp.then(inner_cmp)
    });
}

pub fn compute_seating_plan(
    session: &ExamSession,
    candidates: &[CandidateRecord],
    existing: &[SeatingNumber],
    config: &SeatingGenerationConfig,
) -> SeatingPreviewResponse {
    compute_seating_plan_with_sort(
        session,
        candidates,
        existing,
        config,
        &StudentSortSettings::default(),
    )
}

pub fn compute_seating_plan_with_sort(
    session: &ExamSession,
    candidates: &[CandidateRecord],
    existing: &[SeatingNumber],
    config: &SeatingGenerationConfig,
    sort_settings: &StudentSortSettings,
) -> SeatingPreviewResponse {
    let (mut filtered, excluded_count) = filter_candidates(
        candidates,
        &session.control_policy,
        &config.include_section_ids,
        &config.exclude_section_ids,
        &config.include_levels,
        &config.exclude_levels,
        config.exclude_deprived,
    );
    sort_candidates(&mut filtered, &config.ordering, sort_settings);

    let existing_by_student: HashMap<Uuid, &SeatingNumber> =
        existing.iter().map(|s| (s.student_id, s)).collect();
    let mut used_numbers: HashSet<String> = if config.conflict_mode == "regenerate_all" {
        HashSet::new()
    } else {
        existing
            .iter()
            .map(|s| s.seating_number.trim().to_owned())
            .collect()
    };

    let prefix = config.prefix.as_deref().unwrap_or("").trim();
    let suffix = config.suffix.as_deref().unwrap_or("").trim();
    let mut global_counter = config.start_number;
    let mut grade_counters: HashMap<String, u32> = HashMap::new();
    let mut next_grade_base = config.start_number;

    let mut items = Vec::with_capacity(filtered.len());
    let mut already_assigned = 0usize;
    let mut to_assign = 0usize;

    for (idx, c) in filtered.iter().enumerate() {
        if config.conflict_mode != "regenerate_all" {
            if let Some(ex) = existing_by_student.get(&c.student.id) {
                already_assigned += 1;
                items.push(SeatingPreviewItem {
                    student_id: c.student.id,
                    student_number: c.student.student_number.clone(),
                    student_name: c.display_name_en.clone(),
                    student_name_ar: Some(c.display_name_ar.clone()),
                    section_id: c.enrollment.section_id,
                    section_name: Some(c.section_name.clone()),
                    level: Some(c.level_label.clone()),
                    seating_number: ex.seating_number.clone(),
                    sort_order: idx as i32 + 1,
                    status: "existing".to_string(),
                });
                continue;
            }
        }

        let num_val = if config.numbering_mode == "per_grade_sequential" {
            let lvl = c.level_label.clone();
            let counter = grade_counters.entry(lvl.clone()).or_insert_with(|| {
                let custom = config.grade_start_numbers.get(&lvl).copied();
                let start = custom.unwrap_or(next_grade_base);
                next_grade_base = next_grade_base.saturating_add(config.grade_step.max(1));
                start
            });
            loop {
                let formatted = format_number_token(prefix, *counter, config.pad_length, suffix);
                *counter += 1;
                if used_numbers.insert(formatted.clone()) {
                    break formatted;
                }
            }
        } else {
            loop {
                let formatted =
                    format_number_token(prefix, global_counter, config.pad_length, suffix);
                global_counter += 1;
                if used_numbers.insert(formatted.clone()) {
                    break formatted;
                }
            }
        };

        to_assign += 1;
        items.push(SeatingPreviewItem {
            student_id: c.student.id,
            student_number: c.student.student_number.clone(),
            student_name: c.display_name_en.clone(),
            student_name_ar: Some(c.display_name_ar.clone()),
            section_id: c.enrollment.section_id,
            section_name: Some(c.section_name.clone()),
            level: Some(c.level_label.clone()),
            seating_number: num_val,
            sort_order: idx as i32 + 1,
            status: "new".to_string(),
        });
    }

    let mut warnings = Vec::new();
    if session.seating_locked {
        warnings.push("Seating numbers are currently locked for this session.".to_string());
    }
    if filtered.is_empty() {
        warnings.push("No eligible students matched the selected filters.".to_string());
    }

    SeatingPreviewResponse {
        total_candidates: filtered.len(),
        already_assigned,
        to_assign,
        excluded_count,
        warnings,
        items,
    }
}

pub fn compute_secret_plan(
    session: &ExamSession,
    candidates: &[CandidateRecord],
    existing: &[SecretNumber],
    config: &SecretGenerationConfig,
) -> Result<SecretPreviewResponse, DomainError> {
    compute_secret_plan_with_sort(
        session,
        candidates,
        existing,
        config,
        &StudentSortSettings::default(),
    )
}

pub fn compute_secret_plan_with_sort(
    session: &ExamSession,
    candidates: &[CandidateRecord],
    existing: &[SecretNumber],
    config: &SecretGenerationConfig,
    sort_settings: &StudentSortSettings,
) -> Result<SecretPreviewResponse, DomainError> {
    if config.length > 16 || (config.generation_mode != "sequential" && config.length == 0) {
        return Err(DomainError::Validation(
            "Secret number length must be between 1 and 16".into(),
        ));
    }
    let (mut filtered, excluded_count) = filter_candidates(
        candidates,
        &session.control_policy,
        &config.include_section_ids,
        &config.exclude_section_ids,
        &config.include_levels,
        &config.exclude_levels,
        config.exclude_deprived,
    );
    sort_candidates(&mut filtered, "system_policy", sort_settings);

    let existing_by_student: HashMap<Uuid, &SecretNumber> =
        existing.iter().map(|s| (s.student_id, s)).collect();
    let mut used_secrets: HashSet<String> = if config.conflict_mode == "regenerate_all" {
        HashSet::new()
    } else {
        existing
            .iter()
            .map(|s| s.secret_number.trim().to_owned())
            .collect()
    };

    let prefix = config.prefix.as_deref().unwrap_or("").trim();
    let suffix = config.suffix.as_deref().unwrap_or("").trim();

    let need_count = filtered
        .iter()
        .filter(|c| {
            config.conflict_mode == "regenerate_all"
                || !existing_by_student.contains_key(&c.student.id)
        })
        .count();

    let mut generated_pool = Vec::with_capacity(need_count);
    if config.generation_mode == "sequential" {
        let mut cursor = config.start_number;
        while generated_pool.len() < need_count {
            let token = if config.length == 0 {
                format!("{prefix}{cursor}{suffix}")
            } else {
                format!("{prefix}{:0width$}{suffix}", cursor, width = config.length)
            };
            cursor = cursor.saturating_add(config.step.max(1));
            if used_secrets.insert(token.clone()) {
                generated_pool.push(token);
            }
        }
        if config.shuffle_sequential {
            fisher_yates_shuffle(&mut generated_pool);
        }
    } else {
        let alphabet: &[u8] = match config.format.as_str() {
            "alphabetic" => {
                if config.exclude_ambiguous_chars {
                    b"ABCDEFGHJKLMNPQRSTUVWXYZ"
                } else {
                    b"ABCDEFGHIJKLMNOPQRSTUVWXYZ"
                }
            }
            "alphanumeric" => {
                if config.exclude_ambiguous_chars {
                    b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ"
                } else {
                    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
                }
            }
            _ => b"0123456789",
        };
        let mut attempts = 0usize;
        let max_attempts = need_count.saturating_mul(200).max(1000);
        while generated_pool.len() < need_count {
            attempts += 1;
            if attempts > max_attempts {
                return Err(DomainError::Conflict(
                    "Unable to generate enough unique secret numbers with the specified length"
                        .into(),
                ));
            }
            let mut body = String::with_capacity(config.length);
            for i in 0..config.length {
                let idx = if config.format == "numeric" && i == 0 && config.length > 1 {
                    1 + csprng_index(alphabet.len() - 1)
                } else {
                    csprng_index(alphabet.len())
                };
                body.push(alphabet[idx] as char);
            }
            let token = format!("{prefix}{body}{suffix}");
            if used_secrets.insert(token.clone()) {
                generated_pool.push(token);
            }
        }
    }

    let mut pool_iter = generated_pool.into_iter();
    let mut items = Vec::with_capacity(filtered.len());
    let mut already_assigned = 0usize;
    let mut to_assign = 0usize;

    for c in &filtered {
        if config.conflict_mode != "regenerate_all" {
            if let Some(ex) = existing_by_student.get(&c.student.id) {
                already_assigned += 1;
                items.push(SecretPreviewItem {
                    student_id: c.student.id,
                    student_number: c.student.student_number.clone(),
                    student_name: c.display_name_en.clone(),
                    student_name_ar: Some(c.display_name_ar.clone()),
                    section_name: Some(c.section_name.clone()),
                    level: Some(c.level_label.clone()),
                    secret_number: ex.secret_number.clone(),
                    status: "existing".to_string(),
                });
                continue;
            }
        }
        let secret = pool_iter.next().unwrap_or_default();
        to_assign += 1;
        items.push(SecretPreviewItem {
            student_id: c.student.id,
            student_number: c.student.student_number.clone(),
            student_name: c.display_name_en.clone(),
            student_name_ar: Some(c.display_name_ar.clone()),
            section_name: Some(c.section_name.clone()),
            level: Some(c.level_label.clone()),
            secret_number: secret,
            status: "new".to_string(),
        });
    }

    let mut warnings = Vec::new();
    if session.secrets_locked {
        warnings.push("Secret numbers are currently locked for this session.".to_string());
    }

    Ok(SecretPreviewResponse {
        scope: config.scope.clone(),
        total_candidates: filtered.len(),
        already_assigned,
        to_assign,
        excluded_count,
        warnings,
        items,
    })
}

pub fn compute_committee_distribution(
    session: &ExamSession,
    candidates: &[CandidateRecord],
    existing_committees: &[ExamCommittee],
    existing_assignments: &[ExamCommitteeAssignment],
    config: &CommitteeDistributionConfig,
) -> (
    CommitteeDistributionPreview,
    Vec<ExamCommittee>,
    Vec<ExamCommitteeAssignment>,
) {
    let now = Utc::now();
    let (filtered, _) = filter_candidates(
        candidates,
        &session.control_policy,
        &[],
        &config.exclude_section_ids,
        &[],
        &config.exclude_levels,
        true,
    );

    let pinned: Vec<&ExamCommitteeAssignment> = existing_assignments
        .iter()
        .filter(|a| a.is_pinned && a.exam_schedule_id == config.exam_schedule_id)
        .collect();
    let pinned_students: HashSet<Uuid> = pinned.iter().map(|a| a.student_id).collect();
    let mut unassigned_pool: Vec<&CandidateRecord> = filtered
        .into_iter()
        .filter(|c| !pinned_students.contains(&c.student.id))
        .collect();
    sort_candidates(
        &mut unassigned_pool,
        "system_policy",
        &StudentSortSettings::default(),
    );

    let mut new_committees: Vec<ExamCommittee> = Vec::new();
    let mut new_assignments: Vec<ExamCommitteeAssignment> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut next_num = config
        .start_committee_number
        .max(existing_committees.len() as i32 + 1);

    let rules = if config.rules.is_empty() {
        vec![CommitteeDistributionRule {
            name: "Default".to_string(),
            mode: "independent_per_grade".to_string(),
            levels: Vec::new(),
            section_ids: Vec::new(),
            max_capacity: 30,
            max_groups_per_committee: 2,
            strategy: "balanced_columns".to_string(),
        }]
    } else {
        config.rules.clone()
    };

    let mut used_student_ids: HashSet<Uuid> = pinned_students;
    let mut committee_summaries: Vec<CommitteePreviewSummary> = Vec::new();

    if !existing_committees.is_empty() {
        let mut sorted_committees = existing_committees.to_vec();
        sorted_committees.sort_by(|a, b| a.sort_order.cmp(&b.sort_order).then(a.code.cmp(&b.code)));
        let mut used_committee_ids: HashSet<Uuid> = HashSet::new();

        // 1. Assign independent rules first: each matched grade/section gets one whole committee without splitting.
        for rule in &rules {
            if rule.mode == "mixed_groups" {
                continue;
            }
            let lvl_set: HashSet<String> = rule
                .levels
                .iter()
                .map(|s| s.trim().to_lowercase())
                .collect();
            let sec_set: HashSet<Uuid> = rule.section_ids.iter().copied().collect();
            if lvl_set.is_empty() && sec_set.is_empty() {
                continue;
            }

            let mut groups: BTreeMap<String, Vec<&CandidateRecord>> = BTreeMap::new();
            for c in &unassigned_pool {
                if used_student_ids.contains(&c.student.id) {
                    continue;
                }
                let lvl_ok =
                    !lvl_set.is_empty() && lvl_set.contains(&c.level_label.trim().to_lowercase());
                let sec_ok = !sec_set.is_empty()
                    && c.enrollment
                        .section_id
                        .is_some_and(|sid| sec_set.contains(&sid));
                if !(lvl_ok || sec_ok) {
                    continue;
                }
                let key = if rule.mode == "independent_per_section" {
                    c.section_name.clone()
                } else {
                    c.level_label.clone()
                };
                groups.entry(key).or_default().push(c);
            }

            for (group_label, group_students) in groups {
                let Some(committee) = sorted_committees
                    .iter()
                    .find(|c| !used_committee_ids.contains(&c.id))
                else {
                    warnings.push(format!(
                        "لا توجد لجان متبقية لتخصيص لجنة مستقلة لـ {group_label} ({} طالب).",
                        group_students.len()
                    ));
                    continue;
                };
                used_committee_ids.insert(committee.id);
                let pinned_in_comm = pinned
                    .iter()
                    .filter(|a| a.committee_id == committee.id)
                    .count();
                for (idx, c) in group_students.iter().enumerate() {
                    used_student_ids.insert(c.student.id);
                    new_assignments.push(ExamCommitteeAssignment {
                        id: Uuid::new_v4(),
                        org_id: session.org_id,
                        exam_session_id: session.id,
                        committee_id: committee.id,
                        exam_schedule_id: config.exam_schedule_id,
                        student_id: c.student.id,
                        grade_level_id: None,
                        section_id: c.enrollment.section_id,
                        subgroup_label: Some(group_label.clone()),
                        seat_position: (pinned_in_comm + idx + 1) as i32,
                        is_pinned: false,
                        created_at: now,
                        updated_at: now,
                    });
                }
                committee_summaries.push(CommitteePreviewSummary {
                    committee_code: committee.code.clone(),
                    committee_name: committee.name.clone(),
                    committee_name_ar: committee.name_ar.clone(),
                    committee_type: "independent".to_string(),
                    capacity: committee.capacity,
                    assigned_count: pinned_in_comm + group_students.len(),
                    subgroups: vec![CommitteeSubgroupCount {
                        label: group_label,
                        count: group_students.len(),
                    }],
                });
            }
        }

        // 2. Distribute remaining students matching mixed rules (or all remaining if no explicit rule targets exist).
        let has_explicit_targets = rules
            .iter()
            .any(|r| !r.levels.is_empty() || !r.section_ids.is_empty());
        let mixed_rules: Vec<&CommitteeDistributionRule> =
            rules.iter().filter(|r| r.mode == "mixed_groups").collect();
        let remaining_pool: Vec<&CandidateRecord> = unassigned_pool
            .iter()
            .copied()
            .filter(|c| !used_student_ids.contains(&c.student.id))
            .filter(|c| {
                if !has_explicit_targets {
                    return true;
                }
                mixed_rules.iter().any(|rule| {
                    if rule.levels.is_empty() && rule.section_ids.is_empty() {
                        return true;
                    }
                    let lvl_ok = !rule.levels.is_empty()
                        && rule
                            .levels
                            .iter()
                            .any(|l| l.trim().eq_ignore_ascii_case(c.level_label.trim()));
                    let sec_ok = !rule.section_ids.is_empty()
                        && c.enrollment
                            .section_id
                            .is_some_and(|sid| rule.section_ids.contains(&sid));
                    lvl_ok || sec_ok
                })
            })
            .collect();
        let remaining_committees_list: Vec<&ExamCommittee> = sorted_committees
            .iter()
            .filter(|c| !used_committee_ids.contains(&c.id))
            .collect();

        let total_capacity: usize = remaining_committees_list
            .iter()
            .map(|c| c.capacity.max(1) as usize)
            .sum();
        let pool_len = remaining_pool.len();
        let committee_count = remaining_committees_list.len().max(1);
        let recommended_per_committee = pool_len.div_ceil(committee_count);

        if pool_len > total_capacity && !config.allow_capacity_override {
            warnings.push(format!(
                "السعة الإجمالية للجان المتبقية ({total_capacity} مقعداً في {committee_count} لجنة) أقل من عدد الطلاب المتبقين ({pool_len} طالباً) — يلزم تقريباً {recommended_per_committee} مقعداً لكل لجنة أو تفعيل تجاوز السعة."
            ));
        }

        let mut remaining_students = pool_len;
        let mut remaining_committees = remaining_committees_list.len();
        let mut committee_slots: Vec<(&ExamCommittee, usize, usize)> =
            Vec::with_capacity(remaining_committees_list.len());
        let mut total_taken = 0usize;

        for committee in &remaining_committees_list {
            let cap = committee.capacity.max(1) as usize;
            let pinned_in_comm = pinned
                .iter()
                .filter(|a| a.committee_id == committee.id)
                .count();
            let available = cap.saturating_sub(pinned_in_comm);
            let fair_share = if remaining_committees > 0 {
                remaining_students.div_ceil(remaining_committees)
            } else {
                0
            };
            let take = if config.allow_capacity_override {
                fair_share.min(pool_len.saturating_sub(total_taken))
            } else {
                available
                    .min(fair_share)
                    .min(pool_len.saturating_sub(total_taken))
            };
            remaining_committees = remaining_committees.saturating_sub(1);
            remaining_students = remaining_students.saturating_sub(take);
            total_taken += take;
            committee_slots.push((committee, pinned_in_comm, take));
        }

        let max_groups = mixed_rules
            .iter()
            .map(|r| r.max_groups_per_committee)
            .filter(|&m| m > 0)
            .min()
            .unwrap_or(0);
        let allocated_slices = distribute_mixed_groups_proportionally(
            &remaining_pool,
            &committee_slots,
            total_taken,
            max_groups,
        );

        for ((committee, pinned_in_comm, _), slice) in
            committee_slots.into_iter().zip(allocated_slices)
        {
            let mut subgroup_counts_map: BTreeMap<String, usize> = BTreeMap::new();
            for (idx, c) in slice.iter().enumerate() {
                used_student_ids.insert(c.student.id);
                *subgroup_counts_map
                    .entry(c.level_label.clone())
                    .or_insert(0) += 1;
                new_assignments.push(ExamCommitteeAssignment {
                    id: Uuid::new_v4(),
                    org_id: session.org_id,
                    exam_session_id: session.id,
                    committee_id: committee.id,
                    exam_schedule_id: config.exam_schedule_id,
                    student_id: c.student.id,
                    grade_level_id: None,
                    section_id: c.enrollment.section_id,
                    subgroup_label: Some(c.level_label.clone()),
                    seat_position: (pinned_in_comm + idx + 1) as i32,
                    is_pinned: false,
                    created_at: now,
                    updated_at: now,
                });
            }

            let subgroup_counts = subgroup_counts_map
                .into_iter()
                .map(|(label, count)| CommitteeSubgroupCount { label, count })
                .collect();

            committee_summaries.push(CommitteePreviewSummary {
                committee_code: committee.code.clone(),
                committee_name: committee.name.clone(),
                committee_name_ar: committee.name_ar.clone(),
                committee_type: committee.committee_type.clone(),
                capacity: committee.capacity,
                assigned_count: pinned_in_comm + slice.len(),
                subgroups: subgroup_counts,
            });
        }
    } else {
        for rule in &rules {
            let lvl_set: HashSet<String> = rule
                .levels
                .iter()
                .map(|s| s.trim().to_lowercase())
                .collect();
            let sec_set: HashSet<Uuid> = rule.section_ids.iter().copied().collect();

            let rule_candidates: Vec<&CandidateRecord> = unassigned_pool
                .iter()
                .copied()
                .filter(|c| !used_student_ids.contains(&c.student.id))
                .filter(|c| {
                    let lvl_ok = lvl_set.is_empty()
                        || lvl_set.contains(&c.level_label.trim().to_lowercase());
                    let sec_ok = sec_set.is_empty()
                        || c.enrollment
                            .section_id
                            .is_some_and(|sid| sec_set.contains(&sid));
                    lvl_ok && sec_ok
                })
                .collect();

            if rule_candidates.is_empty() {
                continue;
            }

            // Group candidates by level or section
            let mut groups: BTreeMap<String, Vec<&CandidateRecord>> = BTreeMap::new();
            for c in &rule_candidates {
                let key = if rule.mode == "independent_per_section" {
                    c.section_name.clone()
                } else {
                    c.level_label.clone()
                };
                groups.entry(key).or_default().push(c);
            }

            let cap = rule.max_capacity.max(1) as usize;
            if rule.mode == "mixed_groups" {
                let group_keys: Vec<String> = groups.keys().cloned().collect();
                let chunk_size = rule.max_groups_per_committee.max(2);
                for key_chunk in group_keys.chunks(chunk_size) {
                    let per_group_cap = (cap / key_chunk.len()).max(1);
                    let mut indices: HashMap<String, usize> =
                        key_chunk.iter().map(|k| (k.clone(), 0usize)).collect();

                    loop {
                        let any_left = key_chunk.iter().any(|k| indices[k] < groups[k].len());
                        if !any_left {
                            break;
                        }
                        let code = next_num.to_string();
                        let committee_id = Uuid::new_v4();
                        let committee = ExamCommittee {
                            id: committee_id,
                            org_id: session.org_id,
                            exam_session_id: session.id,
                            room_id: None,
                            code: code.clone(),
                            name: format!("Committee {code}"),
                            name_ar: Some(format!("اللجنة ( {code} )")),
                            location: None,
                            capacity: cap as i32,
                            committee_type: "mixed".to_string(),
                            rule_group: Some(rule.name.clone()),
                            sort_order: next_num,
                            notes: None,
                            created_at: now,
                            updated_at: now,
                        };
                        next_num += 1;
                        new_committees.push(committee.clone());

                        let mut subgroup_counts = Vec::new();
                        let mut total_in_committee = 0usize;
                        let mut seat_pos = 1i32;

                        for k in key_chunk {
                            let start = indices[k];
                            let end = (start + per_group_cap).min(groups[k].len());
                            let slice = &groups[k][start..end];
                            indices.insert(k.clone(), end);
                            subgroup_counts.push(CommitteeSubgroupCount {
                                label: k.clone(),
                                count: slice.len(),
                            });
                            for c in slice {
                                used_student_ids.insert(c.student.id);
                                total_in_committee += 1;
                                new_assignments.push(ExamCommitteeAssignment {
                                    id: Uuid::new_v4(),
                                    org_id: session.org_id,
                                    exam_session_id: session.id,
                                    committee_id,
                                    exam_schedule_id: config.exam_schedule_id,
                                    student_id: c.student.id,
                                    grade_level_id: None,
                                    section_id: c.enrollment.section_id,
                                    subgroup_label: Some(k.clone()),
                                    seat_position: seat_pos,
                                    is_pinned: false,
                                    created_at: now,
                                    updated_at: now,
                                });
                                seat_pos += 1;
                            }
                        }

                        committee_summaries.push(CommitteePreviewSummary {
                            committee_code: committee.code,
                            committee_name: committee.name,
                            committee_name_ar: committee.name_ar,
                            committee_type: committee.committee_type,
                            capacity: committee.capacity,
                            assigned_count: total_in_committee,
                            subgroups: subgroup_counts,
                        });
                    }
                }
            } else {
                // Independent committees per grade or per section: keep all students of each group together without splitting.
                for (group_label, group_students) in groups {
                    let group_cap = group_students.len().max(1);
                    let chunk = &group_students[..];
                    {
                        let code = next_num.to_string();
                        let committee_id = Uuid::new_v4();
                        let committee = ExamCommittee {
                            id: committee_id,
                            org_id: session.org_id,
                            exam_session_id: session.id,
                            room_id: None,
                            code: code.clone(),
                            name: format!("Committee {code}"),
                            name_ar: Some(format!("اللجنة ( {code} )")),
                            location: None,
                            capacity: group_cap as i32,
                            committee_type: "independent".to_string(),
                            rule_group: Some(rule.name.clone()),
                            sort_order: next_num,
                            notes: None,
                            created_at: now,
                            updated_at: now,
                        };
                        next_num += 1;
                        new_committees.push(committee.clone());

                        for (idx, c) in chunk.iter().enumerate() {
                            used_student_ids.insert(c.student.id);
                            new_assignments.push(ExamCommitteeAssignment {
                                id: Uuid::new_v4(),
                                org_id: session.org_id,
                                exam_session_id: session.id,
                                committee_id,
                                exam_schedule_id: config.exam_schedule_id,
                                student_id: c.student.id,
                                grade_level_id: None,
                                section_id: c.enrollment.section_id,
                                subgroup_label: Some(group_label.clone()),
                                seat_position: idx as i32 + 1,
                                is_pinned: false,
                                created_at: now,
                                updated_at: now,
                            });
                        }

                        committee_summaries.push(CommitteePreviewSummary {
                            committee_code: committee.code,
                            committee_name: committee.name,
                            committee_name_ar: committee.name_ar,
                            committee_type: committee.committee_type,
                            capacity: committee.capacity,
                            assigned_count: chunk.len(),
                            subgroups: vec![CommitteeSubgroupCount {
                                label: group_label.clone(),
                                count: chunk.len(),
                            }],
                        });
                    }
                }
            }
        }
    }

    let total_candidates = unassigned_pool.len() + pinned.len();
    let assigned_count = new_assignments.len() + pinned.len();
    let unassigned_count = total_candidates.saturating_sub(assigned_count);
    if unassigned_count > 0 {
        warnings.push(format!(
            "{unassigned_count} students were not matched by any committee distribution rule"
        ));
    }

    (
        CommitteeDistributionPreview {
            total_candidates,
            assigned_count,
            unassigned_count,
            shortfall_count: unassigned_count,
            warnings,
            committees: committee_summaries,
        },
        new_committees,
        new_assignments,
    )
}

fn format_number_token(prefix: &str, value: u32, pad_length: usize, suffix: &str) -> String {
    if pad_length > 0 {
        format!("{prefix}{value:0pad_length$}{suffix}")
    } else {
        format!("{prefix}{value}{suffix}")
    }
}

fn csprng_index(upper_bound: usize) -> usize {
    if upper_bound <= 1 {
        return 0;
    }
    let bound = upper_bound as u64;
    let limit = u64::MAX - (u64::MAX % bound);
    loop {
        let bytes = Uuid::new_v4().into_bytes();
        let val = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
        if val < limit {
            return (val % bound) as usize;
        }
    }
}

fn fisher_yates_shuffle<T>(items: &mut [T]) {
    for i in (1..items.len()).rev() {
        let j = csprng_index(i + 1);
        items.swap(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_domain::entities::{
        enrollment::StudyMode,
        student::{AcademicStanding, StudentStatus},
    };

    fn make_candidate(
        idx: usize,
        level: &str,
        section_name: &str,
        name_ar: &str,
    ) -> CandidateRecord {
        let now = Utc::now();
        let student_id = Uuid::new_v4();
        let section_id = Uuid::from_u128(
            section_name
                .bytes()
                .fold(1u128, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u128)),
        );
        CandidateRecord {
            student: Student {
                id: student_id,
                org_id: Uuid::nil(),
                person_id: Uuid::new_v4(),
                user_id: None,
                student_number: format!("STU-{idx:04}"),
                status: StudentStatus::Active,
                standing: AcademicStanding::GoodStanding,
                admitted_at: now,
                graduated_at: None,
                is_deleted: false,
                deleted_at: None,
                meta: serde_json::json!({}),
                org_unit_id: None,
                created_by: None,
                updated_by: None,
                created_at: now,
                updated_at: now,
            },
            person: None,
            enrollment: Enrollment {
                id: Uuid::new_v4(),
                org_id: Uuid::nil(),
                period_id: Uuid::nil(),
                student_id,
                section_id: Some(section_id),
                attempt_number: 1,
                enrollment_type: None,
                student_number: format!("STU-{idx:04}"),
                study_mode: StudyMode::Regular,
                status: EnrollmentStatus::Active,
                is_attendance_exempt: false,
                is_grade_exempt: false,
                enrolled_at: now,
                withdrawn_at: None,
                withdrawal_reason: None,
                meta: serde_json::json!({}),
                created_by: None,
                updated_by: None,
                created_at: now,
                updated_at: now,
            },
            section: None,
            level_label: level.to_string(),
            section_name: section_name.to_string(),
            display_name_en: format!("Student {idx}"),
            display_name_ar: name_ar.to_string(),
            is_deprived: false,
        }
    }

    fn make_session() -> ExamSession {
        let now = Utc::now();
        ExamSession {
            id: Uuid::new_v4(),
            org_id: Uuid::nil(),
            period_id: Uuid::nil(),
            name: "Midterm".into(),
            name_ar: Some("الاختبار النصفي".into()),
            session_type: "midterm".into(),
            start_date: now.date_naive(),
            end_date: now.date_naive(),
            status: "draft".into(),
            institution_scope: "school".into(),
            control_policy: ControlPolicy::default(),
            seating_locked: false,
            secrets_locked: false,
            grades_approved_at: None,
            grades_approved_by: None,
            results_published_at: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn seating_per_grade_and_exclusions_work() {
        let session = make_session();
        let candidates = vec![
            make_candidate(1, "kg1", "KG1-A", "أحمد"),
            make_candidate(2, "grade_4", "4-A", "إبراهيم"),
            make_candidate(3, "grade_4", "4-A", "باسم"),
            make_candidate(4, "grade_5", "5-A", "ياسين"),
        ];
        let cfg = SeatingGenerationConfig {
            numbering_mode: "per_grade_sequential".into(),
            start_number: 400,
            grade_step: 100,
            grade_start_numbers: HashMap::new(),
            prefix: None,
            suffix: None,
            pad_length: 0,
            ordering: "alphabetical_ar".into(),
            conflict_mode: "skip_existing".into(),
            include_section_ids: vec![],
            exclude_section_ids: vec![],
            include_levels: vec![],
            exclude_levels: vec!["kg1".into()],
            exclude_deprived: true,
        };
        let plan = compute_seating_plan(&session, &candidates, &[], &cfg);
        assert_eq!(plan.excluded_count, 1);
        assert_eq!(plan.to_assign, 3);
        assert_eq!(plan.items[0].seating_number, "400");
        assert_eq!(plan.items[1].seating_number, "401");
        assert_eq!(plan.items[2].seating_number, "500");
    }

    #[test]
    fn mixed_and_independent_committee_distribution() {
        let session = make_session();
        let mut candidates = Vec::new();
        for i in 0..10 {
            candidates.push(make_candidate(
                i,
                "grade_1",
                "1-A",
                &format!("طالب أول {i}"),
            ));
        }
        for i in 10..26 {
            candidates.push(make_candidate(
                i,
                "grade_4",
                "4-A",
                &format!("طالب رابع {i}"),
            ));
        }
        for i in 26..43 {
            candidates.push(make_candidate(
                i,
                "grade_5",
                "5-A",
                &format!("طالب خامس {i}"),
            ));
        }

        let cfg = CommitteeDistributionConfig {
            exam_schedule_id: None,
            auto_create_committees: true,
            start_committee_number: 1,
            rules: vec![
                CommitteeDistributionRule {
                    name: "Early Grades".into(),
                    mode: "independent_per_grade".into(),
                    levels: vec!["grade_1".into()],
                    section_ids: vec![],
                    max_capacity: 15,
                    max_groups_per_committee: 1,
                    strategy: "sequential".into(),
                },
                CommitteeDistributionRule {
                    name: "Upper Mixed".into(),
                    mode: "mixed_groups".into(),
                    levels: vec!["grade_4".into(), "grade_5".into()],
                    section_ids: vec![],
                    max_capacity: 40,
                    max_groups_per_committee: 2,
                    strategy: "balanced_columns".into(),
                },
            ],
            exclude_section_ids: vec![],
            exclude_levels: vec![],
            allow_capacity_override: false,
        };

        let (preview, committees, assignments) =
            compute_committee_distribution(&session, &candidates, &[], &[], &cfg);
        assert_eq!(preview.total_candidates, 43);
        assert_eq!(preview.assigned_count, 43);
        assert_eq!(preview.unassigned_count, 0);
        assert_eq!(committees.len(), 2);
        assert_eq!(committees[0].committee_type, "independent");
        assert_eq!(committees[1].committee_type, "mixed");
        assert_eq!(assignments.len(), 43);
    }

    #[test]
    fn secret_numbers_are_unique_and_alphanumeric_supported() {
        let session = make_session();
        let candidates: Vec<CandidateRecord> = (0..25)
            .map(|i| make_candidate(i, "grade_4", "4-A", &format!("طالب {i}")))
            .collect();
        let cfg = SecretGenerationConfig {
            scope: "session".into(),
            exam_schedule_id: None,
            format: "alphanumeric".into(),
            generation_mode: "random".into(),
            length: 5,
            start_number: 100,
            step: 1,
            shuffle_sequential: true,
            prefix: Some("S-".into()),
            suffix: None,
            exclude_ambiguous_chars: true,
            conflict_mode: "skip_existing".into(),
            include_section_ids: vec![],
            exclude_section_ids: vec![],
            include_levels: vec![],
            exclude_levels: vec![],
            exclude_deprived: true,
        };
        let plan = compute_secret_plan(&session, &candidates, &[], &cfg).unwrap();
        assert_eq!(plan.to_assign, 25);
        let unique: HashSet<&str> = plan
            .items
            .iter()
            .map(|i| i.secret_number.as_str())
            .collect();
        assert_eq!(unique.len(), 25);
        assert!(plan.items.iter().all(|i| i.secret_number.starts_with("S-")));
    }

    #[test]
    fn mixed_groups_distributes_proportionally_across_existing_committees() {
        let session = make_session();
        let mut candidates = Vec::new();
        for g in 0..4 {
            let level = format!("grade_{}", g + 1);
            for i in 0..30 {
                candidates.push(make_candidate(
                    g * 30 + i,
                    &level,
                    &level,
                    &format!("طالب {g}-{i}"),
                ));
            }
        }
        let committees: Vec<ExamCommittee> = (0..4)
            .map(|i| ExamCommittee {
                id: Uuid::new_v4(),
                org_id: session.org_id,
                exam_session_id: session.id,
                room_id: None,
                code: format!("{}", i + 1),
                name: format!("Room {}", i + 1),
                name_ar: Some(format!("قاعة {}", i + 1)),
                location: None,
                capacity: 30,
                committee_type: "mixed".into(),
                rule_group: None,
                sort_order: i as i32 + 1,
                notes: None,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .collect();
        let cfg = CommitteeDistributionConfig {
            exam_schedule_id: None,
            start_committee_number: 1,
            auto_create_committees: false,
            rules: vec![CommitteeDistributionRule {
                name: "Mixed".into(),
                mode: "mixed_groups".into(),
                levels: vec![],
                section_ids: vec![],
                max_capacity: 30,
                max_groups_per_committee: 2,
                strategy: "balanced_columns".into(),
            }],
            exclude_section_ids: vec![],
            exclude_levels: vec![],
            allow_capacity_override: false,
        };

        let (preview, _, assignments) =
            compute_committee_distribution(&session, &candidates, &committees, &[], &cfg);
        assert_eq!(preview.assigned_count, 120);
        assert_eq!(assignments.len(), 120);
        // Every committee must have multiple grades (not all of one grade in one room)
        for summary in &preview.committees {
            assert_eq!(summary.assigned_count, 30);
            assert_eq!(summary.subgroups.len(), 2);
            assert_eq!(summary.subgroups[0].count, 15);
            assert_eq!(summary.subgroups[1].count, 15);
        }
    }
}

/// Hamilton (largest-remainder) integer apportionment of `total` across `weights`
/// bounded by `caps` when provided.
fn apportion_hamilton(total: usize, weights: &[usize], caps: Option<&[usize]>) -> Vec<usize> {
    let n = weights.len();
    if n == 0 || total == 0 {
        return vec![0; n];
    }
    let mut alloc = vec![0usize; n];
    let mut remaining = total;
    let mut active: Vec<bool> = (0..n)
        .map(|i| caps.is_none_or(|c| c[i] > 0) && weights[i] > 0)
        .collect();

    while remaining > 0 {
        let sum_w: usize = (0..n).filter(|&i| active[i]).map(|i| weights[i]).sum();
        if sum_w == 0 {
            break;
        }
        let mut remainders: Vec<(usize, u128)> = Vec::new();
        let mut distributed = 0usize;
        for i in 0..n {
            if !active[i] {
                continue;
            }
            let num = (remaining as u128) * (weights[i] as u128);
            let mut floor_share = (num / (sum_w as u128)) as usize;
            let rem = num % (sum_w as u128);
            if let Some(c) = caps {
                let headroom = c[i].saturating_sub(alloc[i]);
                if floor_share >= headroom {
                    floor_share = headroom;
                    active[i] = false;
                }
            }
            alloc[i] += floor_share;
            distributed += floor_share;
            if active[i] {
                remainders.push((i, rem));
            }
        }
        remaining = remaining.saturating_sub(distributed);
        if remaining == 0 {
            break;
        }
        remainders.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut progressed = false;
        for (idx, _) in remainders {
            if remaining == 0 {
                break;
            }
            if let Some(c) = caps
                && alloc[idx] >= c[idx]
            {
                active[idx] = false;
                continue;
            }
            alloc[idx] += 1;
            remaining -= 1;
            progressed = true;
            if let Some(c) = caps
                && alloc[idx] >= c[idx]
            {
                active[idx] = false;
            }
        }
        if !progressed {
            break;
        }
    }
    alloc
}

/// Distributes `remaining_pool` across `committee_slots` proportionally by grade/level,
/// respecting `max_groups_per_committee` and interleaving seats within each committee.
fn distribute_mixed_groups_proportionally<'a>(
    remaining_pool: &[&'a CandidateRecord],
    committee_slots: &[(&ExamCommittee, usize, usize)],
    total_taken: usize,
    max_groups_per_committee: usize,
) -> Vec<Vec<&'a CandidateRecord>> {
    let k = committee_slots.len();
    if k == 0 || total_taken == 0 {
        return vec![Vec::new(); k];
    }

    let mut groups_map: BTreeMap<String, Vec<&'a CandidateRecord>> = BTreeMap::new();
    for &c in remaining_pool {
        groups_map.entry(c.level_label.clone()).or_default().push(c);
    }
    let mut groups: Vec<Vec<&'a CandidateRecord>> = groups_map.into_values().collect();
    let total_pool: usize = groups.iter().map(|g| g.len()).sum();

    // If total_taken < total_pool, trim each group proportionally so every grade is represented fairly.
    if total_taken < total_pool {
        let weights: Vec<usize> = groups.iter().map(|g| g.len()).collect();
        let kept = apportion_hamilton(total_taken, &weights, Some(&weights));
        for (g, keep) in groups.iter_mut().zip(kept) {
            g.truncate(keep);
        }
        groups.retain(|g| !g.is_empty());
    }

    let g_len = groups.len();
    let effective_max = if max_groups_per_committee == 0 {
        g_len.max(1)
    } else {
        max_groups_per_committee.max(2)
    };
    let chunk_size = if effective_max >= g_len {
        g_len.max(1)
    } else {
        effective_max
    };

    let group_chunks: Vec<Vec<usize>> = (0..g_len)
        .collect::<Vec<_>>()
        .chunks(chunk_size)
        .map(|c| c.to_vec())
        .collect();

    // Allocate committees to each group chunk proportionally to chunk student counts.
    let chunk_student_counts: Vec<usize> = group_chunks
        .iter()
        .map(|ch| ch.iter().map(|&gi| groups[gi].len()).sum())
        .collect();
    let mut chunk_comm_counts = if k >= group_chunks.len() {
        let mut base = vec![1usize; group_chunks.len()];
        let extra = apportion_hamilton(k - group_chunks.len(), &chunk_student_counts, None);
        for (b, e) in base.iter_mut().zip(extra) {
            *b += e;
        }
        base
    } else {
        apportion_hamilton(k, &chunk_student_counts, None)
    };

    // Ensure any chunk with students has at least 1 committee when k >= 1.
    for ci in 0..chunk_comm_counts.len() {
        if chunk_comm_counts[ci] == 0
            && chunk_student_counts[ci] > 0
            && let Some(max_ci) = chunk_comm_counts
                .iter()
                .enumerate()
                .max_by_key(|&(_, v)| v)
                .map(|(idx, _)| idx)
            && chunk_comm_counts[max_ci] > 1
        {
            chunk_comm_counts[max_ci] -= 1;
            chunk_comm_counts[ci] += 1;
        }
    }

    let mut per_committee_groups: Vec<Vec<Vec<&'a CandidateRecord>>> = vec![Vec::new(); k];
    let mut group_cursors = vec![0usize; g_len];
    let mut comm_offset = 0usize;

    for (chunk_idx, g_indices) in group_chunks.iter().enumerate() {
        let c_count = chunk_comm_counts[chunk_idx];
        if c_count == 0 {
            continue;
        }
        let c_end = (comm_offset + c_count).min(k);
        let comm_caps: Vec<usize> = (comm_offset..c_end)
            .map(|ci| committee_slots[ci].2)
            .collect();
        let mut comm_rem = comm_caps.clone();

        for &gi in g_indices {
            let remaining_in_group = groups[gi].len().saturating_sub(group_cursors[gi]);
            if remaining_in_group == 0 {
                continue;
            }
            let total_comm_rem: usize = comm_rem.iter().sum();
            let to_place = remaining_in_group.min(total_comm_rem);
            if to_place == 0 {
                continue;
            }
            let shares = apportion_hamilton(to_place, &comm_rem, Some(&comm_rem));
            for (local_ci, share) in shares.into_iter().enumerate() {
                if share == 0 {
                    continue;
                }
                let start = group_cursors[gi];
                let slice = groups[gi][start..start + share].to_vec();
                group_cursors[gi] += share;
                comm_rem[local_ci] = comm_rem[local_ci].saturating_sub(share);
                per_committee_groups[comm_offset + local_ci].push(slice);
            }
        }
        comm_offset = c_end;
    }

    // Place any remaining unplaced students (due to chunk rounding) into any committee with spare capacity.
    let mut comm_rem_all: Vec<usize> = (0..k)
        .map(|ci| {
            let used: usize = per_committee_groups[ci].iter().map(|v| v.len()).sum();
            committee_slots[ci].2.saturating_sub(used)
        })
        .collect();
    for gi in 0..g_len {
        let remaining_in_group = groups[gi].len().saturating_sub(group_cursors[gi]);
        if remaining_in_group == 0 {
            continue;
        }
        let total_rem: usize = comm_rem_all.iter().sum();
        let to_place = remaining_in_group.min(total_rem);
        if to_place == 0 {
            continue;
        }
        let shares = apportion_hamilton(to_place, &comm_rem_all, Some(&comm_rem_all));
        for (ci, share) in shares.into_iter().enumerate() {
            if share == 0 {
                continue;
            }
            let start = group_cursors[gi];
            let slice = groups[gi][start..start + share].to_vec();
            group_cursors[gi] += share;
            comm_rem_all[ci] = comm_rem_all[ci].saturating_sub(share);
            per_committee_groups[ci].push(slice);
        }
    }

    // Interleave students across groups inside each committee (round-robin seating).
    per_committee_groups
        .into_iter()
        .map(|grp_lists| {
            let total: usize = grp_lists.iter().map(|v| v.len()).sum();
            let mut out = Vec::with_capacity(total);
            let mut idx = 0usize;
            loop {
                let mut pushed = false;
                for list in &grp_lists {
                    if let Some(&student) = list.get(idx) {
                        out.push(student);
                        pushed = true;
                    }
                }
                if !pushed {
                    break;
                }
                idx += 1;
            }
            out
        })
        .collect()
}
