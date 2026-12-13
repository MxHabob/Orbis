use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LessonSubstitution {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub scheduled_lesson_id: Uuid,
    pub substitute_date: NaiveDate,
    pub original_teacher_id: Uuid,
    pub substitute_teacher_id: Uuid,
    pub notes: Option<String>,
    pub status: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubstituteCandidate {
    pub teacher_id: Uuid,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub is_designated_substitute: bool,
    pub is_assistant: bool,
    pub weekly_load: usize,
    pub has_conflict: bool,
}
