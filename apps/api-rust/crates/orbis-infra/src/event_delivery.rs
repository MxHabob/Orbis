use std::{sync::Arc, time::Duration};

use orbis_app::{
    context::{ActionSource, RequestContext},
    ports::storage::StorageAdapterResolver,
    services::{FinanceService, NotificationService, StudentService},
};
use orbis_domain::{
    entities::storage::is_tenant_storage_key, events::DomainEvent, iam::actor::Actor,
};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, DbBackend, DbErr, EntityTrait, QueryFilter,
    Statement,
};
use uuid::Uuid;

use crate::models::jobs;

fn decode_events(payload: &serde_json::Value) -> Result<Vec<DomainEvent>, DbErr> {
    let events = if let Some(events) = payload.get("events") {
        serde_json::from_value(events.clone())
    } else {
        serde_json::from_value(payload["event"].clone()).map(|event| vec![event])
    }
    .map_err(|error| DbErr::Custom(error.to_string()))?;
    if events.is_empty() {
        return Err(DbErr::Custom("Domain event delivery batch is empty".into()));
    }
    Ok(events)
}

pub fn spawn(
    db: DatabaseConnection,
    notifications: Arc<NotificationService>,
    storage: Arc<dyn StorageAdapterResolver>,
    students: Arc<StudentService>,
    finance: Arc<FinanceService>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        let mut cleanup_interval = tokio::time::interval(Duration::from_secs(60 * 60));
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    if let Err(error) = dispatch_pending(&db, &notifications, storage.as_ref(), &students, &finance).await {
                        tracing::error!(%error, "Background job delivery failed");
                    }
                }
                _ = cleanup_interval.tick() => {
                    if let Err(error) = cleanup_completed(&db).await {
                        tracing::error!(%error, "Background job cleanup failed");
                    }
                }
            }
        }
    })
}

async fn cleanup_completed(db: &DatabaseConnection) -> Result<(), DbErr> {
    let backend = db.get_database_backend();
    let cutoff = chrono::Utc::now() - chrono::Duration::days(30);
    for _ in 0..20 {
        let deleted = db
            .execute(Statement::from_sql_and_values(
                backend,
                "DELETE FROM jobs WHERE id IN ( \
                 SELECT id FROM jobs WHERE job_type IN ('event.dispatch', 'storage.delete') AND status = 'completed' \
                 AND completed_at < $1 \
                 ORDER BY completed_at LIMIT 500)",
                [cutoff.into()],
            ))
            .await?
            .rows_affected();
        if deleted < 500 {
            break;
        }
    }
    Ok(())
}

async fn claim_next_job(
    db: &DatabaseConnection,
) -> Result<Option<(Uuid, Uuid, String, serde_json::Value, i32, i32)>, DbErr> {
    let backend = db.get_database_backend();
    let now = chrono::Utc::now();
    if backend == DbBackend::Sqlite {
        let row = db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id, org_id, job_type, payload, attempts, max_attempts FROM jobs \
                 WHERE job_type IN ('event.dispatch', 'storage.delete', 'finance.enrollment_billing', 'finance.gateway_payment', 'finance.bulk_fee') \
                 AND status = 'pending' AND (scheduled_at IS NULL OR scheduled_at <= $1) \
                 ORDER BY created_at LIMIT 1",
                [now.into()],
            ))
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let id: Uuid = row.try_get("", "id")?;
        let org_id: Uuid = row.try_get("", "org_id")?;
        let job_type: String = row.try_get("", "job_type")?;
        let payload: serde_json::Value = row.try_get("", "payload")?;
        let attempts: i32 = row.try_get("", "attempts")?;
        let max_attempts: i32 = row.try_get("", "max_attempts")?;
        let updated = db
            .execute(Statement::from_sql_and_values(
                backend,
                "UPDATE jobs SET status = 'processing', attempts = attempts + 1, \
                 started_at = $1, updated_at = $1 WHERE id = $2 AND status = 'pending' \
                 AND attempts = $3 AND (scheduled_at IS NULL OR scheduled_at <= $1)",
                [now.into(), id.into(), attempts.into()],
            ))
            .await?
            .rows_affected();
        if updated == 0 {
            return Ok(None);
        }
        return Ok(Some((
            id,
            org_id,
            job_type,
            payload,
            attempts + 1,
            max_attempts,
        )));
    }

    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "WITH next AS (SELECT id FROM jobs WHERE job_type IN ('event.dispatch', 'storage.delete', 'finance.enrollment_billing', 'finance.gateway_payment', 'finance.bulk_fee') \
             AND status = 'pending' AND (scheduled_at IS NULL OR scheduled_at <= $1) \
             ORDER BY created_at FOR UPDATE SKIP LOCKED LIMIT 1) \
             UPDATE jobs AS j SET status = 'processing', attempts = j.attempts + 1, \
             started_at = $1, updated_at = $1 FROM next WHERE j.id = next.id \
             RETURNING j.id, j.org_id, j.job_type, j.payload, j.attempts, j.max_attempts",
            [now.into()],
        ))
        .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    Ok(Some((
        row.try_get("", "id")?,
        row.try_get("", "org_id")?,
        row.try_get("", "job_type")?,
        row.try_get("", "payload")?,
        row.try_get("", "attempts")?,
        row.try_get("", "max_attempts")?,
    )))
}

