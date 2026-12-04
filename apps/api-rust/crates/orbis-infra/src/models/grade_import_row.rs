use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "grade_import_rows")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub org_id: Uuid,
    pub job_id: Uuid,
    pub row_number: i32,
    pub student_number: String,
    pub student_id: Option<Uuid>,
    pub enrollment_id: Option<Uuid>,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    pub is_absent: bool,
    pub is_excused: bool,
    pub is_exempt: bool,
    pub is_deprived: bool,
    pub notes: Option<String>,
    pub errors_json: String,
    pub grade_id: Option<Uuid>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
