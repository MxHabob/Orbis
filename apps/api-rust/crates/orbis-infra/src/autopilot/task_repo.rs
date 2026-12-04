use async_trait::async_trait;
use chrono::Utc;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    QuerySelect,
};
use uuid::Uuid;

use crate::models::jobs;
use crate::repositories::job_persistence::NewJob;
use orbis_app::ports::repositories::AutopilotTaskRepository;
use orbis_domain::autopilot::task::{AutopilotTask, RiskLevel, TaskStatus, TaskType};
use orbis_domain::errors::DomainError;

pub struct PgAutopilotTaskRepo {
    pub db: DatabaseConnection,
}

impl PgAutopilotTaskRepo {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    fn job_type(task_type: &TaskType) -> String {
        format!("{}{}", jobs::AUTOPILOT_JOB_PREFIX, task_type.as_str())
    }

    fn stored_status(status: TaskStatus) -> &'static str {
        match status {
            TaskStatus::Executing => "processing",
            _ => status.as_str(),
        }
    }

    fn model_to_domain(m: jobs::Model) -> AutopilotTask {
        let payload = m.payload;
        AutopilotTask {
            id: m.id,
            org_id: m.org_id,
            task_type: TaskType::from_str(
                payload
                    .get("task_type")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_else(|| {
                        m.job_type
                            .strip_prefix("autopilot.")
                            .unwrap_or("generic_workflow")
                    }),
            ),
            status: if m.status == "processing" {
                TaskStatus::Executing
            } else {
                TaskStatus::from_str(&m.status)
            },
            target_id: payload
                .get("target_id")
                .and_then(serde_json::Value::as_str)
                .and_then(|value| Uuid::parse_str(value).ok()),
            target_type: payload
                .get("target_type")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            risk_level: RiskLevel::from_str(
                payload
                    .get("risk_level")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("low"),
            ),
            reason: payload
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            parameters: payload
                .get("parameters")
                .filter(|value| !value.is_null())
                .cloned(),
            scheduled_at: m.scheduled_at.unwrap_or(m.created_at).with_timezone(&Utc),
            executed_at: m.completed_at.map(|value| value.with_timezone(&Utc)),
            attempts: m.attempts,
            max_retries: m.max_attempts,
            error_log: m.error_message,
            idempotency_key: m.idempotency_key,
            triggered_by: payload
                .get("triggered_by")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("policy")
                .to_owned(),
            created_at: m.created_at.with_timezone(&Utc),
            updated_at: m.updated_at.with_timezone(&Utc),
        }
    }
}

