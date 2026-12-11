use sea_orm::entity::prelude::*;

pub const REPORT_GENERATE_JOB_TYPE: &str = "report.generate";
pub const GRADE_IMPORT_JOB_TYPE: &str = "grades.import";
pub const SECRET_GRADE_IMPORT_JOB_TYPE: &str = "grades.secret_import";
pub const STUDENT_PROGRESSION_JOB_TYPE: &str = "student.progression";
pub const AUTOPILOT_JOB_PREFIX: &str = "autopilot.";
pub const GATEWAY_PAYMENT_JOB_TYPE: &str = "finance.gateway_payment";
pub const BULK_FEE_JOB_TYPE: &str = "finance.bulk_fee";
pub const ENROLLMENT_BILLING_JOB_TYPE: &str = "finance.enrollment_billing";
pub const EVENT_DISPATCH_JOB_TYPE: &str = "event.dispatch";
pub const STORAGE_DELETE_JOB_TYPE: &str = "storage.delete";

/// Shared lifecycle record for durable background work across ERP domains.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "jobs")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub org_id: Uuid,
    pub job_type: String,
    pub status: String,
    pub payload: Json,
    pub result: Json,
    pub progress: i32,
    pub attempts: i32,
    pub max_attempts: i32,
    pub requested_by: Option<Uuid>,
    pub idempotency_key: Option<String>,
    pub scheduled_at: Option<DateTimeWithTimeZone>,
    pub started_at: Option<DateTimeWithTimeZone>,
    pub heartbeat_at: Option<DateTimeWithTimeZone>,
    pub completed_at: Option<DateTimeWithTimeZone>,
    #[sea_orm(column_type = "Text", nullable)]
    pub error_message: Option<String>,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::organization::Entity",
        from = "Column::OrgId",
        to = "super::organization::Column::Id"
    )]
    Organization,
}

impl Related<super::organization::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Organization.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
