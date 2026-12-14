use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretNumber {
    pub id: Uuid,
    pub org_id: Option<Uuid>,
    pub exam_session_id: Option<Uuid>,
    /// `Some(id)` when scoped per subject exam; `None` when scoped session-wide.
    pub exam_schedule_id: Option<Uuid>,
    pub student_id: Uuid,
    pub secret_number: String,
    #[serde(default = "default_secret_format")]
    pub format: String,
    #[serde(default)]
    pub is_delivered: bool,
    pub delivered_at: Option<DateTime<Utc>>,
    pub delivered_by: Option<Uuid>,
    #[serde(default)]
    pub is_locked: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn default_secret_format() -> String {
    "numeric".to_string()
}
