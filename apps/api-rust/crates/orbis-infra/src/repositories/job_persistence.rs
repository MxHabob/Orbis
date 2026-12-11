use chrono::{Duration, Utc};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder, QuerySelect,
};
use serde::Serialize;
use serde_json::{Value, json};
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

pub async fn enqueue_enrollment_billing(
    connection: &impl sea_orm::ConnectionTrait,
    org_id: Uuid,
    enrollment_id: Uuid,
    meta: Option<&Value>,
) -> Result<(), orbis_domain::errors::DomainError> {
    if !meta.is_some_and(|meta| meta.get("registration_billing").is_some()) {
        return Ok(());
    }
    let now = chrono::Utc::now();
    let job = NewJob {
        id: enrollment_id,
        org_id,
        job_type: jobs::ENROLLMENT_BILLING_JOB_TYPE.into(),
        status: "pending".into(),
        payload: serde_json::json!({"enrollment_id": enrollment_id}),
        result: serde_json::json!({}),
        progress: 0,
        attempts: 0,
        max_attempts: 5,
        requested_by: None,
        idempotency_key: Some(enrollment_id.to_string()),
        scheduled_at: None,
        started_at: None,
        heartbeat_at: None,
        completed_at: None,
        error_message: None,
        created_at: now,
        updated_at: now,
    };
    jobs::Entity::insert(job.into_active_model())
        .on_conflict(
            sea_orm::sea_query::OnConflict::column(jobs::Column::Id)
                .do_nothing()
                .to_owned(),
        )
        .do_nothing()
        .exec(connection)
        .await
        .map_err(|error| orbis_domain::errors::DomainError::Internal(error.to_string()))?;
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BulkFeeJobPayload {
    pub actor: orbis_domain::iam::actor::Actor,
    pub org_unit_path: Option<String>,
    pub template_id: Uuid,
    pub template_revision: chrono::DateTime<Utc>,
    pub level: Option<String>,
    pub section_id: Option<Uuid>,
    pub enrollment_ids: Vec<Uuid>,
}

pub async fn enqueue_bulk_fee(
    db: &DatabaseConnection,
    ctx: &orbis_app::context::RequestContext,
    job_id: Uuid,
    payload: BulkFeeJobPayload,
) -> Result<(), orbis_domain::errors::DomainError> {
    use orbis_domain::errors::DomainError;
    let total = payload.enrollment_ids.len();
    if total == 0 {
        return Err(DomainError::Validation(
            "Select at least one enrollment".into(),
        ));
    }
    let now = Utc::now();
    let payload =
        serde_json::to_value(payload).map_err(|error| DomainError::Internal(error.to_string()))?;
    let job = NewJob {
        id: job_id,
        org_id: ctx.tenant_id,
        job_type: jobs::BULK_FEE_JOB_TYPE.into(),
        status: "pending".into(),
        payload: payload.clone(),
        result: json!({"total": total, "processed": 0}),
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
    };
    let inserted = jobs::Entity::insert(job.into_active_model())
        .on_conflict(
            sea_orm::sea_query::OnConflict::column(jobs::Column::Id)
                .do_nothing()
                .to_owned(),
        )
        .exec_without_returning(db)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;
    if inserted == 0 {
        let existing = jobs::Entity::find_by_id(job_id)
            .filter(jobs::Column::OrgId.eq(ctx.tenant_id))
            .filter(jobs::Column::JobType.eq(jobs::BULK_FEE_JOB_TYPE))
            .one(db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if !existing.is_some_and(|job| job.requested_by == ctx.user_id() && job.payload == payload)
        {
            return Err(DomainError::Conflict(
                "This operation ID is already in use".into(),
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct BulkJobStatusRecord {
    pub id: Uuid,
    pub status: String,
    pub total: usize,
    pub processed: usize,
    pub succeeded: usize,
    pub failed: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub override_targets: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActiveJobRecord {
    pub id: Uuid,
    pub job_type: String,
    pub status: String,
    pub progress: i32,
    pub total: usize,
    pub processed: usize,
    pub succeeded: usize,
    pub failed: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fee_counts: Option<BulkFeeCounts>,
}

#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BulkFeeCounts {
    pub created: usize,
    pub existing: usize,
    pub skipped: usize,
}

pub async fn create_running_job(
    db: &DatabaseConnection,
    org_id: Uuid,
    requested_by: Option<Uuid>,
    job_type: &str,
    total: usize,
) -> Result<BulkJobStatusRecord, sea_orm::DbErr> {
    let id = Uuid::new_v4();
    let now = Utc::now();
    let new_job = NewJob {
        id,
        org_id,
        job_type: job_type.to_string(),
        status: "running".to_string(),
        payload: json!({ "total": total }),
        result: json!({
            "total": total,
            "processed": 0,
            "succeeded": 0,
            "failed": 0,
        }),
        progress: 0,
        attempts: 1,
        max_attempts: 1,
        requested_by,
        idempotency_key: None,
        scheduled_at: None,
        started_at: Some(now),
        heartbeat_at: Some(now),
        completed_at: None,
        error_message: None,
        created_at: now,
        updated_at: now,
    };

    insert_job(db, new_job).await?;

    Ok(BulkJobStatusRecord {
        id,
        status: "running".to_string(),
        total,
        processed: 0,
        succeeded: 0,
        failed: 0,
        result: None,
        override_targets: None,
        error: None,
    })
}

pub async fn complete_job(
    db: &DatabaseConnection,
    job_id: Uuid,
    total: usize,
    succeeded: usize,
    failed: usize,
    result_json: Value,
    override_targets: Option<Value>,
) {
    let now = Utc::now();
    let stored = json!({
        "total": total,
        "processed": total,
        "succeeded": succeeded,
        "failed": failed,
        "result": result_json,
        "override_targets": override_targets,
    });
    let active = jobs::ActiveModel {
        id: Set(job_id),
        status: Set("completed".to_string()),
        progress: Set(100),
        result: Set(stored),
        completed_at: Set(Some(now.into())),
        heartbeat_at: Set(Some(now.into())),
        updated_at: Set(now.into()),
        ..Default::default()
    };
    if let Err(err) = active.update(db).await {
        tracing::error!(job_id = %job_id, error = %err, "Failed to mark bulk job completed");
    }
}

pub async fn fail_job(
    db: &DatabaseConnection,
    job_id: Uuid,
    total: usize,
    error_message: String,
    override_targets: Option<Value>,
) {
    let now = Utc::now();
    let stored = json!({
        "total": total,
        "processed": 0,
        "succeeded": 0,
        "failed": 0,
        "override_targets": override_targets,
    });
    let active = jobs::ActiveModel {
        id: Set(job_id),
        status: Set("failed".to_string()),
        result: Set(stored),
        error_message: Set(Some(error_message)),
        completed_at: Set(Some(now.into())),
        heartbeat_at: Set(Some(now.into())),
        updated_at: Set(now.into()),
        ..Default::default()
    };
    if let Err(err) = active.update(db).await {
        tracing::error!(job_id = %job_id, error = %err, "Failed to mark bulk job failed");
    }
}

pub async fn get_job_status(
    db: &DatabaseConnection,
    org_id: Uuid,
    job_id: Uuid,
    expected_job_type: &str,
) -> Result<Option<BulkJobStatusRecord>, sea_orm::DbErr> {
    let Some(model) = jobs::Entity::find_by_id(job_id)
        .filter(jobs::Column::OrgId.eq(org_id))
        .filter(jobs::Column::JobType.eq(expected_job_type))
        .one(db)
        .await?
    else {
        return Ok(None);
    };

    let total = model
        .result
        .get("total")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let processed = model
        .result
        .get("processed")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let succeeded = model
        .result
        .get("succeeded")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let failed = model
        .result
        .get("failed")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let result = model.result.get("result").cloned().filter(|v| !v.is_null());
    let override_targets = model
        .result
        .get("override_targets")
        .cloned()
        .filter(|v| !v.is_null());

    Ok(Some(BulkJobStatusRecord {
        id: model.id,
        status: model.status,
        total,
        processed,
        succeeded,
        failed,
        result,
        override_targets,
        error: model.error_message,
    }))
}

pub async fn list_active_jobs(
    db: &DatabaseConnection,
    org_id: Uuid,
) -> Result<Vec<ActiveJobRecord>, sea_orm::DbErr> {
    let cutoff = Utc::now() - Duration::minutes(10);
    let models = jobs::Entity::find()
        .filter(jobs::Column::OrgId.eq(org_id))
        .filter(
            jobs::Column::JobType
                .is_not_in([jobs::EVENT_DISPATCH_JOB_TYPE, jobs::STORAGE_DELETE_JOB_TYPE]),
        )
        .filter(
            sea_orm::Condition::any()
                .add(jobs::Column::Status.is_in(["pending", "running", "processing"]))
                .add(jobs::Column::UpdatedAt.gte(cutoff)),
        )
        .order_by_desc(jobs::Column::UpdatedAt)
        .limit(50)
        .all(db)
        .await?;

    Ok(models
        .into_iter()
        .filter(|model| {
            (matches!(model.status.as_str(), "pending" | "running" | "processing")
                && model.progress < 100)
                || model.updated_at.with_timezone(&Utc) >= cutoff
        })
        .map(|model| {
            let status = match model.status.as_str() {
                "completed" | "succeeded" | "done" | "expired" => "completed".to_string(),
                "failed" | "error" | "cancelled" => "failed".to_string(),
                _ if model.progress >= 100 => "completed".to_string(),
                _ => "running".to_string(),
            };
            let total = model
                .result
                .get("total")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let processed = model
                .result
                .get("processed")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let succeeded = model
                .result
                .get("succeeded")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let failed = model
                .result
                .get("failed")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let fee_counts = (model.job_type == jobs::BULK_FEE_JOB_TYPE)
                .then(|| serde_json::from_value(model.result).unwrap_or_default());
            ActiveJobRecord {
                id: model.id,
                job_type: model.job_type,
                status,
                progress: model.progress,
                total,
                processed,
                succeeded,
                failed,
                error: model.error_message,
                updated_at: model.updated_at.timestamp_millis(),
                fee_counts,
            }
        })
        .collect())
}
