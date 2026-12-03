use chrono::Utc;
use orbis_app::context::RequestContext;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::{ActiveModelTrait, ConnectionTrait};
use uuid::Uuid;

use super::job_persistence::{NewJob, insert_job};
use crate::models::{audit_event, jobs};

/// Append an auditable domain fact using the caller's business transaction.
pub async fn insert_event<C: ConnectionTrait>(
    connection: &C,
    ctx: &RequestContext,
    event: &DomainEvent,
    org_id: Uuid,
    entity_type: &str,
    entity_id: Option<Uuid>,
    org_unit_id: Option<Uuid>,
) -> Result<(), DomainError> {
    let audit = orbis_app::services::audit_service::to_audit_event(ctx, event, org_unit_id)
        .filter(|audit| {
            audit.org_id == org_id
                && audit.entity_type == entity_type
                && entity_id.is_none_or(|id| audit.entity_id == id)
        })
        .ok_or_else(|| DomainError::Validation("Domain event does not match the entity".into()))?;
    audit_event::to_active_model(&audit)
        .insert(connection)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;
    if matches!(event, DomainEvent::StudentEnrolled { .. }) {
        enqueue_dispatch(
            connection,
            ctx,
            org_id,
            std::slice::from_ref(event),
            audit.id,
        )
        .await?;
    }
    Ok(())
}

/// Queue one bounded delivery batch in the business transaction.
pub async fn enqueue_dispatch<C: ConnectionTrait>(
    connection: &C,
    ctx: &RequestContext,
    org_id: Uuid,
    events: &[DomainEvent],
    job_id: Uuid,
) -> Result<(), DomainError> {
    if events.is_empty() {
        return Ok(());
    }
    if ctx.tenant_id != org_id {
        return Err(DomainError::Validation(
            "Domain event organization does not match the request".into(),
        ));
    }
    let now = Utc::now();
    insert_job(
        connection,
        NewJob {
            id: job_id,
            org_id,
            job_type: jobs::EVENT_DISPATCH_JOB_TYPE.into(),
            status: "pending".into(),
            payload: serde_json::json!({ "events": events, "actor": ctx.actor, "request_id": ctx.request_id }),
            result: serde_json::json!({}),
            progress: 0,
            attempts: 0,
            max_attempts: 5,
            requested_by: ctx.user_id(),
            idempotency_key: Some(job_id.to_string()),
            scheduled_at: None,
            started_at: None,
            heartbeat_at: None,
            completed_at: None,
            error_message: None,
            created_at: now,
            updated_at: now,
        },
    )
    .await
    .map_err(|error| DomainError::Internal(error.to_string()))
}
