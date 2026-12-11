use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, Set,
    TransactionTrait,
    sea_query::{Expr, OnConflict},
};
use uuid::Uuid;

use crate::models::result_snapshot::{self, Entity as ResultSnapshotEntity};
use orbis_app::ports::repositories::ResultSnapshotRepository;
use orbis_domain::entities::academic_policy::{
    ResultInputReference, ResultLifecycleState, ResultSnapshot,
};
use orbis_domain::errors::DomainError;

pub struct PgResultSnapshotRepo {
    db: DatabaseConnection,
}

impl PgResultSnapshotRepo {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }
}

fn state_to_str(state: ResultLifecycleState) -> &'static str {
    match state {
        ResultLifecycleState::Draft => "draft",
        ResultLifecycleState::Calculated => "calculated",
        ResultLifecycleState::Submitted => "submitted",
        ResultLifecycleState::Reviewed => "reviewed",
        ResultLifecycleState::Approved => "approved",
        ResultLifecycleState::Published => "published",
        ResultLifecycleState::Revised => "revised",
        ResultLifecycleState::Archived => "archived",
    }
}

fn str_to_state(raw: &str) -> ResultLifecycleState {
    match raw {
        "calculated" => ResultLifecycleState::Calculated,
        "submitted" => ResultLifecycleState::Submitted,
        "reviewed" => ResultLifecycleState::Reviewed,
        "approved" => ResultLifecycleState::Approved,
        "published" => ResultLifecycleState::Published,
        "revised" => ResultLifecycleState::Revised,
        "archived" => ResultLifecycleState::Archived,
        _ => ResultLifecycleState::Draft,
    }
}

fn model_to_domain(m: result_snapshot::Model) -> Result<ResultSnapshot, DomainError> {
    let input_references: Vec<ResultInputReference> =
        serde_json::from_str(&m.input_references_json).unwrap_or_default();
    let payload: serde_json::Value = serde_json::from_str(&m.payload_json)
        .map_err(|e| DomainError::Internal(format!("Invalid snapshot payload JSON: {e}")))?;

    Ok(ResultSnapshot {
        id: m.id,
        org_id: m.org_id,
        learner_id: m.learner_id,
        subject_id: m.subject_id,
        period_id: m.period_id,
        calendar_id: m.calendar_id,
        result_type: m.result_type,
        result_key: m.result_key,
        policy_version: m.policy_version.max(1) as u32,
        revision: m.revision.max(1) as u32,
        state: str_to_state(&m.state),
        parent_snapshot_id: m.parent_snapshot_id,
        supersedes_snapshot_id: m.supersedes_snapshot_id,
        input_references,
        payload,
        created_by: m.approved_by,
        correction_reason: m.correction_reason,
        produced_at: m.produced_at.with_timezone(&Utc),
        approved_by: m.approved_by,
        approved_at: m.approved_at.map(|dt| dt.with_timezone(&Utc)),
    })
}

fn domain_to_active(s: &ResultSnapshot) -> Result<result_snapshot::ActiveModel, DomainError> {
    let input_refs_json = serde_json::to_string(&s.input_references)
        .map_err(|e| DomainError::Internal(format!("Failed to serialize input refs: {e}")))?;
    let payload_json = serde_json::to_string(&s.payload)
        .map_err(|e| DomainError::Internal(format!("Failed to serialize snapshot payload: {e}")))?;
    let now: DateTime<Utc> = Utc::now();

    Ok(result_snapshot::ActiveModel {
        id: Set(s.id),
        org_id: Set(s.org_id),
        learner_id: Set(s.learner_id),
        subject_id: Set(s.subject_id),
        period_id: Set(s.period_id),
        calendar_id: Set(s.calendar_id),
        result_type: Set(s.result_type.clone()),
        result_key: Set(s.result_key.clone()),
        policy_version: Set(s.policy_version as i32),
        revision: Set(s.revision as i32),
        state: Set(state_to_str(s.state).to_string()),
        parent_snapshot_id: Set(s.parent_snapshot_id),
        supersedes_snapshot_id: Set(s.supersedes_snapshot_id),
        input_references_json: Set(input_refs_json),
        payload_json: Set(payload_json),
        correction_reason: Set(s.correction_reason.clone()),
        produced_at: Set(s.produced_at.into()),
        approved_by: Set(s.approved_by),
        approved_at: Set(s.approved_at.map(Into::into)),
        created_at: Set(now.into()),
    })
}

