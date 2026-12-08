use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostCenter {
    pub id: Uuid,
    pub org_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub path: String,
    pub depth: i32,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub center_type: String,
    pub org_unit_id: Option<Uuid>,
    pub is_active: bool,
    pub created_by: Option<Uuid>,
    pub updated_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl CostCenter {
    pub fn root_path(id: Uuid) -> String {
        id.to_string()
    }

    pub fn child_path(parent_path: &str, id: Uuid) -> String {
        format!("{}.{}", parent_path.trim_end_matches('.'), id)
    }
}
