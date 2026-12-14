use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamSchedule {
    pub id: Uuid,
    pub exam_session_id: Uuid,
    /// Optional for university/institute course-level or cohort-level exams.
    pub section_subject_id: Option<Uuid>,
    pub org_id: Option<Uuid>,
    pub subject_id: Option<Uuid>,
    pub grade_level_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub exam_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub max_score: Option<f64>,
    pub passing_score: Option<f64>,
    #[serde(default = "default_exam_type")]
    pub exam_type: String,
    pub component_code: Option<String>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn default_exam_type() -> String {
    "written".to_string()
}
