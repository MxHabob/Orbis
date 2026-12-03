use sea_orm::{ActiveValue::Set, EntityTrait};
use serde_json::Value;
use uuid::Uuid;

use crate::models::jobs;

pub struct NewJob {
    pub id: Uuid,
    pub org_id: Uuid,
    pub job_type: String,
    pub status: String,
    pub payload: Value,
    pub result: Value,
    pub progress: i32,
    pub attempts: i32,
    pub max_attempts: i32,
    pub requested_by: Option<Uuid>,
    pub idempotency_key: Option<String>,
    pub scheduled_at: Option<chrono::DateTime<chrono::Utc>>,
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
    pub heartbeat_at: Option<chrono::DateTime<chrono::Utc>>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub error_message: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

impl NewJob {
    pub fn into_active_model(self) -> jobs::ActiveModel {
        jobs::ActiveModel {
            id: Set(self.id),
            org_id: Set(self.org_id),
            job_type: Set(self.job_type),
            status: Set(self.status),
            payload: Set(self.payload),
            result: Set(self.result),
            progress: Set(self.progress),
            attempts: Set(self.attempts),
            max_attempts: Set(self.max_attempts),
            requested_by: Set(self.requested_by),
            idempotency_key: Set(self.idempotency_key),
            scheduled_at: Set(self.scheduled_at.map(Into::into)),
            started_at: Set(self.started_at.map(Into::into)),
            heartbeat_at: Set(self.heartbeat_at.map(Into::into)),
            completed_at: Set(self.completed_at.map(Into::into)),
            error_message: Set(self.error_message),
            created_at: Set(self.created_at.into()),
            updated_at: Set(self.updated_at.into()),
        }
    }
}

pub async fn insert_job<C>(connection: &C, job: NewJob) -> Result<(), sea_orm::DbErr>
where
    C: sea_orm::ConnectionTrait,
{
    jobs::Entity::insert(job.into_active_model())
        .exec(connection)
        .await?;
    Ok(())
}
