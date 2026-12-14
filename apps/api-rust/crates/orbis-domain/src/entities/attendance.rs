use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attendance {
    pub id: Uuid,
    pub student_id: Uuid,
    pub section_id: Option<Uuid>,
    pub section_subject_id: Option<Uuid>,
    pub scheduled_lesson_id: Option<Uuid>,
    #[serde(default)]
    pub exam_session_id: Option<Uuid>,
    #[serde(default)]
    pub exam_schedule_id: Option<Uuid>,
    #[serde(default)]
    pub committee_id: Option<Uuid>,
    pub attendance_date: NaiveDate,
    pub status: String, // Present, Absent, Late, Excused
    pub notes: Option<String>,
    pub marked_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