async fn dispatch_pending(
    db: &DatabaseConnection,
    notifications: &NotificationService,
    storage: &dyn StorageAdapterResolver,
    students: &StudentService,
    finance: &FinanceService,
) -> Result<(), DbErr> {
    let backend = db.get_database_backend();
    let now = chrono::Utc::now();
    let stale_cutoff = now - chrono::Duration::minutes(5);
    db.execute(Statement::from_sql_and_values(
        backend,
        "UPDATE jobs SET status = CASE WHEN attempts >= max_attempts THEN 'failed' ELSE 'pending' END, scheduled_at = $1, updated_at = $1 \
         WHERE job_type IN ('event.dispatch', 'storage.delete', 'finance.enrollment_billing', 'finance.gateway_payment', 'finance.bulk_fee') AND status = 'processing' \
         AND started_at < $2",
        [now.into(), stale_cutoff.into()],
    ))
    .await?;

    for _ in 0..32 {
        let Some((id, org_id, job_type, payload, attempts, max_attempts)) =
            claim_next_job(db).await?
        else {
            break;
        };
        let delivery = match job_type.as_str() {
            jobs::BULK_FEE_JOB_TYPE => match tokio::time::timeout(
                Duration::from_secs(120),
                process_bulk_fee_batch(db, students, org_id, id, attempts, payload),
            )
            .await
            {
                Ok(Ok(())) => continue,
                Ok(Err(error)) => Err(error),
                Err(_) => Err(DbErr::Custom("Bulk fee billing batch timed out".into())),
            },
            jobs::GATEWAY_PAYMENT_JOB_TYPE => match serde_json::from_value(payload.clone()) {
                Ok(plan) => tokio::time::timeout(
                    Duration::from_secs(60),
                    finance.recover_gateway_payment(org_id, id, plan),
                )
                .await
                .map_err(|_| DbErr::Custom("Gateway confirmation timed out".into()))
                .and_then(|result| result.map_err(|error| DbErr::Custom(error.to_string()))),
                Err(error) => Err(DbErr::Custom(error.to_string())),
            },
            jobs::ENROLLMENT_BILLING_JOB_TYPE => tokio::time::timeout(
                Duration::from_secs(120),
                students.run_enrollment_billing(org_id, id, id.to_string()),
            )
            .await
            .map_err(|_| DbErr::Custom("Enrollment billing timed out".into()))
            .and_then(|result| {
                result.map_err(|error| {
                    use orbis_domain::errors::DomainError;
                    match error {
                        DomainError::NotFound(message)
                        | DomainError::Validation(message)
                        | DomainError::BusinessRule(message)
                        | DomainError::Conflict(message) => DbErr::Custom(message),
                        _ => {
                            tracing::warn!(job_id = %id, %error, "Enrollment billing failed");
                            DbErr::Custom("Enrollment billing could not be completed".into())
                        }
                    }
                })
            }),
            jobs::EVENT_DISPATCH_JOB_TYPE => deliver_events(notifications, org_id, &payload).await,
            jobs::STORAGE_DELETE_JOB_TYPE => {
                deliver_storage_delete(storage, org_id, &payload).await
            }
            _ => Err(DbErr::Custom("Unsupported background job type".into())),
        };
        let finished_at = chrono::Utc::now();
        match delivery {
            Ok(()) => {
                db.execute(Statement::from_sql_and_values(
                    backend,
                    "UPDATE jobs SET status = 'completed', progress = 100, completed_at = $2, \
                     error_message = NULL, updated_at = $2 WHERE id = $1 AND status = 'processing' AND attempts = $3",
                    [id.into(), finished_at.into(), attempts.into()],
                ))
                .await?;
            }
            Err(error) => {
                let status = if attempts >= max_attempts {
                    "failed"
                } else {
                    "pending"
                };
                let retry_at = (status == "pending")
                    .then(|| finished_at + chrono::Duration::seconds(10 * i64::from(attempts)));
                db.execute(Statement::from_sql_and_values(
                    backend,
                    "UPDATE jobs SET status = $2, error_message = $3, \
                     scheduled_at = $4, updated_at = $5 WHERE id = $1 AND status = 'processing' AND attempts = $6",
                    [
                        id.into(),
                        status.into(),
                        error
                            .to_string()
                            .chars()
                            .take(1000)
                            .collect::<String>()
                            .into(),
                        retry_at.into(),
                        finished_at.into(),
                        attempts.into(),
                    ],
                ))
                .await?;
            }
        }
    }
    Ok(())
}