#[async_trait]
impl AutopilotTaskRepository for PgAutopilotTaskRepo {
    async fn update_task_state(
        &self,
        task: &AutopilotTask,
        expected_status: TaskStatus,
    ) -> Result<(), DomainError> {
        let task_type = Self::job_type(&task.task_type);
        let model = jobs::Entity::find_by_id(task.id)
            .filter(jobs::Column::OrgId.eq(task.org_id))
            .filter(jobs::Column::JobType.eq(&task_type))
            .one(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Autopilot task not found".into()))?;
        let mut payload = model.payload.clone();
        payload["reason"] = serde_json::json!(task.reason);
        let result = jobs::Entity::update_many()
            .col_expr(
                jobs::Column::Status,
                Expr::value(Self::stored_status(task.status)),
            )
            .col_expr(jobs::Column::Payload, Expr::value(payload))
            .col_expr(jobs::Column::CompletedAt, Expr::value(task.executed_at))
            .col_expr(
                jobs::Column::Progress,
                Expr::value(if task.status == TaskStatus::Completed {
                    100
                } else {
                    0
                }),
            )
            .col_expr(
                jobs::Column::ErrorMessage,
                Expr::value(task.error_log.clone()),
            )
            .col_expr(jobs::Column::UpdatedAt, Expr::value(task.updated_at))
            .filter(jobs::Column::Id.eq(task.id))
            .filter(jobs::Column::OrgId.eq(task.org_id))
            .filter(jobs::Column::JobType.eq(task_type))
            .filter(jobs::Column::Status.eq(Self::stored_status(expected_status)))
            .exec(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;

        if result.rows_affected != 1 {
            return Err(DomainError::Conflict("Autopilot task state changed".into()));
        }
        Ok(())
    }

    async fn find_pending_tasks(
        &self,
        org_id: Option<Uuid>,
    ) -> Result<Vec<AutopilotTask>, DomainError> {
        let now = Utc::now();
        let mut query = jobs::Entity::find()
            .filter(jobs::Column::JobType.like(format!("{}%", jobs::AUTOPILOT_JOB_PREFIX)))
            .filter(jobs::Column::Status.eq("pending"))
            .filter(jobs::Column::ScheduledAt.lte(now));

        if let Some(oid) = org_id {
            query = query.filter(jobs::Column::OrgId.eq(oid));
        }

        let models = query
            .order_by_asc(jobs::Column::ScheduledAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(Self::model_to_domain).collect())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<AutopilotTask>, DomainError> {
        let model = jobs::Entity::find_by_id(id)
            .filter(jobs::Column::JobType.like(format!("{}%", jobs::AUTOPILOT_JOB_PREFIX)))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(Self::model_to_domain))
    }

    async fn claim_task(
        &self,
        id: Uuid,
        org_id: Uuid,
        expected_status: TaskStatus,
        expected_attempts: i32,
    ) -> Result<bool, DomainError> {
        if !matches!(
            expected_status,
            TaskStatus::Pending | TaskStatus::Suggested | TaskStatus::Failed
        ) {
            return Err(DomainError::Validation(
                "Only pending, suggested, or failed tasks can be claimed".into(),
            ));
        }

        let attempts = if expected_status == TaskStatus::Failed {
            Expr::value(1)
        } else {
            Expr::col(jobs::Column::Attempts).add(1)
        };
        let result = jobs::Entity::update_many()
            .col_expr(jobs::Column::Status, Expr::value("processing"))
            .col_expr(jobs::Column::Attempts, attempts)
            .col_expr(jobs::Column::StartedAt, Expr::value(Utc::now()))
            .col_expr(jobs::Column::UpdatedAt, Expr::value(Utc::now()))
            .filter(jobs::Column::Id.eq(id))
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.like(format!("{}%", jobs::AUTOPILOT_JOB_PREFIX)))
            .filter(jobs::Column::Status.eq(Self::stored_status(expected_status)))
            .filter(jobs::Column::Attempts.eq(expected_attempts))
            .exec(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;

        Ok(result.rows_affected == 1)
    }

    async fn count_by_status(&self, org_id: Uuid) -> Result<Vec<(TaskStatus, u64)>, DomainError> {
        let rows = jobs::Entity::find()
            .select_only()
            .column(jobs::Column::Status)
            .column_as(jobs::Column::Id.count(), "task_count")
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.like(format!("{}%", jobs::AUTOPILOT_JOB_PREFIX)))
            .group_by(jobs::Column::Status)
            .into_tuple::<(String, i64)>()
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        rows.into_iter()
            .map(|(status, count)| {
                u64::try_from(count)
                    .map(|count| {
                        (
                            if status == "processing" {
                                TaskStatus::Executing
                            } else {
                                TaskStatus::from_str(&status)
                            },
                            count,
                        )
                    })
                    .map_err(|error| DomainError::Internal(error.to_string()))
            })
            .collect()
    }

    async fn find_by_org(
        &self,
        org_id: Uuid,
        status: Option<&str>,
        task_type: Option<&str>,
        limit: u64,
        offset: u64,
    ) -> Result<(Vec<AutopilotTask>, u64), DomainError> {
        let mut query = jobs::Entity::find()
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.like(format!("{}%", jobs::AUTOPILOT_JOB_PREFIX)));

        if let Some(s) = status {
            let stored = match s.to_lowercase().as_str() {
                "executing" => "processing".to_owned(),
                value => value.to_owned(),
            };
            query = query.filter(jobs::Column::Status.eq(stored));
        }

        if let Some(tt) = task_type {
            query =
                query.filter(jobs::Column::JobType.eq(format!("autopilot.{}", tt.to_lowercase())));
        }

        let total = query
            .clone()
            .count(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let models = query
            .order_by_desc(jobs::Column::ScheduledAt)
            .offset(offset)
            .limit(limit)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let tasks = models.into_iter().map(Self::model_to_domain).collect();
        Ok((tasks, total))
    }

    async fn schedule_task(&self, task: &AutopilotTask) -> Result<AutopilotTask, DomainError> {
        let key = task.idempotency_key.as_deref().ok_or_else(|| {
            DomainError::Validation("A scheduled Autopilot task requires an idempotency key".into())
        })?;
        let task_type = Self::job_type(&task.task_type);
        let scoped_tasks = jobs::Entity::find()
            .filter(jobs::Column::OrgId.eq(task.org_id))
            .filter(jobs::Column::JobType.eq(&task_type));
        // Honor actionable rows written before scheduled tasks had a stable key.
        if let Some(target_id) = task.target_id {
            let existing = scoped_tasks
                .clone()
                .filter(jobs::Column::IdempotencyKey.is_null())
                .filter(jobs::Column::Status.is_in([
                    "pending",
                    "suggested",
                    "processing",
                    "failed",
                ]))
                .order_by_asc(jobs::Column::CreatedAt)
                .order_by_asc(jobs::Column::Id)
                .all(&self.db)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if let Some(existing) = existing.into_iter().find(|model| {
                model
                    .payload
                    .get("target_id")
                    .and_then(serde_json::Value::as_str)
                    .and_then(|value| Uuid::parse_str(value).ok())
                    == Some(target_id)
            }) {
                return Ok(Self::model_to_domain(existing));
            }
        }

        let active = NewJob {
            id: task.id,
            org_id: task.org_id,
            job_type: task_type.clone(),
            status: Self::stored_status(task.status).to_owned(),
            payload: serde_json::json!({
                "task_type": task.task_type.as_str(),
                "target_id": task.target_id,
                "target_type": task.target_type,
                "risk_level": task.risk_level.as_str(),
                "reason": task.reason,
                "parameters": task.parameters,
                "triggered_by": task.triggered_by,
            }),
            result: serde_json::json!({}),
            progress: if task.status == TaskStatus::Completed {
                100
            } else {
                0
            },
            attempts: task.attempts,
            max_attempts: task.max_retries,
            requested_by: None,
            idempotency_key: task.idempotency_key.clone(),
            scheduled_at: Some(task.scheduled_at),
            started_at: if task.status == TaskStatus::Executing {
                Some(task.updated_at)
            } else {
                None
            },
            heartbeat_at: None,
            completed_at: task.executed_at,
            error_message: task.error_log.clone(),
            created_at: task.created_at,
            updated_at: task.updated_at,
        }
        .into_active_model();
        let inserted = jobs::Entity::insert(active)
            .on_conflict(
                sea_orm::sea_query::OnConflict::columns([
                    jobs::Column::OrgId,
                    jobs::Column::JobType,
                    jobs::Column::IdempotencyKey,
                ])
                .do_nothing()
                .to_owned(),
            )
            .exec_without_returning(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if inserted == 1 {
            return Ok(task.clone());
        }

        scoped_tasks
            .filter(jobs::Column::IdempotencyKey.eq(key))
            .one(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .map(Self::model_to_domain)
            .ok_or_else(|| DomainError::Conflict("Scheduled Autopilot task disappeared".into()))
    }

    async fn delete_task(&self, id: Uuid) -> Result<(), DomainError> {
        jobs::Entity::delete_many()
            .filter(jobs::Column::Id.eq(id))
            .filter(jobs::Column::JobType.like(format!("{}%", jobs::AUTOPILOT_JOB_PREFIX)))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }

    async fn find_stuck_tasks(
        &self,
        org_id: Uuid,
        threshold_seconds: i64,
    ) -> Result<Vec<AutopilotTask>, DomainError> {
        let cutoff = Utc::now() - chrono::Duration::seconds(threshold_seconds);
        let models = jobs::Entity::find()
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.like(format!("{}%", jobs::AUTOPILOT_JOB_PREFIX)))
            .filter(jobs::Column::Status.eq("processing"))
            .filter(jobs::Column::UpdatedAt.lt(cutoff))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(Self::model_to_domain).collect())
    }

    async fn find_overdue_tasks(&self, org_id: Uuid) -> Result<Vec<AutopilotTask>, DomainError> {
        let now = Utc::now();
        let models = jobs::Entity::find()
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.like(format!("{}%", jobs::AUTOPILOT_JOB_PREFIX)))
            .filter(jobs::Column::Status.eq("pending"))
            .filter(jobs::Column::ScheduledAt.lt(now))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(Self::model_to_domain).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database, DatabaseBackend, Statement};

