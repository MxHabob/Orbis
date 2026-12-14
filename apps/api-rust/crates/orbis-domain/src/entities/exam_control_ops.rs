use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamCustodyLog {
    pub id: Uuid,
    pub org_id: Uuid,
    pub exam_session_id: Uuid,
    pub exam_schedule_id: Uuid,
    pub committee_id: Option<Uuid>,
    /// `"envelope_open"` | `"envelope_close"` | `"control_receive"` | `"grading_handover"`
    pub event_type: String,
    pub envelope_code: Option<String>,
    pub seal_number: Option<String>,
    pub paper_count: i32,
    pub absent_count: i32,
    pub recorded_by: Option<Uuid>,
    pub verified_by: Option<Uuid>,
    pub notes: Option<String>,
    pub occurred_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