#[derive(Default, serde::Deserialize, serde::Serialize)]
#[serde(default)]
struct FeeJobProgress {
    total: usize,
    processed: usize,
    succeeded: usize,
    created: usize,
    existing: usize,
    skipped: usize,
    failed: usize,
}

impl FeeJobProgress {
    fn record(
        &mut self,
        size: usize,
        outcome: orbis_app::services::student_service::BulkFeeResult,
    ) {
        self.processed += size;
        self.created += outcome.created;
        self.existing += outcome.existing;
        self.skipped += outcome.skipped;
        self.failed += outcome.failed;
        self.succeeded = self.created + self.existing;
    }
}

async fn process_bulk_fee_batch(
    db: &DatabaseConnection,
    students: &StudentService,
    org_id: Uuid,
    id: Uuid,
    attempts: i32,
    payload: serde_json::Value,
) -> Result<(), DbErr> {
    use crate::repositories::job_persistence::BulkFeeJobPayload;
    use orbis_domain::errors::DomainError;

    let payload: BulkFeeJobPayload =
        serde_json::from_value(payload).map_err(|error| DbErr::Custom(error.to_string()))?;
    let Some(job) = jobs::Entity::find_by_id(id)
        .filter(jobs::Column::OrgId.eq(org_id))
        .filter(jobs::Column::JobType.eq(jobs::BULK_FEE_JOB_TYPE))
        .filter(jobs::Column::Status.eq("processing"))
        .filter(jobs::Column::Attempts.eq(attempts))
        .one(db)
        .await?
    else {
        return Ok(());
    };
    let mut progress: FeeJobProgress =
        serde_json::from_value(job.result).map_err(|error| DbErr::Custom(error.to_string()))?;
    let total = payload.enrollment_ids.len();
    if progress.total != total || progress.processed >= total {
        return Err(DbErr::Custom("Invalid bulk fee job checkpoint".into()));
    }
    let end = (progress.processed + 50).min(total);
    let batch = payload.enrollment_ids[progress.processed..end].to_vec();
    let size = batch.len();
    let context = RequestContext {
        tenant_id: org_id,
        actor: payload.actor,
        request_id: id.to_string(),
        source: ActionSource::System,
        org_unit_path: payload.org_unit_path,
    };
    let outcome = students
        .apply_bulk_fee(
            &context,
            payload.template_id,
            payload.template_revision,
            payload.level.as_deref(),
            payload.section_id,
            Some(batch),
            job.created_at.with_timezone(&chrono::Utc),
        )
        .await
        .map_err(|error| match error {
            DomainError::NotFound(message)
            | DomainError::Validation(message)
            | DomainError::BusinessRule(message)
            | DomainError::Conflict(message)
            | DomainError::Unauthorized(message) => DbErr::Custom(message),
            _ => {
                tracing::warn!(job_id = %id, %error, "Bulk fee billing batch failed");
                DbErr::Custom("Bulk fee billing could not be completed".into())
            }
        })?;
    progress.record(size, outcome);
    let started_at = job
        .started_at
        .ok_or_else(|| DbErr::Custom("Bulk fee job has no claim time".into()))?;
    save_bulk_fee_checkpoint(db, id, attempts, started_at, &progress).await
}

