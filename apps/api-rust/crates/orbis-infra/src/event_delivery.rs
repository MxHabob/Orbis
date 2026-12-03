use std::{sync::Arc, time::Duration};

use orbis_app::{
    context::{ActionSource, RequestContext},
    ports::storage::StorageAdapterResolver,
    services::NotificationService,
};
use orbis_domain::{
    entities::storage::is_tenant_storage_key, events::DomainEvent, iam::actor::Actor,
};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, DbErr, Statement};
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
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        let mut cleanup_interval = tokio::time::interval(Duration::from_secs(60 * 60));
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    if let Err(error) = dispatch_pending(&db, &notifications, storage.as_ref()).await {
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
    for _ in 0..20 {
        let deleted = db
            .execute(Statement::from_string(
                DbBackend::Postgres,
                "DELETE FROM jobs WHERE id IN ( \
                 SELECT id FROM jobs WHERE job_type IN ('event.dispatch', 'storage.delete') AND status = 'completed' \
                 AND completed_at < NOW() - INTERVAL '30 days' \
                 ORDER BY completed_at LIMIT 500)",
            ))
            .await?
            .rows_affected();
        if deleted < 500 {
            break;
        }
    }
    Ok(())
}

async fn dispatch_pending(
    db: &DatabaseConnection,
    notifications: &NotificationService,
    storage: &dyn StorageAdapterResolver,
) -> Result<(), DbErr> {
    db.execute(Statement::from_string(
        DbBackend::Postgres,
        "UPDATE jobs SET status = 'pending', scheduled_at = NOW(), updated_at = NOW() \
         WHERE job_type IN ('event.dispatch', 'storage.delete') AND status = 'processing' \
         AND started_at < NOW() - INTERVAL '5 minutes'",
    ))
    .await?;

    for _ in 0..32 {
        let row = db
            .query_one(Statement::from_string(
                DbBackend::Postgres,
                "WITH next AS (SELECT id FROM jobs WHERE job_type IN ('event.dispatch', 'storage.delete') \
             AND status = 'pending' AND (scheduled_at IS NULL OR scheduled_at <= NOW()) \
             ORDER BY created_at FOR UPDATE SKIP LOCKED LIMIT 1) \
             UPDATE jobs AS j SET status = 'processing', attempts = j.attempts + 1, \
             started_at = NOW(), updated_at = NOW() FROM next WHERE j.id = next.id \
             RETURNING j.id, j.org_id, j.job_type, j.payload, j.attempts, j.max_attempts",
            ))
            .await?;
        let Some(row) = row else { break };
        let id: Uuid = row.try_get("", "id")?;
        let org_id: Uuid = row.try_get("", "org_id")?;
        let job_type: String = row.try_get("", "job_type")?;
        let payload: serde_json::Value = row.try_get("", "payload")?;
        let attempts: i32 = row.try_get("", "attempts")?;
        let max_attempts: i32 = row.try_get("", "max_attempts")?;
        let delivery = match job_type.as_str() {
            jobs::EVENT_DISPATCH_JOB_TYPE => deliver_events(notifications, org_id, &payload).await,
            jobs::STORAGE_DELETE_JOB_TYPE => {
                deliver_storage_delete(storage, org_id, &payload).await
            }
            _ => Err(DbErr::Custom("Unsupported background job type".into())),
        };
        match delivery {
            Ok(()) => {
                db.execute(Statement::from_sql_and_values(
                    DbBackend::Postgres,
                    "UPDATE jobs SET status = 'completed', progress = 100, completed_at = NOW(), \
                     error_message = NULL, updated_at = NOW() WHERE id = $1 AND status = 'processing'",
                    [id.into()],
                ))
                .await?;
            }
            Err(error) => {
                let status = if attempts >= max_attempts {
                    "failed"
                } else {
                    "pending"
                };
                db.execute(Statement::from_sql_and_values(
                    DbBackend::Postgres,
                    "UPDATE jobs SET status = $2, error_message = $3, \
                     scheduled_at = CASE WHEN $2 = 'pending' THEN NOW() + ($4 * INTERVAL '10 seconds') \
                     ELSE NULL END, updated_at = NOW() WHERE id = $1 AND status = 'processing'",
                    [
                        id.into(),
                        status.into(),
                        error.to_string().chars().take(1000).collect::<String>().into(),
                        attempts.into(),
                    ],
                ))
                .await?;
            }
        }
    }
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
    use super::{decode_events, deliver_storage_delete};
    use crate::adapters::storage::filesystem::FilesystemStorageAdapter;
    use async_trait::async_trait;
    use orbis_app::ports::storage::{StorageAdapter, StorageAdapterResolver};
    use orbis_domain::errors::StorageError;
    use orbis_domain::events::DomainEvent;
    use rust_decimal::Decimal;
    use std::sync::Arc;
    use uuid::Uuid;

    struct FixedStorage(Arc<FilesystemStorageAdapter>);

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
