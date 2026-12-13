use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SolveMode {
    #[default]
    Full,
    Incremental,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TeacherConstraintDto {
    pub teacher_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub employment_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_days: Option<Vec<i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_slot_number: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_slot_number: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_weekly_hours: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_weekly_hours: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_daily_hours: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_consecutive_hours: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_period: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EmploymentTypeRuleDto {
    pub employment_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_days: Option<Vec<i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_slot_number: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_slot_number: Option<i32>,
    #[serde(default)]
    pub prefer_last_slots: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_weekly_hours: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_daily_hours: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_consecutive_hours: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_period: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum QuotaUnit {
    #[default]
    Periods,
    ClockHours,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolverPreferencesDto {
    #[serde(default)]
    pub quota_unit: QuotaUnit,
    #[serde(default = "default_true")]
    pub minimize_teacher_gaps: bool,
    #[serde(default = "default_true")]
    pub minimize_section_gaps: bool,
    #[serde(default = "default_true")]
    pub spread_subject_across_days: bool,
    #[serde(default = "default_max_same_subject_per_day")]
    pub max_same_subject_per_day: i32,
    #[serde(default = "default_true")]
    pub enforce_room_type_match: bool,
    #[serde(default)]
    pub prefer_core_in_morning: bool,
    #[serde(default = "default_true")]
    pub enforce_room_capacity: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_max_daily_hours: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_max_consecutive_hours: Option<i32>,
}

fn default_true() -> bool {
    true
}

fn default_max_same_subject_per_day() -> i32 {
    1
}

impl EmploymentTypeRuleDto {
    /// Canonical default teacher workload rules per employment contract and institution type.
    pub fn defaults_for_institution(institution_type: &str) -> Vec<Self> {
        match institution_type.trim().to_ascii_lowercase().as_str() {
            "university" | "college" => vec![
                Self {
                    employment_type: "full_time".into(),
                    max_daily_hours: Some(4),
                    max_weekly_hours: Some(12),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
                Self {
                    employment_type: "contract".into(),
                    max_daily_hours: Some(3),
                    max_weekly_hours: Some(9),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
                Self {
                    employment_type: "part_time".into(),
                    prefer_last_slots: true,
                    max_daily_hours: Some(3),
                    max_weekly_hours: Some(6),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
                Self {
                    employment_type: "hourly".into(),
                    prefer_last_slots: true,
                    max_daily_hours: Some(3),
                    max_weekly_hours: Some(6),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
                Self {
                    employment_type: "volunteer".into(),
                    prefer_last_slots: true,
                    max_daily_hours: Some(2),
                    max_weekly_hours: Some(4),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
            ],
            "institute" | "vocational" | "training_center" => vec![
                Self {
                    employment_type: "full_time".into(),
                    max_daily_hours: Some(5),
                    max_weekly_hours: Some(20),
                    max_consecutive_hours: Some(3),
                    ..Default::default()
                },
                Self {
                    employment_type: "contract".into(),
                    max_daily_hours: Some(4),
                    max_weekly_hours: Some(15),
                    max_consecutive_hours: Some(3),
                    ..Default::default()
                },
                Self {
                    employment_type: "part_time".into(),
                    prefer_last_slots: true,
                    max_daily_hours: Some(4),
                    max_weekly_hours: Some(12),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
                Self {
                    employment_type: "hourly".into(),
                    prefer_last_slots: true,
                    max_daily_hours: Some(4),
                    max_weekly_hours: Some(10),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
                Self {
                    employment_type: "volunteer".into(),
                    prefer_last_slots: true,
                    max_daily_hours: Some(2),
                    max_weekly_hours: Some(6),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
            ],
            _ => vec![
                Self {
                    employment_type: "full_time".into(),
                    max_daily_hours: Some(6),
                    max_weekly_hours: Some(24),
                    max_consecutive_hours: Some(4),
                    ..Default::default()
                },
                Self {
                    employment_type: "contract".into(),
                    max_daily_hours: Some(5),
                    max_weekly_hours: Some(18),
                    max_consecutive_hours: Some(3),
                    ..Default::default()
                },
                Self {
                    employment_type: "part_time".into(),
                    prefer_last_slots: true,
                    max_daily_hours: Some(4),
                    max_weekly_hours: Some(16),
                    max_consecutive_hours: Some(3),
                    ..Default::default()
                },
                Self {
                    employment_type: "hourly".into(),
                    prefer_last_slots: true,
                    max_daily_hours: Some(4),
                    max_weekly_hours: Some(12),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
                Self {
                    employment_type: "volunteer".into(),
                    prefer_last_slots: true,
                    max_daily_hours: Some(3),
                    max_weekly_hours: Some(8),
                    max_consecutive_hours: Some(2),
                    ..Default::default()
                },
            ],
        }
    }
}

impl Default for SolverPreferencesDto {
    fn default() -> Self {
        Self {
            quota_unit: QuotaUnit::Periods,
            minimize_teacher_gaps: true,
            minimize_section_gaps: true,
            spread_subject_across_days: true,
            max_same_subject_per_day: 1,
            enforce_room_type_match: true,
            prefer_core_in_morning: false,
            enforce_room_capacity: true,
            default_max_daily_hours: None,
            default_max_consecutive_hours: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetableProblem {
    pub job_id: String,
    pub org_id: String,
    #[serde(rename = "cycle_id", alias = "period_id")]
    pub period_id: String,
    pub mode: SolveMode,
    pub time_slots: Vec<TimeSlotDto>,
    pub rooms: Vec<RoomDto>,
    pub assignments: Vec<LessonAssignmentDto>,
    pub pinned_lessons: Vec<PinnedLessonDto>,
    #[serde(default)]
    pub unavailable_slots: Vec<TeacherUnavailableDto>,
    #[serde(default)]
    pub teacher_constraints: Vec<TeacherConstraintDto>,
    #[serde(default)]
    pub employment_type_rules: Vec<EmploymentTypeRuleDto>,
    #[serde(default)]
    pub solver_preferences: SolverPreferencesDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherUnavailableDto {
    pub teacher_id: String,
    pub day_of_week: i32,
    pub time_slot_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSlotDto {
    pub id: String,
    pub slot_number: i32,
    pub start_time: String,
    pub end_time: String,
    pub is_break: bool,
    pub applicable_days: Option<Vec<i32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomDto {
    pub id: String,
    pub name: String,
    pub capacity: Option<i32>,
    pub room_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LessonAssignmentDto {
    pub id: String,
    #[serde(rename = "section_subject_id", alias = "class_subject_id")]
    pub section_subject_id: String,
    #[serde(rename = "section_id", alias = "class_id")]
    pub section_id: String,
    pub subject_id: String,
    pub teacher_id: String,
    pub hour_index: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_lab: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_core: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub student_count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_room_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lecture_group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_days: Option<Vec<i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consecutive_group_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_slot_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day_of_week: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedLessonDto {
    pub id: String,
    #[serde(rename = "section_id", alias = "class_id")]
    pub section_id: String,
    pub teacher_id: String,
    pub subject_id: String,
    #[serde(rename = "section_subject_id", alias = "class_subject_id")]
    pub section_subject_id: String,
    pub time_slot_id: String,
    pub day_of_week: i32,
    pub room_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TimetableDiagnosticItem {
    pub code: String,
    pub severity: String, // "error" | "warning" | "info"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    pub message: String,
    pub message_ar: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TimetableDiagnostics {
    pub is_feasible: bool,
    pub hard_conflicts: i64,
    pub soft_penalty: i64,
    pub section_gaps: i64,
    pub teacher_gaps: i64,
    #[serde(default)]
    pub items: Vec<TimetableDiagnosticItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetableSolution {
    pub job_id: String,
    pub assignments: Vec<LessonAssignmentDto>,
    pub score: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<TimetableDiagnostics>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolveJobStatus {
    pub job_id: String,
    pub status: JobStatus,
    pub score: Option<String>,
    pub best_solution: Option<TimetableSolution>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamTimeSlotDto {
    pub id: String,
    pub date: String,
    pub period: String, // "morning" or "afternoon"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamRoomDto {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamAssignmentDto {
    pub id: String,
    pub exam_subject_id: String,
    pub subject_id: String,
    pub section_id: String,
    pub conflict_group_id: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unify_group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_core: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub student_count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExamUnavailableSlotDto {
    pub date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamProblem {
    pub job_id: String,
    pub org_id: String,
    pub exam_session_id: String,
    pub slots: Vec<ExamTimeSlotDto>,
    #[serde(default)]
    pub rooms: Vec<ExamRoomDto>,
    pub assignments: Vec<ExamAssignmentDto>,
    pub max_exams_per_day: i32,
    #[serde(default)]
    pub unavailable_slots: Vec<ExamUnavailableSlotDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_days_between_exams: Option<i32>,
    #[serde(default)]
    pub prefer_core_in_morning: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamSolution {
    pub job_id: String,
    pub assignments: Vec<ExamAssignmentDto>,
    pub score: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamSolveJobStatus {
    pub job_id: String,
    pub status: JobStatus,
    pub score: Option<String>,
    pub best_solution: Option<ExamSolution>,
    pub error: Option<String>,
}
