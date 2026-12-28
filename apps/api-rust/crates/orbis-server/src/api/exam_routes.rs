use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get, post},
};
use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use orbis_app::services::control_service::{
    CommitteeDistributionConfig, CommitteeDistributionPreview, CommitteeDistributionRule,
    ControlScheduleInput, CreateControlSessionInput, ReconciliationSummary,
    SeatingGenerationConfig, SeatingPreviewResponse, SecretGenerationConfig, SecretPreviewResponse,
    UpdateControlSessionInput,
};
use orbis_domain::entities::exam_session::ControlPolicy;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;

// ============================================================================
// DTOs
// ============================================================================

#[derive(Debug, Serialize, ToSchema)]
pub struct ControlPolicyDto {
    pub use_seating_numbers: bool,
    pub use_secret_numbers: bool,
    pub use_committees: bool,
    pub require_grade_approval: bool,
    pub allow_blind_grading: bool,
    pub secret_scope: String,
    pub seating_ordering: String,
    pub excluded_grade_level_ids: Vec<Uuid>,
    pub excluded_section_ids: Vec<Uuid>,
}

impl From<ControlPolicy> for ControlPolicyDto {
    fn from(p: ControlPolicy) -> Self {
        Self {
            use_seating_numbers: p.use_seating_numbers,
            use_secret_numbers: p.use_secret_numbers,
            use_committees: p.use_committees,
            require_grade_approval: p.require_grade_approval,
            allow_blind_grading: p.allow_blind_grading,
            secret_scope: p.secret_scope,
            seating_ordering: p.seating_ordering,
            excluded_grade_level_ids: p.excluded_grade_level_ids,
            excluded_section_ids: p.excluded_section_ids,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ControlPolicyInput {
    pub use_seating_numbers: Option<bool>,
    pub use_secret_numbers: Option<bool>,
    pub use_committees: Option<bool>,
    pub require_grade_approval: Option<bool>,
    pub allow_blind_grading: Option<bool>,
    pub secret_scope: Option<String>,
    pub seating_ordering: Option<String>,
    pub excluded_grade_level_ids: Option<Vec<Uuid>>,
    pub excluded_section_ids: Option<Vec<Uuid>>,
}

impl ControlPolicyInput {
    fn into_domain(self, base: ControlPolicy) -> ControlPolicy {
        ControlPolicy {
            use_seating_numbers: self.use_seating_numbers.unwrap_or(base.use_seating_numbers),
            use_secret_numbers: self.use_secret_numbers.unwrap_or(base.use_secret_numbers),
            use_committees: self.use_committees.unwrap_or(base.use_committees),
            require_grade_approval: self
                .require_grade_approval
                .unwrap_or(base.require_grade_approval),
            allow_blind_grading: self.allow_blind_grading.unwrap_or(base.allow_blind_grading),
            secret_scope: self.secret_scope.unwrap_or(base.secret_scope),
            seating_ordering: self.seating_ordering.unwrap_or(base.seating_ordering),
            excluded_grade_level_ids: self
                .excluded_grade_level_ids
                .unwrap_or(base.excluded_grade_level_ids),
            excluded_section_ids: self
                .excluded_section_ids
                .unwrap_or(base.excluded_section_ids),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExamSessionDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub session_type: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
    pub institution_scope: String,
    pub control_policy: ControlPolicyDto,
    pub seating_locked: bool,
    pub secrets_locked: bool,
    pub grades_approved_at: Option<String>,
    pub grades_approved_by: Option<Uuid>,
    pub results_published_at: Option<String>,
}

impl From<orbis_domain::entities::exam_session::ExamSession> for ExamSessionDto {
    fn from(s: orbis_domain::entities::exam_session::ExamSession) -> Self {
        Self {
            id: s.id,
            org_id: s.org_id,
            period_id: s.period_id,
            name: s.name,
            name_ar: s.name_ar,
            session_type: s.session_type,
            start_date: s.start_date.to_string(),
            end_date: s.end_date.to_string(),
            status: s.status,
            institution_scope: s.institution_scope,
            control_policy: s.control_policy.into(),
            seating_locked: s.seating_locked,
            secrets_locked: s.secrets_locked,
            grades_approved_at: s.grades_approved_at.map(|d| d.to_rfc3339()),
            grades_approved_by: s.grades_approved_by,
            results_published_at: s.results_published_at.map(|d| d.to_rfc3339()),
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateExamSessionRequest {
    pub period_id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub session_type: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub control_policy: Option<ControlPolicyInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateExamSessionRequest {
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub session_type: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub status: Option<String>,
    pub control_policy: Option<ControlPolicyInput>,
}

#[derive(Debug, Deserialize)]
pub struct SessionListQuery {
    pub period_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LockToggleRequest {
    pub locked: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExamScheduleDto {
    pub id: Uuid,
    pub exam_session_id: Uuid,
    pub section_subject_id: Option<Uuid>,
    pub subject_id: Option<Uuid>,
    pub grade_level_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub exam_date: String,
    pub start_time: String,
    pub end_time: String,
    pub max_score: Option<f64>,
    pub passing_score: Option<f64>,
    pub exam_type: String,
    pub component_code: Option<String>,
    pub notes: Option<String>,
}

impl From<orbis_domain::entities::exam_schedule::ExamSchedule> for ExamScheduleDto {
    fn from(s: orbis_domain::entities::exam_schedule::ExamSchedule) -> Self {
        Self {
            id: s.id,
            exam_session_id: s.exam_session_id,
            section_subject_id: s.section_subject_id,
            subject_id: s.subject_id,
            grade_level_id: s.grade_level_id,
            section_id: s.section_id,
            exam_date: s.exam_date.to_string(),
            start_time: s.start_time.to_string(),
            end_time: s.end_time.to_string(),
            max_score: s.max_score,
            passing_score: s.passing_score,
            exam_type: s.exam_type,
            component_code: s.component_code,
            notes: s.notes,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ScheduleExamRequest {
    pub exam_session_id: Uuid,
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

#[derive(Debug, Deserialize, ToSchema)]
pub struct ScheduleExamBulkItem {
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

#[derive(Debug, Deserialize, ToSchema)]
pub struct ScheduleExamsBulkRequest {
    pub exam_session_id: Uuid,
    pub items: Vec<ScheduleExamBulkItem>,
}

#[derive(Debug, Deserialize)]
pub struct ScheduleListQuery {
    pub session_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeatingDto {
    pub id: Uuid,
    pub exam_session_id: Uuid,
    pub student_id: Uuid,
    pub seating_number: String,
    pub room_id: Option<Uuid>,
    pub committee_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub sort_order: i32,
    pub is_locked: bool,
}

impl From<orbis_domain::entities::seating_number::SeatingNumber> for SeatingDto {
    fn from(s: orbis_domain::entities::seating_number::SeatingNumber) -> Self {
        Self {
            id: s.id,
            exam_session_id: s.exam_session_id,
            student_id: s.student_id,
            seating_number: s.seating_number,
            room_id: s.room_id,
            committee_id: s.committee_id,
            section_id: s.section_id,
            sort_order: s.sort_order,
            is_locked: s.is_locked,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GenerateSeatingRequest {
    pub exam_session_id: Uuid,
    #[serde(default)]
    pub numbering_mode: Option<String>,
    #[serde(default)]
    pub start_number: Option<u32>,
    #[serde(default)]
    pub grade_step: Option<u32>,
    #[serde(default)]
    pub grade_start_numbers: Option<HashMap<String, u32>>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    #[serde(default)]
    pub pad_length: Option<usize>,
    #[serde(default)]
    pub ordering: Option<String>,
    #[serde(default)]
    pub conflict_mode: Option<String>,
    #[serde(default)]
    pub include_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub exclude_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub include_levels: Vec<String>,
    #[serde(default)]
    pub exclude_levels: Vec<String>,
    pub exclude_deprived: Option<bool>,
}

impl GenerateSeatingRequest {
    fn into_config(&self) -> SeatingGenerationConfig {
        SeatingGenerationConfig {
            numbering_mode: self
                .numbering_mode
                .clone()
                .unwrap_or_else(|| "global_sequential".to_string()),
            start_number: self.start_number.unwrap_or(1001),
            grade_step: self.grade_step.unwrap_or(1000),
            grade_start_numbers: self.grade_start_numbers.clone().unwrap_or_default(),
            prefix: self.prefix.clone(),
            suffix: self.suffix.clone(),
            pad_length: self.pad_length.unwrap_or(0),
            ordering: self
                .ordering
                .clone()
                .unwrap_or_else(|| "alphabetical_ar".to_string()),
            conflict_mode: self
                .conflict_mode
                .clone()
                .unwrap_or_else(|| "skip_existing".to_string()),
            include_section_ids: self.include_section_ids.clone(),
            exclude_section_ids: self.exclude_section_ids.clone(),
            include_levels: self.include_levels.clone(),
            exclude_levels: self.exclude_levels.clone(),
            exclude_deprived: self.exclude_deprived.unwrap_or(true),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeatingPreviewItemDto {
    pub student_id: Uuid,
    pub student_number: String,
    pub student_name: String,
    pub student_name_ar: Option<String>,
    pub section_id: Option<Uuid>,
    pub section_name: Option<String>,
    pub level: Option<String>,
    pub seating_number: String,
    pub sort_order: i32,
    pub status: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeatingPreviewDto {
    pub total_candidates: usize,
    pub already_assigned: usize,
    pub to_assign: usize,
    pub excluded_count: usize,
    pub warnings: Vec<String>,
    pub items: Vec<SeatingPreviewItemDto>,
}

impl From<SeatingPreviewResponse> for SeatingPreviewDto {
    fn from(p: SeatingPreviewResponse) -> Self {
        Self {
            total_candidates: p.total_candidates,
            already_assigned: p.already_assigned,
            to_assign: p.to_assign,
            excluded_count: p.excluded_count,
            warnings: p.warnings,
            items: p
                .items
                .into_iter()
                .map(|i| SeatingPreviewItemDto {
                    student_id: i.student_id,
                    student_number: i.student_number,
                    student_name: i.student_name,
                    student_name_ar: i.student_name_ar,
                    section_id: i.section_id,
                    section_name: i.section_name,
                    level: i.level,
                    seating_number: i.seating_number,
                    sort_order: i.sort_order,
                    status: i.status,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SeatingListQuery {
    pub session_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SecretDto {
    pub id: Uuid,
    pub exam_session_id: Option<Uuid>,
    pub exam_schedule_id: Option<Uuid>,
    pub student_id: Uuid,
    pub secret_number: String,
    pub format: String,
    pub is_delivered: bool,
    pub delivered_at: Option<String>,
}

impl From<orbis_domain::entities::secret_number::SecretNumber> for SecretDto {
    fn from(s: orbis_domain::entities::secret_number::SecretNumber) -> Self {
        Self {
            id: s.id,
            exam_session_id: s.exam_session_id,
            exam_schedule_id: s.exam_schedule_id,
            student_id: s.student_id,
            secret_number: s.secret_number,
            format: s.format,
            is_delivered: s.is_delivered,
            delivered_at: s.delivered_at.map(|d| d.to_rfc3339()),
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GenerateSecretsRequest {
    pub exam_session_id: Uuid,
    pub scope: Option<String>,
    pub exam_schedule_id: Option<Uuid>,
    pub format: Option<String>,
    pub generation_mode: Option<String>,
    pub length: Option<usize>,
    pub start_number: Option<u64>,
    pub step: Option<u64>,
    pub shuffle_sequential: Option<bool>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub exclude_ambiguous_chars: Option<bool>,
    pub conflict_mode: Option<String>,
    #[serde(default)]
    pub include_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub exclude_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub include_levels: Vec<String>,
    #[serde(default)]
    pub exclude_levels: Vec<String>,
    pub exclude_deprived: Option<bool>,
}

impl GenerateSecretsRequest {
    fn into_config(&self) -> SecretGenerationConfig {
        SecretGenerationConfig {
            scope: self.scope.clone().unwrap_or_else(|| "session".to_string()),
            exam_schedule_id: self.exam_schedule_id,
            format: self.format.clone().unwrap_or_else(|| "numeric".to_string()),
            generation_mode: self
                .generation_mode
                .clone()
                .unwrap_or_else(|| "random".to_string()),
            length: self.length.unwrap_or(4),
            start_number: self.start_number.unwrap_or(100),
            step: self.step.unwrap_or(1),
            shuffle_sequential: self.shuffle_sequential.unwrap_or(true),
            prefix: self.prefix.clone(),
            suffix: self.suffix.clone(),
            exclude_ambiguous_chars: self.exclude_ambiguous_chars.unwrap_or(true),
            conflict_mode: self
                .conflict_mode
                .clone()
                .unwrap_or_else(|| "skip_existing".to_string()),
            include_section_ids: self.include_section_ids.clone(),
            exclude_section_ids: self.exclude_section_ids.clone(),
            include_levels: self.include_levels.clone(),
            exclude_levels: self.exclude_levels.clone(),
            exclude_deprived: self.exclude_deprived.unwrap_or(true),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SecretPreviewItemDto {
    pub student_id: Uuid,
    pub student_number: String,
    pub student_name: String,
    pub student_name_ar: Option<String>,
    pub section_name: Option<String>,
    pub level: Option<String>,
    pub secret_number: String,
    pub status: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SecretPreviewDto {
    pub scope: String,
    pub total_candidates: usize,
    pub already_assigned: usize,
    pub to_assign: usize,
    pub excluded_count: usize,
    pub warnings: Vec<String>,
    pub items: Vec<SecretPreviewItemDto>,
}

impl From<SecretPreviewResponse> for SecretPreviewDto {
    fn from(p: SecretPreviewResponse) -> Self {
        Self {
            scope: p.scope,
            total_candidates: p.total_candidates,
            already_assigned: p.already_assigned,
            to_assign: p.to_assign,
            excluded_count: p.excluded_count,
            warnings: p.warnings,
            items: p
                .items
                .into_iter()
                .map(|i| SecretPreviewItemDto {
                    student_id: i.student_id,
                    student_number: i.student_number,
                    student_name: i.student_name,
                    student_name_ar: i.student_name_ar,
                    section_name: i.section_name,
                    level: i.level,
                    secret_number: i.secret_number,
                    status: i.status,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MarkSecretsDeliveredRequest {
    pub secret_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct SecretListQuery {
    pub session_id: Uuid,
    pub schedule_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CommitteeDto {
    pub id: Uuid,
    pub exam_session_id: Uuid,
    pub room_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub location: Option<String>,
    pub capacity: i32,
    pub committee_type: String,
    pub rule_group: Option<String>,
    pub sort_order: i32,
}

impl From<orbis_domain::entities::exam_committee::ExamCommittee> for CommitteeDto {
    fn from(c: orbis_domain::entities::exam_committee::ExamCommittee) -> Self {
        Self {
            id: c.id,
            exam_session_id: c.exam_session_id,
            room_id: c.room_id,
            code: c.code,
            name: c.name,
            name_ar: c.name_ar,
            location: c.location,
            capacity: c.capacity,
            committee_type: c.committee_type,
            rule_group: c.rule_group,
            sort_order: c.sort_order,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateCommitteeRequest {
    pub exam_session_id: Uuid,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub location: Option<String>,
    pub room_id: Option<Uuid>,
    pub capacity: i32,
    pub committee_type: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CommitteeRuleInput {
    pub name: String,
    pub mode: String,
    #[serde(default)]
    pub levels: Vec<String>,
    #[serde(default)]
    pub section_ids: Vec<Uuid>,
    pub max_capacity: Option<i32>,
    pub max_groups_per_committee: Option<usize>,
    pub strategy: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DistributeCommitteesRequest {
    pub exam_session_id: Uuid,
    pub exam_schedule_id: Option<Uuid>,
    pub auto_create_committees: Option<bool>,
    pub start_committee_number: Option<i32>,
    #[serde(default)]
    pub rules: Vec<CommitteeRuleInput>,
    #[serde(default)]
    pub exclude_section_ids: Vec<Uuid>,
    #[serde(default)]
    pub exclude_levels: Vec<String>,
    pub allow_capacity_override: Option<bool>,
}

impl DistributeCommitteesRequest {
    fn into_config(&self) -> CommitteeDistributionConfig {
        CommitteeDistributionConfig {
            exam_schedule_id: self.exam_schedule_id,
            auto_create_committees: self.auto_create_committees.unwrap_or(true),
            start_committee_number: self.start_committee_number.unwrap_or(1),
            rules: self
                .rules
                .iter()
                .map(|r| CommitteeDistributionRule {
                    name: r.name.clone(),
                    mode: r.mode.clone(),
                    levels: r.levels.clone(),
                    section_ids: r.section_ids.clone(),
                    max_capacity: r.max_capacity.unwrap_or(30),
                    max_groups_per_committee: r.max_groups_per_committee.unwrap_or(2),
                    strategy: r
                        .strategy
                        .clone()
                        .unwrap_or_else(|| "balanced_columns".to_string()),
                })
                .collect(),
            exclude_section_ids: self.exclude_section_ids.clone(),
            exclude_levels: self.exclude_levels.clone(),
            allow_capacity_override: self.allow_capacity_override.unwrap_or(false),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CommitteeSubgroupDto {
    pub label: String,
    pub count: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CommitteePreviewSummaryDto {
    pub committee_code: String,
    pub committee_name: String,
    pub committee_name_ar: Option<String>,
    pub committee_type: String,
    pub capacity: i32,
    pub assigned_count: usize,
    pub subgroups: Vec<CommitteeSubgroupDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CommitteeDistributionPreviewDto {
    pub total_candidates: usize,
    pub assigned_count: usize,
    pub unassigned_count: usize,
    pub shortfall_count: usize,
    pub warnings: Vec<String>,
    pub committees: Vec<CommitteePreviewSummaryDto>,
}

impl From<CommitteeDistributionPreview> for CommitteeDistributionPreviewDto {
    fn from(p: CommitteeDistributionPreview) -> Self {
        Self {
            total_candidates: p.total_candidates,
            assigned_count: p.assigned_count,
            unassigned_count: p.unassigned_count,
            shortfall_count: p.shortfall_count,
            warnings: p.warnings,
            committees: p
                .committees
                .into_iter()
                .map(|c| CommitteePreviewSummaryDto {
                    committee_code: c.committee_code,
                    committee_name: c.committee_name,
                    committee_name_ar: c.committee_name_ar,
                    committee_type: c.committee_type,
                    capacity: c.capacity,
                    assigned_count: c.assigned_count,
                    subgroups: c
                        .subgroups
                        .into_iter()
                        .map(|s| CommitteeSubgroupDto {
                            label: s.label,
                            count: s.count,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ExamAttendanceEntryInput {
    pub student_id: Uuid,
    pub committee_id: Option<Uuid>,
    pub status: String,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RecordExamAttendanceRequest {
    pub exam_session_id: Uuid,
    pub exam_schedule_id: Uuid,
    pub entries: Vec<ExamAttendanceEntryInput>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExamAttendanceDto {
    pub id: Uuid,
    pub exam_schedule_id: Uuid,
    pub committee_id: Option<Uuid>,
    pub student_id: Uuid,
    pub status: String,
    pub notes: Option<String>,
}

impl From<orbis_domain::entities::attendance::Attendance> for ExamAttendanceDto {
    fn from(a: orbis_domain::entities::attendance::Attendance) -> Self {
        Self {
            id: a.id,
            exam_schedule_id: a.exam_schedule_id.unwrap_or_default(),
            committee_id: a.committee_id,
            student_id: a.student_id,
            status: a.status,
            notes: a.notes,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RecordCustodyLogRequest {
    pub exam_session_id: Uuid,
    pub exam_schedule_id: Uuid,
    pub committee_id: Option<Uuid>,
    pub event_type: String,
    pub envelope_code: Option<String>,
    pub seal_number: Option<String>,
    pub paper_count: i32,
    pub absent_count: i32,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExamCustodyLogDto {
    pub id: Uuid,
    pub exam_schedule_id: Uuid,
    pub committee_id: Option<Uuid>,
    pub event_type: String,
    pub envelope_code: Option<String>,
    pub seal_number: Option<String>,
    pub paper_count: i32,
    pub absent_count: i32,
    pub notes: Option<String>,
    pub occurred_at: String,
}

impl From<orbis_domain::entities::exam_control_ops::ExamCustodyLog> for ExamCustodyLogDto {
    fn from(c: orbis_domain::entities::exam_control_ops::ExamCustodyLog) -> Self {
        Self {
            id: c.id,
            exam_schedule_id: c.exam_schedule_id,
            committee_id: c.committee_id,
            event_type: c.event_type,
            envelope_code: c.envelope_code,
            seal_number: c.seal_number,
            paper_count: c.paper_count,
            absent_count: c.absent_count,
            notes: c.notes,
            occurred_at: c.occurred_at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReconciliationScheduleDto {
    pub exam_schedule_id: Uuid,
    pub exam_date: String,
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

#[derive(Debug, Serialize, ToSchema)]
pub struct ReconciliationSummaryDto {
    pub exam_session_id: Uuid,
    pub status: String,
    pub is_approved: bool,
    pub total_schedules: usize,
    pub schedules: Vec<ReconciliationScheduleDto>,
    pub discrepancies: Vec<String>,
}

impl From<ReconciliationSummary> for ReconciliationSummaryDto {
    fn from(r: ReconciliationSummary) -> Self {
        Self {
            exam_session_id: r.exam_session_id,
            status: r.status,
            is_approved: r.is_approved,
            total_schedules: r.total_schedules,
            schedules: r
                .schedules
                .into_iter()
                .map(|s| ReconciliationScheduleDto {
                    exam_schedule_id: s.exam_schedule_id,
                    exam_date: s.exam_date.to_string(),
                    total_candidates: s.total_candidates,
                    present_count: s.present_count,
                    absent_count: s.absent_count,
                    excused_count: s.excused_count,
                    deprived_count: s.deprived_count,
                    custody_paper_count: s.custody_paper_count,
                    graded_count: s.graded_count,
                    passed_count: s.passed_count,
                    failed_count: s.failed_count,
                    discrepancies: s.discrepancies,
                })
                .collect(),
            discrepancies: r.discrepancies,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ApproveGradesRequest {
    pub discrepancy_notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProctorDto {
    pub id: Uuid,
    pub exam_schedule_id: Uuid,
    pub room_id: Uuid,
    pub teacher_id: Uuid,
    pub is_chief: bool,
}

impl From<orbis_domain::entities::exam_proctor::ExamProctor> for ProctorDto {
    fn from(p: orbis_domain::entities::exam_proctor::ExamProctor) -> Self {
        Self {
            id: p.id,
            exam_schedule_id: p.exam_schedule_id,
            room_id: p.room_id,
            teacher_id: p.teacher_id,
            is_chief: p.is_chief,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AssignProctorRequest {
    pub exam_schedule_id: Uuid,
    pub room_id: Uuid,
    pub teacher_id: Uuid,
    pub is_chief: bool,
}

#[derive(Debug, Deserialize)]
pub struct ProctorListQuery {
    pub schedule_id: Uuid,
}

// ============================================================================
// Handlers
// ============================================================================

#[utoipa::path(post, path = "/api/v1/exam-sessions", request_body = CreateExamSessionRequest, responses((status = 200, body = ExamSessionDto)), tag = "Control")]
pub async fn create_session(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<CreateExamSessionRequest>,
) -> Result<Json<ApiResponse<ExamSessionDto>>, ApiError> {
    let policy = req
        .control_policy
        .map(|p| p.into_domain(ControlPolicy::default()));
    let s = state
        .control_service
        .create_session(
            &ctx,
            CreateControlSessionInput {
                period_id: req.period_id,
                name: req.name,
                name_ar: req.name_ar,
                session_type: req.session_type,
                start_date: req.start_date,
                end_date: req.end_date,
                control_policy: policy,
            },
        )
        .await?;
    Ok(ApiResponse::ok(s.into()))
}

#[utoipa::path(get, path = "/api/v1/exam-sessions", responses((status = 200, body = Vec<ExamSessionDto>)), tag = "Control")]
pub async fn list_sessions(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<SessionListQuery>,
) -> Result<Json<ApiResponse<Vec<ExamSessionDto>>>, ApiError> {
    let list = state
        .control_service
        .list_sessions(&ctx.0, q.period_id)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(get, path = "/api/v1/exam-sessions/{id}", params(("id" = Uuid, Path, description = "Resource ID")), responses((status = 200, body = ExamSessionDto)), tag = "Control")]
pub async fn get_session(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ExamSessionDto>>, ApiError> {
    let s = state.control_service.get_session(&ctx.0, id).await?;
    Ok(ApiResponse::ok(s.into()))
}

#[utoipa::path(patch, path = "/api/v1/exam-sessions/{id}", params(("id" = Uuid, Path, description = "Resource ID")), request_body = UpdateExamSessionRequest, responses((status = 200, body = ExamSessionDto)), tag = "Control")]
pub async fn update_session(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateExamSessionRequest>,
) -> Result<Json<ApiResponse<ExamSessionDto>>, ApiError> {
    let existing = state.control_service.get_session(&ctx.0, id).await?;
    let policy = req
        .control_policy
        .map(|p| p.into_domain(existing.control_policy));
    let s = state
        .control_service
        .update_session(
            &ctx,
            id,
            UpdateControlSessionInput {
                name: req.name,
                name_ar: req.name_ar,
                session_type: req.session_type,
                start_date: req.start_date,
                end_date: req.end_date,
                status: req.status,
                control_policy: policy,
            },
        )
        .await?;
    Ok(ApiResponse::ok(s.into()))
}

#[utoipa::path(delete, path = "/api/v1/exam-sessions/{id}", params(("id" = Uuid, Path, description = "Resource ID")), responses((status = 200)), tag = "Control")]
pub async fn delete_session(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state.control_service.delete_session(&ctx.0, id).await?;
    Ok(ApiResponse::ok(()))
}

#[utoipa::path(post, path = "/api/v1/exam-sessions/{id}/actions/lock-seating", params(("id" = Uuid, Path, description = "Resource ID")), request_body = LockToggleRequest, responses((status = 200, body = ExamSessionDto)), tag = "Control")]
pub async fn lock_seating(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<LockToggleRequest>,
) -> Result<Json<ApiResponse<ExamSessionDto>>, ApiError> {
    let s = state
        .control_service
        .set_seating_lock(&ctx.0, id, req.locked)
        .await?;
    Ok(ApiResponse::ok(s.into()))
}

#[utoipa::path(post, path = "/api/v1/exam-sessions/{id}/actions/lock-secrets", params(("id" = Uuid, Path, description = "Resource ID")), request_body = LockToggleRequest, responses((status = 200, body = ExamSessionDto)), tag = "Control")]
pub async fn lock_secrets(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<LockToggleRequest>,
) -> Result<Json<ApiResponse<ExamSessionDto>>, ApiError> {
    let s = state
        .control_service
        .set_secrets_lock(&ctx.0, id, req.locked)
        .await?;
    Ok(ApiResponse::ok(s.into()))
}

#[utoipa::path(post, path = "/api/v1/exam-schedules", request_body = ScheduleExamRequest, responses((status = 200, body = ExamScheduleDto)), tag = "Control")]
pub async fn schedule_exam(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<ScheduleExamRequest>,
) -> Result<Json<ApiResponse<ExamScheduleDto>>, ApiError> {
    let mut created = state
        .control_service
        .create_schedules_bulk(
            &ctx,
            req.exam_session_id,
            vec![ControlScheduleInput {
                section_subject_id: req.section_subject_id,
                subject_id: req.subject_id,
                grade_level_id: req.grade_level_id,
                section_id: req.section_id,
                exam_date: req.exam_date,
                start_time: req.start_time,
                end_time: req.end_time,
                max_score: req.max_score,
                passing_score: req.passing_score,
                exam_type: req.exam_type,
                component_code: req.component_code,
                notes: req.notes,
            }],
        )
        .await?;
    Ok(ApiResponse::ok(created.remove(0).into()))
}

#[utoipa::path(post, path = "/api/v1/exam-schedules/actions/bulk", request_body = ScheduleExamsBulkRequest, responses((status = 200, body = Vec<ExamScheduleDto>)), tag = "Control")]
pub async fn schedule_exams_bulk(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<ScheduleExamsBulkRequest>,
) -> Result<Json<ApiResponse<Vec<ExamScheduleDto>>>, ApiError> {
    let inputs = req
        .items
        .into_iter()
        .map(|i| ControlScheduleInput {
            section_subject_id: i.section_subject_id,
            subject_id: i.subject_id,
            grade_level_id: i.grade_level_id,
            section_id: i.section_id,
            exam_date: i.exam_date,
            start_time: i.start_time,
            end_time: i.end_time,
            max_score: i.max_score,
            passing_score: i.passing_score,
            exam_type: i.exam_type,
            component_code: i.component_code,
            notes: i.notes,
        })
        .collect();
    let list = state
        .control_service
        .create_schedules_bulk(&ctx.0, req.exam_session_id, inputs)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(get, path = "/api/v1/exam-schedules", responses((status = 200, body = Vec<ExamScheduleDto>)), tag = "Control")]
pub async fn list_schedules(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<ScheduleListQuery>,
) -> Result<Json<ApiResponse<Vec<ExamScheduleDto>>>, ApiError> {
    let list = state
        .control_service
        .list_schedules(&ctx.0, q.session_id)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(delete, path = "/api/v1/exam-schedules/{id}", params(("id" = Uuid, Path, description = "Resource ID")), responses((status = 200)), tag = "Control")]
pub async fn delete_schedule(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state.control_service.delete_schedule(&ctx.0, id).await?;
    Ok(ApiResponse::ok(()))
}

#[utoipa::path(post, path = "/api/v1/exam-seating/actions/preview", request_body = GenerateSeatingRequest, responses((status = 200, body = SeatingPreviewDto)), tag = "Control")]
pub async fn preview_seating(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<GenerateSeatingRequest>,
) -> Result<Json<ApiResponse<SeatingPreviewDto>>, ApiError> {
    let res = state
        .control_service
        .preview_seating_numbers(&ctx.0, req.exam_session_id, &req.into_config())
        .await?;
    Ok(ApiResponse::ok(res.into()))
}

#[utoipa::path(post, path = "/api/v1/exam-seating/actions/generate", request_body = GenerateSeatingRequest, responses((status = 200, body = Vec<SeatingDto>)), tag = "Control")]
pub async fn generate_seating(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<GenerateSeatingRequest>,
) -> Result<Json<ApiResponse<Vec<SeatingDto>>>, ApiError> {
    let list = state
        .control_service
        .generate_seating_numbers(&ctx.0, req.exam_session_id, &req.into_config())
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(get, path = "/api/v1/exam-seating", responses((status = 200, body = Vec<SeatingDto>)), tag = "Control")]
pub async fn list_seating(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<SeatingListQuery>,
) -> Result<Json<ApiResponse<Vec<SeatingDto>>>, ApiError> {
    let list = state
        .control_service
        .list_seating_numbers(&ctx.0, q.session_id)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(delete, path = "/api/v1/exam-seating/{id}", params(("id" = Uuid, Path, description = "Resource ID")), responses((status = 200)), tag = "Control")]
pub async fn delete_seating(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state
        .control_service
        .delete_seating_number(&ctx.0, id)
        .await?;
    Ok(ApiResponse::ok(()))
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct BulkDeleteSeatingRequest {
    pub ids: Vec<Uuid>,
}

#[utoipa::path(post, path = "/api/v1/exam-seating/actions/bulk-delete", request_body = BulkDeleteSeatingRequest, responses((status = 200)), tag = "Control")]
pub async fn bulk_delete_seating(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<BulkDeleteSeatingRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, ApiError> {
    let deleted = state
        .control_service
        .delete_seating_numbers_bulk(&ctx.0, &req.ids)
        .await?;
    Ok(ApiResponse::ok(serde_json::json!({ "deleted": deleted })))
}

#[utoipa::path(post, path = "/api/v1/exam-secrets/actions/preview", request_body = GenerateSecretsRequest, responses((status = 200, body = SecretPreviewDto)), tag = "Control")]
pub async fn preview_secrets(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<GenerateSecretsRequest>,
) -> Result<Json<ApiResponse<SecretPreviewDto>>, ApiError> {
    let res = state
        .control_service
        .preview_secret_numbers(&ctx.0, req.exam_session_id, &req.into_config())
        .await?;
    Ok(ApiResponse::ok(res.into()))
}

#[utoipa::path(post, path = "/api/v1/exam-secrets/actions/generate", request_body = GenerateSecretsRequest, responses((status = 200, body = Vec<SecretDto>)), tag = "Control")]
pub async fn generate_secrets(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<GenerateSecretsRequest>,
) -> Result<Json<ApiResponse<Vec<SecretDto>>>, ApiError> {
    let list = state
        .control_service
        .generate_secret_numbers(&ctx.0, req.exam_session_id, &req.into_config())
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(post, path = "/api/v1/exam-secrets/actions/mark-delivered", request_body = MarkSecretsDeliveredRequest, responses((status = 200, body = u64)), tag = "Control")]
pub async fn mark_secrets_delivered(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<MarkSecretsDeliveredRequest>,
) -> Result<Json<ApiResponse<u64>>, ApiError> {
    let count = state
        .control_service
        .mark_secrets_delivered(&ctx.0, &req.secret_ids)
        .await?;
    Ok(ApiResponse::ok(count))
}

#[utoipa::path(get, path = "/api/v1/exam-secrets", responses((status = 200, body = Vec<SecretDto>)), tag = "Control")]
pub async fn list_secrets(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<SecretListQuery>,
) -> Result<Json<ApiResponse<Vec<SecretDto>>>, ApiError> {
    let list = state
        .control_service
        .list_secret_numbers(&ctx.0, q.session_id, q.schedule_id)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(post, path = "/api/v1/exam-committees", request_body = CreateCommitteeRequest, responses((status = 200, body = CommitteeDto)), tag = "Control")]
pub async fn create_committee(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<CreateCommitteeRequest>,
) -> Result<Json<ApiResponse<CommitteeDto>>, ApiError> {
    let c = state
        .control_service
        .create_committee(
            &ctx,
            req.exam_session_id,
            req.code,
            req.name,
            req.name_ar,
            req.location,
            req.room_id,
            req.capacity,
            req.committee_type
                .unwrap_or_else(|| "independent".to_string()),
        )
        .await?;
    Ok(ApiResponse::ok(c.into()))
}

#[utoipa::path(get, path = "/api/v1/exam-committees", responses((status = 200, body = Vec<CommitteeDto>)), tag = "Control")]
pub async fn list_committees(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<SeatingListQuery>,
) -> Result<Json<ApiResponse<Vec<CommitteeDto>>>, ApiError> {
    let list = state
        .control_service
        .list_committees(&ctx.0, q.session_id)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(delete, path = "/api/v1/exam-committees/{id}", params(("id" = Uuid, Path, description = "Resource ID")), responses((status = 200)), tag = "Control")]
pub async fn delete_committee(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state.control_service.delete_committee(&ctx.0, id).await?;
    Ok(ApiResponse::ok(()))
}

#[utoipa::path(post, path = "/api/v1/exam-committees/actions/preview-distribution", request_body = DistributeCommitteesRequest, responses((status = 200, body = CommitteeDistributionPreviewDto)), tag = "Control")]
pub async fn preview_committee_distribution(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<DistributeCommitteesRequest>,
) -> Result<Json<ApiResponse<CommitteeDistributionPreviewDto>>, ApiError> {
    let res = state
        .control_service
        .preview_committee_distribution(&ctx.0, req.exam_session_id, &req.into_config())
        .await?;
    Ok(ApiResponse::ok(res.into()))
}

#[utoipa::path(post, path = "/api/v1/exam-committees/actions/distribute", request_body = DistributeCommitteesRequest, responses((status = 200, body = CommitteeDistributionPreviewDto)), tag = "Control")]
pub async fn distribute_committees(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<DistributeCommitteesRequest>,
) -> Result<Json<ApiResponse<CommitteeDistributionPreviewDto>>, ApiError> {
    let res = state
        .control_service
        .distribute_committees(&ctx.0, req.exam_session_id, &req.into_config())
        .await?;
    Ok(ApiResponse::ok(res.into()))
}

#[utoipa::path(post, path = "/api/v1/exam-attendance", request_body = RecordExamAttendanceRequest, responses((status = 200, body = Vec<ExamAttendanceDto>)), tag = "Control")]
pub async fn record_attendance(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<RecordExamAttendanceRequest>,
) -> Result<Json<ApiResponse<Vec<ExamAttendanceDto>>>, ApiError> {
    let entries = req
        .entries
        .into_iter()
        .map(|e| (e.student_id, e.committee_id, e.status, e.notes))
        .collect();
    let list = state
        .control_service
        .record_attendance_bulk(&ctx.0, req.exam_session_id, req.exam_schedule_id, entries)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(get, path = "/api/v1/exam-attendance", responses((status = 200, body = Vec<ExamAttendanceDto>)), tag = "Control")]
pub async fn list_attendance(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<ProctorListQuery>,
) -> Result<Json<ApiResponse<Vec<ExamAttendanceDto>>>, ApiError> {
    let list = state
        .control_service
        .attendance_repo
        .find_by_exam_schedule(ctx.tenant_id, q.schedule_id)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(post, path = "/api/v1/exam-custody", request_body = RecordCustodyLogRequest, responses((status = 200, body = ExamCustodyLogDto)), tag = "Control")]
pub async fn record_custody(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<RecordCustodyLogRequest>,
) -> Result<Json<ApiResponse<ExamCustodyLogDto>>, ApiError> {
    let log = state
        .control_service
        .record_custody_log(
            &ctx,
            req.exam_session_id,
            req.exam_schedule_id,
            req.committee_id,
            req.event_type,
            req.envelope_code,
            req.seal_number,
            req.paper_count,
            req.absent_count,
            req.notes,
        )
        .await?;
    Ok(ApiResponse::ok(log.into()))
}

#[utoipa::path(get, path = "/api/v1/exam-custody", responses((status = 200, body = Vec<ExamCustodyLogDto>)), tag = "Control")]
pub async fn list_custody(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<SeatingListQuery>,
) -> Result<Json<ApiResponse<Vec<ExamCustodyLogDto>>>, ApiError> {
    let _ = ctx;
    let list = state
        .control_service
        .custody_repo
        .find_by_session(q.session_id)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(get, path = "/api/v1/exam-sessions/{id}/reconciliation", params(("id" = Uuid, Path, description = "Resource ID")), responses((status = 200, body = ReconciliationSummaryDto)), tag = "Control")]
pub async fn get_reconciliation(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ReconciliationSummaryDto>>, ApiError> {
    let res = state
        .control_service
        .get_reconciliation_summary(&ctx.0, id)
        .await?;
    Ok(ApiResponse::ok(res.into()))
}

#[utoipa::path(post, path = "/api/v1/exam-sessions/{id}/actions/approve-grades", params(("id" = Uuid, Path, description = "Resource ID")), request_body = ApproveGradesRequest, responses((status = 200)), tag = "Control")]
pub async fn approve_session_grades(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<ApproveGradesRequest>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state
        .control_service
        .approve_session_grades(&ctx.0, id, req.discrepancy_notes)
        .await?;
    Ok(ApiResponse::ok(()))
}

#[utoipa::path(post, path = "/api/v1/exam-proctors", request_body = AssignProctorRequest, responses((status = 200, body = ProctorDto)), tag = "Control")]
pub async fn assign_proctor(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<AssignProctorRequest>,
) -> Result<Json<ApiResponse<ProctorDto>>, ApiError> {
    let p = state
        .control_service
        .assign_proctor(
            &ctx.0,
            req.exam_schedule_id,
            req.room_id,
            req.teacher_id,
            req.is_chief,
        )
        .await?;
    Ok(ApiResponse::ok(p.into()))
}

#[utoipa::path(get, path = "/api/v1/exam-proctors", responses((status = 200, body = Vec<ProctorDto>)), tag = "Control")]
pub async fn list_proctors(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<ProctorListQuery>,
) -> Result<Json<ApiResponse<Vec<ProctorDto>>>, ApiError> {
    let list = state
        .control_service
        .list_proctors(&ctx.0, q.schedule_id)
        .await?;
    Ok(ApiResponse::ok(list.into_iter().map(Into::into).collect()))
}

#[utoipa::path(delete, path = "/api/v1/exam-proctors/{id}", params(("id" = Uuid, Path, description = "Resource ID")), responses((status = 200)), tag = "Control")]
pub async fn delete_proctor(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state.control_service.delete_proctor(&ctx.0, id).await?;
    Ok(ApiResponse::ok(()))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/exam-sessions",
            post(create_session).get(list_sessions),
        )
        .route(
            "/api/v1/exam-sessions/:id",
            get(get_session)
                .patch(update_session)
                .delete(delete_session),
        )
        .route(
            "/api/v1/exam-sessions/:id/actions/lock-seating",
            post(lock_seating),
        )
        .route(
            "/api/v1/exam-sessions/:id/actions/lock-secrets",
            post(lock_secrets),
        )
        .route(
            "/api/v1/exam-sessions/:id/reconciliation",
            get(get_reconciliation),
        )
        .route(
            "/api/v1/exam-sessions/:id/actions/approve-grades",
            post(approve_session_grades),
        )
        .route(
            "/api/v1/exam-schedules",
            post(schedule_exam).get(list_schedules),
        )
        .route(
            "/api/v1/exam-schedules/actions/bulk",
            post(schedule_exams_bulk),
        )
        .route("/api/v1/exam-schedules/:id", delete(delete_schedule))
        .route("/api/v1/exam-seating", get(list_seating))
        .route("/api/v1/exam-seating/:id", delete(delete_seating))
        .route(
            "/api/v1/exam-seating/actions/bulk-delete",
            post(bulk_delete_seating),
        )
        .route(
            "/api/v1/exam-seating/actions/preview",
            post(preview_seating),
        )
        .route(
            "/api/v1/exam-seating/actions/generate",
            post(generate_seating),
        )
        .route("/api/v1/exam-secrets", get(list_secrets))
        .route(
            "/api/v1/exam-secrets/actions/preview",
            post(preview_secrets),
        )
        .route(
            "/api/v1/exam-secrets/actions/generate",
            post(generate_secrets),
        )
        .route(
            "/api/v1/exam-secrets/actions/mark-delivered",
            post(mark_secrets_delivered),
        )
        .route(
            "/api/v1/exam-committees",
            post(create_committee).get(list_committees),
        )
        .route("/api/v1/exam-committees/:id", delete(delete_committee))
        .route(
            "/api/v1/exam-committees/actions/preview-distribution",
            post(preview_committee_distribution),
        )
        .route(
            "/api/v1/exam-committees/actions/distribute",
            post(distribute_committees),
        )
        .route(
            "/api/v1/exam-attendance",
            post(record_attendance).get(list_attendance),
        )
        .route(
            "/api/v1/exam-custody",
            post(record_custody).get(list_custody),
        )
        .route(
            "/api/v1/exam-proctors",
            post(assign_proctor).get(list_proctors),
        )
        .route("/api/v1/exam-proctors/:id", delete(delete_proctor))
}
