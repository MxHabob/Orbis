use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "exam_committee_assignments")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub org_id: Uuid,
    pub exam_session_id: Uuid,
    pub committee_id: Uuid,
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

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