    #[tokio::test]
    async fn task_claim_is_scoped_and_only_succeeds_once() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE jobs (
                id TEXT PRIMARY KEY NOT NULL,
                org_id TEXT NOT NULL,
                job_type TEXT NOT NULL,
                status TEXT NOT NULL,
                attempts INTEGER NOT NULL,
                started_at TEXT,
                updated_at TEXT NOT NULL
            )",
        )
        .await
        .unwrap();

        let task_id = Uuid::new_v4();
        let org_id = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "INSERT INTO jobs (id, org_id, job_type, status, attempts, updated_at) VALUES (?, ?, 'autopilot.enrollment_open', 'pending', 0, ?)",
            [
                task_id.into(),
                org_id.into(),
                Utc::now().into(),
            ],
        ))
        .await
        .unwrap();

        let repo = PgAutopilotTaskRepo::new(db.clone());
        assert!(
            !repo
                .claim_task(task_id, Uuid::new_v4(), TaskStatus::Pending, 0)
                .await
                .unwrap()
        );
        assert!(
            repo.claim_task(task_id, org_id, TaskStatus::Pending, 0)
                .await
                .unwrap()
        );
        assert!(
            !repo
                .claim_task(task_id, org_id, TaskStatus::Pending, 0)
                .await
                .unwrap()
        );

        let row = db
            .query_one(Statement::from_sql_and_values(
                DatabaseBackend::Sqlite,
                "SELECT status, attempts FROM jobs WHERE id = ?",
                [task_id.into()],
            ))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.try_get_by::<String, _>("status").unwrap(), "processing");
        assert_eq!(row.try_get_by::<i32, _>("attempts").unwrap(), 1);
    }

    #[tokio::test]
    async fn retry_claim_resets_the_attempt_counter_atomically() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE jobs (
                id TEXT PRIMARY KEY NOT NULL,
                org_id TEXT NOT NULL,
                job_type TEXT NOT NULL,
                status TEXT NOT NULL,
                attempts INTEGER NOT NULL,
                started_at TEXT,
                updated_at TEXT NOT NULL
            )",
        )
        .await
        .unwrap();

        let task_id = Uuid::new_v4();
        let org_id = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            DatabaseBackend::Sqlite,
            "INSERT INTO jobs (id, org_id, job_type, status, attempts, updated_at) VALUES (?, ?, 'autopilot.enrollment_open', 'failed', 4, ?)",
            [
                task_id.into(),
                org_id.into(),
                Utc::now().into(),
            ],
        ))
        .await
        .unwrap();

        let repo = PgAutopilotTaskRepo::new(db.clone());
        assert!(
            repo.claim_task(task_id, org_id, TaskStatus::Failed, 4)
                .await
                .unwrap()
        );

        let row = db
            .query_one(Statement::from_sql_and_values(
                DatabaseBackend::Sqlite,
                "SELECT status, attempts FROM jobs WHERE id = ?",
                [task_id.into()],
            ))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.try_get_by::<String, _>("status").unwrap(), "processing");
        assert_eq!(row.try_get_by::<i32, _>("attempts").unwrap(), 1);
    }
}
