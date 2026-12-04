use async_trait::async_trait;
use chrono::Utc;
use orbis_app::ports::repositories::GradeImportRepository;
use orbis_domain::entities::grade_import::{
    GradeImportJob as DomainGradeImportJob, GradeImportRow as DomainGradeImportRow,
    GradeImportStatus,
};
use orbis_domain::errors::DomainError;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set, Statement, TransactionTrait,
};
use uuid::Uuid;

use crate::models::{grade_import_row, jobs};
use crate::repositories::assessment_repos::AssessmentRepoImpl;
use crate::repositories::job_persistence::{NewJob, insert_job};

fn payload_uuid(payload: &serde_json::Value, key: &str) -> Option<Uuid> {
    payload
        .get(key)
        .and_then(serde_json::Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
}

fn map_job(model: jobs::Model) -> Result<DomainGradeImportJob, DomainError> {
    let payload = model.payload;
    let uuid = |key: &str| {
        payload_uuid(&payload, key).ok_or_else(|| {
            DomainError::Internal(format!("Grade import job payload is missing {key}"))
        })
    };
    let status = match model.status.as_str() {
        "completed" => GradeImportStatus::Committed,
        "approved" => GradeImportStatus::Approved,
        "failed" | "cancelled" => GradeImportStatus::Rejected,
        _ => GradeImportStatus::Staged,
    };
    Ok(DomainGradeImportJob {
        id: model.id,
        org_id: model.org_id,
        period_id: uuid("period_id")?,
        section_subject_id: uuid("section_subject_id")?,
        component_code: payload
            .get("component_code")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        component_id: payload_uuid(&payload, "component_id"),
        is_final: payload
            .get("is_final")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        is_secret_marking: payload
            .get("is_secret_marking")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        secret_schedule_id: payload_uuid(&payload, "secret_schedule_id"),
        status,
        row_count: payload
            .get("row_count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_default() as usize,
        valid_count: payload
            .get("valid_count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_default() as usize,
        rejected_count: payload
            .get("rejected_count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_default() as usize,
        commit_error: model.error_message,
        source_file_name: payload
            .get("source_file_name")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        source_file_sha256: payload
            .get("source_file_sha256")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        approved_by: payload_uuid(&payload, "approved_by"),
        approved_at: model
            .result
            .get("approved_at")
            .and_then(serde_json::Value::as_str)
            .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
            .map(|value| value.with_timezone(&Utc)),
        created_by: model.requested_by,
        created_at: model.created_at.with_timezone(&Utc),
        committed_at: if status == GradeImportStatus::Committed {
            model.completed_at.map(|date| date.with_timezone(&Utc))
        } else {
            None
        },
    })
}

fn map_row(model: grade_import_row::Model) -> DomainGradeImportRow {
    DomainGradeImportRow {
        id: model.id,
        job_id: model.job_id,
        row_number: model.row_number.max(0) as u32,
        student_number: model.student_number,
        student_id: model.student_id,
        enrollment_id: model.enrollment_id,
        score: model.score,
        max_score: model.max_score,
        is_absent: model.is_absent,
        is_excused: model.is_excused,
        is_exempt: model.is_exempt,
        is_deprived: model.is_deprived,
        notes: model.notes,
        errors: serde_json::from_str(&model.errors_json).unwrap_or_else(|_| {
            vec!["Stored import row error details could not be decoded".into()]
        }),
        grade_id: model.grade_id,
    }
}

#[async_trait]
impl GradeImportRepository for AssessmentRepoImpl {
    async fn create(
        &self,
        job: &DomainGradeImportJob,
        rows: &[DomainGradeImportRow],
    ) -> Result<(), DomainError> {
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let now = Utc::now();
        let status = match job.status {
            GradeImportStatus::Staged => "awaiting_commit",
            GradeImportStatus::Approved => "approved",
            GradeImportStatus::Committed => "completed",
            GradeImportStatus::Rejected => "failed",
        };
        insert_job(
            &transaction,
            NewJob {
                id: job.id,
                org_id: job.org_id,
                job_type: if job.is_secret_marking {
                    jobs::SECRET_GRADE_IMPORT_JOB_TYPE.into()
                } else {
                    jobs::GRADE_IMPORT_JOB_TYPE.into()
                },
                status: status.into(),
                payload: serde_json::json!({
                    "period_id": job.period_id,
                    "section_subject_id": job.section_subject_id,
                    "component_code": job.component_code,
                    "component_id": job.component_id,
                    "is_final": job.is_final,
                    "is_secret_marking": job.is_secret_marking,
                    "secret_schedule_id": job.secret_schedule_id,
                    "row_count": job.row_count,
                    "valid_count": job.valid_count,
                    "rejected_count": job.rejected_count,
                "source_file_name": job.source_file_name,
                "source_file_sha256": job.source_file_sha256,
                    "approved_by": job.approved_by,
                }),
                result: serde_json::json!({
                    "approved_at": job.approved_at.map(|value| value.to_rfc3339()),
                }),
                progress: 100,
                attempts: 0,
                max_attempts: 1,
                requested_by: job.created_by,
                idempotency_key: None,
                scheduled_at: None,
                started_at: None,
                heartbeat_at: None,
                completed_at: job.committed_at,
                error_message: job.commit_error.clone(),
                created_at: job.created_at,
                updated_at: now,
            },
        )
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;

        for chunk in rows.chunks(40) {
            let active_rows = chunk.iter().map(|row| {
                let errors_json =
                    serde_json::to_string(&row.errors).unwrap_or_else(|_| "[]".into());
                grade_import_row::ActiveModel {
                    id: Set(row.id),
                    org_id: Set(job.org_id),
                    job_id: Set(row.job_id),
                    row_number: Set(row.row_number as i32),
                    student_number: Set(row.student_number.clone()),
                    student_id: Set(row.student_id),
                    enrollment_id: Set(row.enrollment_id),
                    score: Set(row.score),
                    max_score: Set(row.max_score),
                    is_absent: Set(row.is_absent),
                    is_excused: Set(row.is_excused),
                    is_exempt: Set(row.is_exempt),
                    is_deprived: Set(row.is_deprived),
                    notes: Set(row.notes.clone()),
                    errors_json: Set(errors_json),
                    grade_id: Set(row.grade_id),
                }
            });
            grade_import_row::Entity::insert_many(active_rows)
                .exec(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
        }
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(())
    }

    async fn find_job(
        &self,
        org_id: Uuid,
        job_id: Uuid,
    ) -> Result<Option<DomainGradeImportJob>, DomainError> {
        let model = jobs::Entity::find_by_id(job_id)
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.is_in([
                jobs::GRADE_IMPORT_JOB_TYPE,
                jobs::SECRET_GRADE_IMPORT_JOB_TYPE,
            ]))
            .one(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        model.map(map_job).transpose()
    }

    async fn find_rows(
        &self,
        org_id: Uuid,
        job_id: Uuid,
    ) -> Result<Vec<DomainGradeImportRow>, DomainError> {
        let parent = jobs::Entity::find_by_id(job_id)
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.is_in([
                jobs::GRADE_IMPORT_JOB_TYPE,
                jobs::SECRET_GRADE_IMPORT_JOB_TYPE,
            ]))
            .one(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if parent.is_none() {
            return Err(DomainError::NotFound("Grade import job not found".into()));
        }
        let models = grade_import_row::Entity::find()
            .filter(grade_import_row::Column::OrgId.eq(org_id))
            .filter(grade_import_row::Column::JobId.eq(job_id))
            .order_by_asc(grade_import_row::Column::RowNumber)
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models.into_iter().map(map_row).collect())
    }

    async fn update_status(
        &self,
        org_id: Uuid,
        job_id: Uuid,
        expected_status: GradeImportStatus,
        status: GradeImportStatus,
        commit_error: Option<String>,
        committed_at: Option<chrono::DateTime<Utc>>,
        grade_ids: &[Uuid],
    ) -> Result<(), DomainError> {
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let model = jobs::Entity::find_by_id(job_id)
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.is_in([
                jobs::GRADE_IMPORT_JOB_TYPE,
                jobs::SECRET_GRADE_IMPORT_JOB_TYPE,
            ]))
            .lock_exclusive()
            .one(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Grade import job not found".into()))?;
        let expected_persisted_status = match expected_status {
            GradeImportStatus::Staged => "awaiting_commit",
            GradeImportStatus::Approved => "approved",
            GradeImportStatus::Committed => "completed",
            GradeImportStatus::Rejected => "failed",
        };
        if model.status != expected_persisted_status {
            return Err(DomainError::Conflict(
                "Grade import job status changed before the update".into(),
            ));
        }
        let mut active: jobs::ActiveModel = model.into();
        let persisted_status = match status {
            GradeImportStatus::Staged => "awaiting_commit",
            GradeImportStatus::Approved => "approved",
            GradeImportStatus::Committed => "completed",
            GradeImportStatus::Rejected => "failed",
        };
        active.status = Set(persisted_status.into());
        active.error_message = Set(commit_error);
        active.completed_at = Set(match status {
            GradeImportStatus::Staged | GradeImportStatus::Approved => None,
            GradeImportStatus::Committed | GradeImportStatus::Rejected => {
                Some(committed_at.unwrap_or_else(Utc::now).into())
            }
        });
        active.updated_at = Set(Utc::now().into());
        active.progress = Set(100);
        active
            .update(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;

        if !grade_ids.is_empty() {
            let rows = grade_import_row::Entity::find()
                .filter(grade_import_row::Column::OrgId.eq(org_id))
                .filter(grade_import_row::Column::JobId.eq(job_id))
                .order_by_asc(grade_import_row::Column::RowNumber)
                .all(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if rows.len() != grade_ids.len() {
                return Err(DomainError::Internal(
                    "Grade import row count changed before commit".into(),
                ));
            }
            for (row, grade_id) in rows.into_iter().zip(grade_ids.iter().copied()) {
                grade_import_row::ActiveModel {
                    id: Set(row.id),
                    grade_id: Set(Some(grade_id)),
                    ..Default::default()
                }
                .update(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            }
        }
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(())
    }

    async fn approve_secret_job(
        &self,
        org_id: Uuid,
        job_id: Uuid,
        approver_id: Uuid,
    ) -> Result<(), DomainError> {
        let now = Utc::now();
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT payload, result FROM jobs WHERE id = $1 AND org_id = $2 AND job_type = $3 AND status = 'awaiting_commit'",
                vec![
                    job_id.into(),
                    org_id.into(),
                    jobs::SECRET_GRADE_IMPORT_JOB_TYPE.into(),
                ],
            ))
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let Some(row) = row else {
            return Err(DomainError::NotFound(
                "Secret grade import job not found or already processed".into(),
            ));
        };
        let mut payload = row
            .try_get::<Option<serde_json::Value>>("", "payload")
            .ok()
            .flatten()
            .unwrap_or_else(|| serde_json::json!({}));
        if let Some(obj) = payload.as_object_mut() {
            obj.insert(
                "approved_by".to_string(),
                serde_json::Value::String(approver_id.to_string()),
            );
        }
        let mut job_result = row
            .try_get::<Option<serde_json::Value>>("", "result")
            .ok()
            .flatten()
            .unwrap_or_else(|| serde_json::json!({}));
        if let Some(obj) = job_result.as_object_mut() {
            obj.insert(
                "approved_at".to_string(),
                serde_json::Value::String(now.to_rfc3339()),
            );
        }
        let result = self
            .db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE jobs \
                 SET status = 'approved', \
                     payload = $3, \
                     result = $4, \
                     updated_at = $5 \
                 WHERE id = $1 AND org_id = $2 AND job_type = $6 AND status = 'awaiting_commit'",
                vec![
                    job_id.into(),
                    org_id.into(),
                    payload.into(),
                    job_result.into(),
                    now.into(),
                    jobs::SECRET_GRADE_IMPORT_JOB_TYPE.into(),
                ],
            ))
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if result.rows_affected() != 1 {
            return Err(DomainError::Conflict(
                "Secret-grade job is not awaiting approval".into(),
            ));
        }
        Ok(())
    }
}
