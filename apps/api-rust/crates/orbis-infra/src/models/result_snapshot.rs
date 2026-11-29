use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "result_snapshots")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub org_id: Uuid,
    pub learner_id: Uuid,
    pub subject_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
    pub calendar_id: Option<Uuid>,
    pub result_type: String,
    pub result_key: String,
    pub policy_version: i32,
    pub revision: i32,
    pub state: String,
    pub parent_snapshot_id: Option<Uuid>,
    pub supersedes_snapshot_id: Option<Uuid>,
    pub input_references_json: String,
    pub payload_json: String,
    pub correction_reason: Option<String>,
    pub produced_at: DateTimeWithTimeZone,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTimeWithTimeZone>,
    pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