async fn save_bulk_fee_checkpoint(
    db: &DatabaseConnection,
    id: Uuid,
    attempts: i32,
    started_at: chrono::DateTime<chrono::FixedOffset>,
    progress: &FeeJobProgress,
) -> Result<(), DbErr> {
    let finished = progress.processed == progress.total;
    let failed = finished && progress.failed > 0;
    let status = if failed {
        "failed"
    } else if finished {
        "completed"
    } else {
        "pending"
    };
    let now = chrono::Utc::now();
    let scheduled = (!finished).then(|| now + chrono::Duration::seconds(1));
    let completed = finished.then_some(now);
    let error = failed.then_some("Some enrollments could not be billed");
    let percent = (progress.processed * 100 / progress.total) as i32;
    db.execute(Statement::from_sql_and_values(
        db.get_database_backend(),
        "UPDATE jobs SET status = $2, result = $3, progress = $4, scheduled_at = $5, \
         completed_at = $6, error_message = $7, updated_at = $8, attempts = 0 \
         WHERE id = $1 AND status = 'processing' AND attempts = $9 AND started_at = $10",
        [
            id.into(),
            status.into(),
            serde_json::to_value(progress)
                .map_err(|error| DbErr::Custom(error.to_string()))?
                .into(),
            percent.into(),
            scheduled.into(),
            completed.into(),
            error.into(),
            now.into(),
            attempts.into(),
            started_at.into(),
        ],
    ))
    .await?;
    Ok(())
}