#[async_trait]
impl ResultSnapshotRepository for PgResultSnapshotRepo {
    async fn save(&self, snapshot: &ResultSnapshot) -> Result<(), DomainError> {
        let existing = ResultSnapshotEntity::find_by_id(snapshot.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let mut active = domain_to_active(snapshot)?;
        if existing.is_some() {
            active.created_at = sea_orm::ActiveValue::NotSet;
            active
                .update(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        } else {
            active
                .insert(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }
        Ok(())
    }

    async fn save_batch(&self, snapshots: &[ResultSnapshot]) -> Result<(), DomainError> {
        use result_snapshot::Column;
        if snapshots.is_empty() {
            return Ok(());
        }
        let db_error = |error: sea_orm::DbErr| DomainError::Internal(error.to_string());
        let txn = self.db.begin().await.map_err(db_error)?;
        for chunk in snapshots.chunks(40) {
            let rows = chunk
                .iter()
                .map(domain_to_active)
                .collect::<Result<Vec<_>, _>>()?;
            let affected = ResultSnapshotEntity::insert_many(rows)
                .on_conflict(
                    OnConflict::column(Column::Id)
                        .update_columns([
                            Column::OrgId,
                            Column::LearnerId,
                            Column::SubjectId,
                            Column::PeriodId,
                            Column::CalendarId,
                            Column::ResultType,
                            Column::ResultKey,
                            Column::PolicyVersion,
                            Column::Revision,
                            Column::State,
                            Column::ParentSnapshotId,
                            Column::SupersedesSnapshotId,
                            Column::InputReferencesJson,
                            Column::PayloadJson,
                            Column::CorrectionReason,
                            Column::ProducedAt,
                            Column::ApprovedBy,
                            Column::ApprovedAt,
                        ])
                        .action_and_where(
                            Expr::col((ResultSnapshotEntity, Column::State)).ne("archived"),
                        )
                        .to_owned(),
                )
                .exec_without_returning(&txn)
                .await
                .map_err(db_error)?;
            if affected != chunk.len() as u64 {
                return Err(DomainError::ConcurrencyConflict(
                    "A result snapshot was archived by another operation".into(),
                ));
            }
        }
        txn.commit().await.map_err(db_error)
    }

    async fn find_latest_for_scope(
        &self,
        org_id: Uuid,
        period_id: Option<Uuid>,
        calendar_id: Option<Uuid>,
        result_type: &str,
    ) -> Result<Vec<ResultSnapshot>, DomainError> {
        let mut query = ResultSnapshotEntity::find()
            .filter(result_snapshot::Column::OrgId.eq(org_id))
            .filter(result_snapshot::Column::ResultType.eq(result_type))
            .filter(result_snapshot::Column::State.ne("archived"));

        if let Some(pid) = period_id {
            query = query.filter(result_snapshot::Column::PeriodId.eq(pid));
        }
        if let Some(cid) = calendar_id {
            query = query.filter(result_snapshot::Column::CalendarId.eq(cid));
        }

        let rows = query
            .order_by_desc(result_snapshot::Column::Revision)
            .order_by_desc(result_snapshot::Column::ProducedAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let mut latest_by_key = std::collections::HashMap::<(Uuid, String), ResultSnapshot>::new();
        for row in rows {
            let key = (row.learner_id, row.result_key.clone());
            if !latest_by_key.contains_key(&key) {
                latest_by_key.insert(key, model_to_domain(row)?);
            }
        }
        Ok(latest_by_key.into_values().collect())
    }

    async fn find_history_for_scope(
        &self,
        org_id: Uuid,
        period_id: Option<Uuid>,
        calendar_id: Option<Uuid>,
        result_type: &str,
    ) -> Result<Vec<ResultSnapshot>, DomainError> {
        let mut query = ResultSnapshotEntity::find()
            .filter(result_snapshot::Column::OrgId.eq(org_id))
            .filter(result_snapshot::Column::ResultType.eq(result_type));

        if let Some(pid) = period_id {
            query = query.filter(result_snapshot::Column::PeriodId.eq(pid));
        }
        if let Some(cid) = calendar_id {
            query = query.filter(result_snapshot::Column::CalendarId.eq(cid));
        }

        let rows = query
            .order_by_desc(result_snapshot::Column::Revision)
            .order_by_desc(result_snapshot::Column::ProducedAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        rows.into_iter().map(model_to_domain).collect()
    }

    async fn find_latest_for_learner_key(
        &self,
        org_id: Uuid,
        learner_id: Uuid,
        result_key: &str,
    ) -> Result<Option<ResultSnapshot>, DomainError> {
        let row = ResultSnapshotEntity::find()
            .filter(result_snapshot::Column::OrgId.eq(org_id))
            .filter(result_snapshot::Column::LearnerId.eq(learner_id))
            .filter(result_snapshot::Column::ResultKey.eq(result_key))
            .filter(result_snapshot::Column::State.ne("archived"))
            .order_by_desc(result_snapshot::Column::Revision)
            .order_by_desc(result_snapshot::Column::ProducedAt)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        row.map(model_to_domain).transpose()
    }

    async fn has_locked_snapshot_for_period(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<bool, DomainError> {
        let rows = ResultSnapshotEntity::find()
            .filter(result_snapshot::Column::OrgId.eq(org_id))
            .filter(result_snapshot::Column::PeriodId.eq(period_id))
            .filter(result_snapshot::Column::State.ne("archived"))
            .order_by_desc(result_snapshot::Column::Revision)
            .order_by_desc(result_snapshot::Column::ProducedAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let mut seen = std::collections::HashSet::<(Uuid, String)>::new();
        for row in rows {
            if seen.insert((row.learner_id, row.result_key))
                && matches!(row.state.as_str(), "approved" | "published")
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn has_locked_snapshot_for_period_and_learners(
        &self,
        org_id: Uuid,
        period_id: Uuid,
        learner_ids: &[Uuid],
    ) -> Result<bool, DomainError> {
        if learner_ids.is_empty() {
            return Ok(false);
        }
        let rows = ResultSnapshotEntity::find()
            .filter(result_snapshot::Column::OrgId.eq(org_id))
            .filter(result_snapshot::Column::PeriodId.eq(period_id))
            .filter(result_snapshot::Column::LearnerId.is_in(learner_ids.iter().copied()))
            .filter(result_snapshot::Column::State.ne("archived"))
            .order_by_desc(result_snapshot::Column::Revision)
            .order_by_desc(result_snapshot::Column::ProducedAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let mut seen = std::collections::HashSet::<(Uuid, String)>::new();
        for row in rows {
            if seen.insert((row.learner_id, row.result_key))
                && matches!(row.state.as_str(), "approved" | "published")
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database};
    use sea_orm_migration::MigratorTrait;

    #[tokio::test]
    async fn snapshot_batch_rolls_back_archival_when_a_later_chunk_fails() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        crate::migration::Migrator::up(&db, None).await.unwrap();
        let repository = PgResultSnapshotRepo::new(db.clone());
        let org = Uuid::new_v4();
        let learner = Uuid::new_v4();
        let mut current = ResultSnapshot::new(
            org,
            learner,
            "term_report_card",
            "term:test",
            3,
            Utc::now(),
            serde_json::json!({ "total_score": 90 }),
        );
        current.state = ResultLifecycleState::Approved;
        repository.save_batch(&[current.clone()]).await.unwrap();

        let mut archived = current.clone();
        archived.state = ResultLifecycleState::Archived;
        let mut updated = current
            .new_revision(
                4,
                serde_json::json!({ "total_score": 95 }),
                Some("Correction"),
            )
            .unwrap();
        updated.state = ResultLifecycleState::Approved;
        let mut changes = vec![archived.clone()];
        for _ in 0..39 {
            changes.push(ResultSnapshot::new(
                org,
                Uuid::new_v4(),
                "term_report_card",
                "term:test",
                4,
                Utc::now(),
                serde_json::json!({}),
            ));
        }
        changes.push(updated.clone());
        db.execute_unprepared(
            "CREATE TRIGGER fail_revision BEFORE INSERT ON result_snapshots
             WHEN NEW.revision = 2 BEGIN SELECT RAISE(ABORT, 'test failure'); END",
        )
        .await
        .unwrap();
        assert!(repository.save_batch(&changes).await.is_err());
        let retained = repository
            .find_latest_for_learner_key(org, learner, "term:test")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(retained.id, current.id);
        assert_eq!(retained.state, ResultLifecycleState::Approved);
        assert_eq!(
            ResultSnapshotEntity::find().all(&db).await.unwrap().len(),
            1
        );

        db.execute_unprepared("DROP TRIGGER fail_revision")
            .await
            .unwrap();
        repository
            .save_batch(&[archived, updated.clone()])
            .await
            .unwrap();
        let latest = repository
            .find_latest_for_learner_key(org, learner, "term:test")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(latest.id, updated.id);
        assert_eq!(latest.policy_version, 4);
        assert_eq!(latest.payload["total_score"], 95);
        current.state = ResultLifecycleState::Published;
        assert!(matches!(
            repository.save_batch(&[current]).await,
            Err(DomainError::ConcurrencyConflict(_))
        ));
    }
}
