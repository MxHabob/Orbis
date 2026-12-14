use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamCommittee {
    pub id: Uuid,
    pub org_id: Uuid,
    pub exam_session_id: Uuid,
    pub room_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub location: Option<String>,
    pub capacity: i32,
    /// `"independent"` | `"mixed"` | `"special_needs"`
    pub committee_type: String,
    pub rule_group: Option<String>,
    pub sort_order: i32,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamCommitteeAssignment {
    pub id: Uuid,
    pub org_id: Uuid,
    pub exam_session_id: Uuid,
    pub committee_id: Uuid,
    /// `None` = session-wide committee assignment; `Some` = per-exam-slot assignment.
    pub exam_schedule_id: Option<Uuid>,
    pub student_id: Uuid,
    pub grade_level_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub subgroup_label: Option<String>,
    pub seat_position: i32,
    pub is_pinned: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