async fn deliver_events(
    notifications: &NotificationService,
    org_id: Uuid,
    payload: &serde_json::Value,
) -> Result<(), DbErr> {
    let events = decode_events(payload)?;
    let actor: Actor = serde_json::from_value(payload["actor"].clone())
        .map_err(|error| DbErr::Custom(error.to_string()))?;
    let ctx = RequestContext {
        tenant_id: org_id,
        actor,
        request_id: payload["request_id"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        source: ActionSource::System,
        org_unit_path: None,
    };
    tokio::time::timeout(Duration::from_secs(60), async {
        for event in &events {
            notifications.handle_domain_event(&ctx, event).await?;
        }
        Ok::<(), orbis_domain::errors::DomainError>(())
    })
    .await
    .map_err(|_| DbErr::Custom("Domain event delivery timed out".into()))?
    .map_err(|error| DbErr::Custom(error.to_string()))
}

async fn deliver_storage_delete(
    storage: &dyn StorageAdapterResolver,
    org_id: Uuid,
    payload: &serde_json::Value,
) -> Result<(), DbErr> {
    let key = payload["storage_key"]
        .as_str()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| DbErr::Custom("Storage deletion job has no object key".into()))?;
    if !is_tenant_storage_key(org_id, key) {
        return Err(DbErr::Custom(
            "Storage deletion job has an unsafe object key".into(),
        ));
    }
    let provider = payload["storage_provider"]
        .as_str()
        .ok_or_else(|| DbErr::Custom("Storage deletion job has no provider".into()))?;
    let adapter = storage
        .resolve(org_id)
        .await
        .map_err(|error| DbErr::Custom(error.to_string()))?;
    if adapter.provider_id() != provider
        && !(provider == "local" && adapter.provider_id() == "filesystem")
    {
        return Err(DbErr::Custom(
            "Storage provider changed before object deletion".into(),
        ));
    }
    tokio::time::timeout(Duration::from_secs(60), async {
        if adapter.exists(key).await? {
            adapter.delete_object(key).await?;
        }
        Ok::<(), orbis_domain::errors::StorageError>(())
    })
    .await
    .map_err(|_| DbErr::Custom("Storage deletion timed out".into()))?
    .map_err(|error| DbErr::Custom(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::{claim_next_job, decode_events, deliver_storage_delete};
    use crate::adapters::storage::filesystem::FilesystemStorageAdapter;
    use crate::models::jobs;
    use crate::repositories::job_persistence::{NewJob, insert_job};
    use async_trait::async_trait;
    use orbis_app::ports::storage::{StorageAdapter, StorageAdapterResolver};
    use orbis_domain::errors::StorageError;
    use orbis_domain::events::DomainEvent;
    use rust_decimal::Decimal;
    use sea_orm::{ConnectionTrait, Database, DbBackend, Schema, Statement};
    use sea_orm_migration::SchemaManager;
    use std::sync::Arc;
    use uuid::Uuid;

    struct FixedStorage(Arc<FilesystemStorageAdapter>);

    #[tokio::test]
    async fn sqlite_claims_a_pending_job_once() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("CREATE TABLE organizations (id BLOB PRIMARY KEY)")
            .await
            .unwrap();
        let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(jobs::Entity);
        SchemaManager::new(&db).create_table(table).await.unwrap();
        let job_id = Uuid::new_v4();
        let org_id = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO organizations (id) VALUES ($1)",
            [org_id.into()],
        ))
        .await
        .unwrap();
        let now = chrono::Utc::now();
        insert_job(
            &db,
            NewJob {
                id: job_id,
                org_id,
                job_type: jobs::EVENT_DISPATCH_JOB_TYPE.into(),
                status: "pending".into(),
                payload: serde_json::json!({}),
                result: serde_json::json!({}),
                progress: 0,
                attempts: 0,
                max_attempts: 3,
                requested_by: None,
                idempotency_key: None,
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
        .unwrap();
        let claimed = claim_next_job(&db).await.unwrap().unwrap();
        assert_eq!(claimed.0, job_id);
        assert_eq!(claimed.1, org_id);
        assert_eq!(claimed.4, 1);
        assert!(claim_next_job(&db).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn bulk_fee_job_enqueues_once_and_resumes_from_its_saved_checkpoint() {
        use super::{FeeJobProgress, save_bulk_fee_checkpoint};
        use crate::repositories::job_persistence::{
            BulkFeeJobPayload, enqueue_bulk_fee, get_job_status,
        };
        use orbis_app::{
            context::{ActionSource, RequestContext},
            services::student_service::BulkFeeResult,
        };
        use orbis_domain::iam::actor::Actor;
        use sea_orm::EntityTrait;

        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("CREATE TABLE organizations (id BLOB PRIMARY KEY)")
            .await
            .unwrap();
        SchemaManager::new(&db)
            .create_table(Schema::new(DbBackend::Sqlite).create_table_from_entity(jobs::Entity))
            .await
            .unwrap();
        let org_id = Uuid::new_v4();
        let job_id = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO organizations (id) VALUES ($1)",
            [org_id.into()],
        ))
        .await
        .unwrap();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: Actor::User(Uuid::new_v4()),
            request_id: job_id.to_string(),
            source: ActionSource::Api,
            org_unit_path: None,
        };
        let payload = BulkFeeJobPayload {
            actor: ctx.actor.clone(),
            org_unit_path: None,
            template_id: Uuid::new_v4(),
            template_revision: chrono::Utc::now(),
            level: Some("G01".into()),
            section_id: None,
            enrollment_ids: (0..51).map(|_| Uuid::new_v4()).collect(),
        };
        enqueue_bulk_fee(&db, &ctx, job_id, payload.clone())
            .await
            .unwrap();
        enqueue_bulk_fee(&db, &ctx, job_id, payload.clone())
            .await
            .unwrap();
        let mut different = payload.clone();
        different.level = Some("G02".into());
        assert!(
            enqueue_bulk_fee(&db, &ctx, job_id, different)
                .await
                .is_err()
        );

        let claim = claim_next_job(&db).await.unwrap().unwrap();
        assert_eq!(claim.0, job_id);
        assert_eq!(claim.2, jobs::BULK_FEE_JOB_TYPE);
        assert!(claim_next_job(&db).await.unwrap().is_none());
        let mut checkpoint = FeeJobProgress {
            total: 51,
            ..Default::default()
        };
        checkpoint.record(
            50,
            BulkFeeResult {
                created: 30,
                existing: 20,
                ..Default::default()
            },
        );
        let started_at = jobs::Entity::find_by_id(job_id)
            .one(&db)
            .await
            .unwrap()
            .unwrap()
            .started_at
            .unwrap();
        save_bulk_fee_checkpoint(&db, job_id, claim.4, started_at, &checkpoint)
            .await
            .unwrap();
        enqueue_bulk_fee(&db, &ctx, job_id, payload).await.unwrap();
        let saved = get_job_status(&db, org_id, job_id, jobs::BULK_FEE_JOB_TYPE)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            (saved.status.as_str(), saved.processed, saved.succeeded),
            ("pending", 50, 50)
        );

        db.execute_unprepared("UPDATE jobs SET scheduled_at = NULL")
            .await
            .unwrap();
        let claim = claim_next_job(&db).await.unwrap().unwrap();
        checkpoint.record(
            1,
            BulkFeeResult {
                failed: 1,
                ..Default::default()
            },
        );
        let started_at = jobs::Entity::find_by_id(job_id)
            .one(&db)
            .await
            .unwrap()
            .unwrap()
            .started_at
            .unwrap();
        save_bulk_fee_checkpoint(&db, job_id, claim.4, started_at, &checkpoint)
            .await
            .unwrap();
        let saved = get_job_status(&db, org_id, job_id, jobs::BULK_FEE_JOB_TYPE)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            (saved.status.as_str(), saved.processed, saved.failed),
            ("failed", 51, 1)
        );
        assert!(claim_next_job(&db).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn enrollment_billing_is_transactional_and_claimed_once() {
        use crate::repositories::job_persistence::enqueue_enrollment_billing;
        use sea_orm::TransactionTrait;
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("CREATE TABLE organizations (id BLOB PRIMARY KEY)")
            .await
            .unwrap();
        SchemaManager::new(&db)
            .create_table(Schema::new(DbBackend::Sqlite).create_table_from_entity(jobs::Entity))
            .await
            .unwrap();
        let org_id = Uuid::new_v4();
        let enrollment_id = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO organizations (id) VALUES ($1)",
            [org_id.into()],
        ))
        .await
        .unwrap();
        let meta = serde_json::json!({"registration_billing": true});

        let transaction = db.begin().await.unwrap();
        enqueue_enrollment_billing(&transaction, org_id, enrollment_id, Some(&meta))
            .await
            .unwrap();
        transaction.rollback().await.unwrap();
        assert!(claim_next_job(&db).await.unwrap().is_none());

        let transaction = db.begin().await.unwrap();
        for _ in 0..2 {
            enqueue_enrollment_billing(&transaction, org_id, enrollment_id, Some(&meta))
                .await
                .unwrap();
        }
        transaction.commit().await.unwrap();
        let (first, second) = tokio::join!(claim_next_job(&db), claim_next_job(&db));
        let claimed = [first.unwrap(), second.unwrap()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        assert_eq!(claimed.len(), 1);
        assert_eq!(claimed[0].0, enrollment_id);
        assert_eq!(claimed[0].2, jobs::ENROLLMENT_BILLING_JOB_TYPE);
    }

    #[async_trait]
    impl StorageAdapterResolver for FixedStorage {
        async fn resolve(&self, _org_id: Uuid) -> Result<Arc<dyn StorageAdapter>, StorageError> {
            Ok(self.0.clone())
        }
    }

    #[tokio::test]
    async fn storage_delete_job_is_idempotent_and_tenant_scoped() {
        let org = Uuid::new_v4();
        let root =
            std::env::temp_dir().join(format!("orbis-storage-delete-test-{}", Uuid::new_v4()));
        let adapter = Arc::new(FilesystemStorageAdapter::new(&root));
        let resolver = FixedStorage(adapter.clone());
        let key = format!("org_{org}/documents/proof.pdf");
        adapter
            .put_bytes(&key, b"proof", "application/pdf")
            .await
            .unwrap();
        let payload = serde_json::json!({"storage_key": key, "storage_provider": "filesystem"});
        deliver_storage_delete(&resolver, org, &payload)
            .await
            .unwrap();
        deliver_storage_delete(&resolver, org, &payload)
            .await
            .unwrap();
        assert!(!adapter.exists(&key).await.unwrap());
        let unsafe_payload = serde_json::json!({
            "storage_key": format!("org_{}/documents/proof.pdf", Uuid::new_v4()),
            "storage_provider": "filesystem"
        });
        assert!(
            deliver_storage_delete(&resolver, org, &unsafe_payload)
                .await
                .is_err()
        );
        tokio::fs::remove_dir_all(root).await.unwrap();
    }

    #[test]
    fn accepts_legacy_and_batched_jobs_and_rejects_empty_batches() {
        let grade_id = Uuid::new_v4();
        let event = DomainEvent::GradeRecorded {
            grade_id,
            student_id: Uuid::new_v4(),
            section_subject_id: Uuid::new_v4(),
            score: Decimal::from(75),
            timestamp: chrono::Utc::now(),
        };
        let legacy = serde_json::json!({"event": event});
        let batch = serde_json::json!({"events": [event.clone(), event]});
        assert!(matches!(
            decode_events(&legacy).unwrap().first(),
            Some(DomainEvent::GradeRecorded { grade_id: id, .. }) if *id == grade_id
        ));
        assert_eq!(decode_events(&batch).unwrap().len(), 2);
        assert!(decode_events(&serde_json::json!({"events": []})).is_err());
    }
}
