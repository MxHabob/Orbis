use orbis_domain::entities::audit::AuditEvent;
use sea_orm::ActiveValue::Set;
use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "audit_events")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub org_id: Uuid,
    pub actor_id: Option<Uuid>,
    pub actor_type: String,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub org_unit_id: Option<Uuid>,
    pub request_id: Option<String>,
    pub source: String,
    pub changes: Option<Json>,
    pub metadata: Option<Json>,
    pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

pub fn to_active_model(event: &AuditEvent) -> ActiveModel {
    ActiveModel {
        id: Set(event.id),
        org_id: Set(event.org_id),
        actor_id: Set(event.actor_id),
        actor_type: Set(event.actor_type.clone()),
        action: Set(event.action.clone()),
        entity_type: Set(event.entity_type.clone()),
        entity_id: Set(event.entity_id),
        org_unit_id: Set(event.org_unit_id),
        request_id: Set(event.request_id.clone()),
        source: Set(event.source.clone()),
        changes: Set(event.changes.clone()),
        metadata: Set(event.metadata.clone()),
        created_at: Set(event.created_at.into()),
    }
}
