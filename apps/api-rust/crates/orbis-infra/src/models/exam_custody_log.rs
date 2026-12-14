use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "exam_custody_logs")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub org_id: Uuid,
    pub exam_session_id: Uuid,
    pub exam_schedule_id: Uuid,
    pub committee_id: Option<Uuid>,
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

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
