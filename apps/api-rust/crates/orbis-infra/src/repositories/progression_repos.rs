use async_trait::async_trait;
use chrono::{DateTime, Utc};
use orbis_app::ports::repositories::PromotionRepository;
use orbis_domain::entities::enrollment::Enrollment;
use orbis_domain::entities::progression::{
    ProgressionDetail, ProgressionJob, ProgressionJobStatus, PromotionDecision,
};
use orbis_domain::errors::DomainError;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait,
    QueryFilter, QueryOrder, Set, Statement, TransactionTrait,
};
use std::collections::HashMap;
use uuid::Uuid;

use super::student_repos::enrollment_to_active_model;
use crate::models::{
    academic_period, enrollment, grade,
    jobs::{self, Entity as JobEntity},
    progression_detail::{self, Entity as ProgressionDetailEntity},
    section, student, student_fee,
};

pub struct ProgressionRepoImpl {
    pub db: DatabaseConnection,
}

#[async_trait]
impl PromotionRepository for ProgressionRepoImpl {
    async fn find_job_by_id(&self, job_id: Uuid) -> Result<Option<ProgressionJob>, DomainError> {
        let model = JobEntity::find_by_id(job_id)
            .filter(jobs::Column::JobType.eq(jobs::STUDENT_PROGRESSION_JOB_TYPE))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        model.map(map_job_model).transpose()
    }

    async fn find_jobs_by_org(&self, org_id: Uuid) -> Result<Vec<ProgressionJob>, DomainError> {
        let models = JobEntity::find()
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.eq(jobs::STUDENT_PROGRESSION_JOB_TYPE))
            .order_by_desc(jobs::Column::CreatedAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        models.into_iter().map(map_job_model).collect()
    }

    async fn find_details_by_job(
        &self,
        job_id: Uuid,
    ) -> Result<Vec<ProgressionDetail>, DomainError> {
        let models = ProgressionDetailEntity::find()
            .filter(progression_detail::Column::JobId.eq(job_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| ProgressionDetail {
                id: m.id,
                job_id: m.job_id,
                student_id: m.student_id,
                enrollment_id: m.enrollment_id,
                target_enrollment_id: m.target_enrollment_id,
                source_section_id: m.source_section_id,
                target_section_id: m.target_section_id,
                decision: match m.decision.as_str() {
                    "retain" => PromotionDecision::Retain,
                    "resit_pending" => PromotionDecision::ResitPending,
                    "graduate" => PromotionDecision::Graduate,
                    "exclude" => PromotionDecision::Exclude,
                    _ => PromotionDecision::Promote,
                },
                reason: m.reason,
                manual_override: m.manual_override,
                override_by: m.override_by,
                override_reason: m.override_reason,
                final_gpa: m.final_gpa,
                attendance_rate: m.attendance_rate,
                created_at: m.created_at.into(),
            })
            .collect())
    }

    async fn commit_promotion(
        &self,
        job: &ProgressionJob,
        details: &[ProgressionDetail],
        new_enrollments: &[Enrollment],
    ) -> Result<(), DomainError> {
        let txn = self.db.begin().await.map_err(db_error)?;
        let target_period = job
            .target_period_id
            .ok_or_else(|| DomainError::Validation("Promotion requires a target period".into()))?;
        let periods = academic_period::Entity::find()
            .filter(academic_period::Column::OrgId.eq(job.org_id))
            .filter(academic_period::Column::Id.is_in([job.source_period_id, target_period]))
            .all(&txn)
            .await
            .map_err(db_error)?;
        if periods.len() != 2 {
            return Err(DomainError::NotFound("Promotion period not found".into()));
        }
        if let Some(target) = periods.iter().find(|p| p.id == target_period) {
            if target.is_locked || target.status == "archived" {
                return Err(DomainError::BusinessRule(
                    "Target period is locked or archived and cannot receive enrollments".into(),
                ));
            }
        }

        // Group source enrollments by target status so updates run in batches instead of N+1 queries.
        let mut promote_enrollment_ids = Vec::new();
        let mut retain_enrollment_ids = Vec::new();
        let mut graduate_enrollment_ids = Vec::new();
        let mut graduate_student_ids = Vec::new();

        for detail in details {
            match detail.decision {
                PromotionDecision::Promote => promote_enrollment_ids.push(detail.enrollment_id),
                PromotionDecision::Retain => retain_enrollment_ids.push(detail.enrollment_id),
                PromotionDecision::ResitPending => {
                    return Err(DomainError::BusinessRule(
                        "Cannot commit promotion for students with pending resit exams (resit_pending)".into(),
                    ));
                }
                PromotionDecision::Graduate => {
                    graduate_enrollment_ids.push(detail.enrollment_id);
                    graduate_student_ids.push(detail.student_id);
                }
                PromotionDecision::Exclude => {}
            }
        }

        let terminal_statuses = [
            "completed",
            "failed",
            "graduated",
            "withdrawn",
            "transferred",
        ];
        for (ids, new_status) in [
            (&promote_enrollment_ids, "completed"),
            (&retain_enrollment_ids, "failed"),
            (&graduate_enrollment_ids, "graduated"),
        ] {
            if ids.is_empty() {
                continue;
            }
            for batch in ids.chunks(200) {
                let updated = enrollment::Entity::update_many()
                    .set(enrollment::ActiveModel {
                        status: Set(new_status.into()),
                        updated_at: Set(job.updated_at.into()),
                        ..Default::default()
                    })
                    .filter(enrollment::Column::Id.is_in(batch.iter().copied()))
                    .filter(enrollment::Column::OrgId.eq(job.org_id))
                    .filter(enrollment::Column::PeriodId.eq(job.source_period_id))
                    .filter(enrollment::Column::Status.is_not_in(terminal_statuses))
                    .exec(&txn)
                    .await
                    .map_err(db_error)?;
                if updated.rows_affected as usize != batch.len() {
                    return Err(DomainError::Validation(
                        "One or more source enrollments are missing or already finalized".into(),
                    ));
                }
            }
        }

        if !graduate_student_ids.is_empty() {
            for batch in graduate_student_ids.chunks(200) {
                let updated = student::Entity::update_many()
                    .set(student::ActiveModel {
                        status: Set("graduated".into()),
                        graduated_at: Set(Some(job.updated_at.into())),
                        updated_at: Set(job.updated_at.into()),
                        ..Default::default()
                    })
                    .filter(student::Column::Id.is_in(batch.iter().copied()))
                    .filter(student::Column::OrgId.eq(job.org_id))
                    .filter(student::Column::IsDeleted.eq(false))
                    .exec(&txn)
                    .await
                    .map_err(db_error)?;
                if updated.rows_affected as usize != batch.len() {
                    return Err(DomainError::NotFound(
                        "One or more graduating students were not found".into(),
                    ));
                }
            }
        }

        // Prevent duplicate active/pending enrollments in target_period_id.
        if !new_enrollments.is_empty() {
            let target_student_ids: Vec<Uuid> =
                new_enrollments.iter().map(|e| e.student_id).collect();
            for batch in target_student_ids.chunks(200) {
                let existing = enrollment::Entity::find()
                    .filter(enrollment::Column::OrgId.eq(job.org_id))
                    .filter(enrollment::Column::PeriodId.eq(target_period))
                    .filter(enrollment::Column::StudentId.is_in(batch.iter().copied()))
                    .filter(enrollment::Column::Status.is_in(["active", "pending_approval"]))
                    .all(&txn)
                    .await
                    .map_err(db_error)?;
                if !existing.is_empty() {
                    return Err(DomainError::Conflict(format!(
                        "{} student(s) already have an active enrollment in the target period",
                        existing.len()
                    )));
                }
            }
        }

        // Validate target sections exist, are active, and have capacity for incoming students.
        let mut incoming_per_section: HashMap<Uuid, usize> = HashMap::new();
        for enrollment in new_enrollments {
            if let Some(sec_id) = enrollment.section_id {
                *incoming_per_section.entry(sec_id).or_default() += 1;
            }
        }
        if !incoming_per_section.is_empty() {
            let section_ids: Vec<Uuid> = incoming_per_section.keys().copied().collect();
            let sections = section::Entity::find()
                .filter(section::Column::OrgId.eq(job.org_id))
                .filter(section::Column::IsDeleted.eq(false))
                .filter(section::Column::IsActive.eq(true))
                .filter(section::Column::Id.is_in(section_ids.iter().copied()))
                .all(&txn)
                .await
                .map_err(db_error)?;
            if sections.len() != section_ids.len() {
                return Err(DomainError::NotFound(
                    "One or more target sections were not found or are inactive".into(),
                ));
            }
            let existing_target_enrollments = enrollment::Entity::find()
                .filter(enrollment::Column::OrgId.eq(job.org_id))
                .filter(enrollment::Column::PeriodId.eq(target_period))
                .filter(enrollment::Column::SectionId.is_in(section_ids))
                .filter(enrollment::Column::Status.is_in(["active", "pending_approval"]))
                .all(&txn)
                .await
                .map_err(db_error)?;
            let mut current_per_section: HashMap<Uuid, usize> = HashMap::new();
            for existing in existing_target_enrollments {
                if let Some(sec_id) = existing.section_id {
                    *current_per_section.entry(sec_id).or_default() += 1;
                }
            }
            for sec in sections {
                if let Some(cap) = sec.capacity.filter(|c| *c > 0) {
                    let current = current_per_section.get(&sec.id).copied().unwrap_or(0);
                    let incoming = incoming_per_section.get(&sec.id).copied().unwrap_or(0);
                    if current + incoming > cap as usize {
                        return Err(DomainError::BusinessRule(format!(
                            "Target section '{}' capacity ({}) would be exceeded ({}/{})",
                            sec.name,
                            cap,
                            current + incoming,
                            cap
                        )));
                    }
                }
            }
        }

        for batch in new_enrollments.chunks(100) {
            enrollment::Entity::insert_many(batch.iter().map(enrollment_to_active_model))
                .exec(&txn)
                .await
                .map_err(db_error)?;
        }
        job_model(job).insert(&txn).await.map_err(db_error)?;
        for batch in details.chunks(100) {
            ProgressionDetailEntity::insert_many(batch.iter().map(detail_model))
                .exec(&txn)
                .await
                .map_err(db_error)?;
        }
        txn.commit().await.map_err(db_error)
    }

    async fn rollback_promotion(
        &self,
        job_id: Uuid,
        org_id: Uuid,
        updated_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<ProgressionJob, DomainError> {
        let txn = self.db.begin().await.map_err(db_error)?;
        let Some(job_row) = JobEntity::find_by_id(job_id)
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.eq(jobs::STUDENT_PROGRESSION_JOB_TYPE))
            .one(&txn)
            .await
            .map_err(db_error)?
        else {
            return Err(DomainError::NotFound("Promotion job not found".into()));
        };
        let progression_job = map_job_model(job_row.clone())?;
        if progression_job.status != ProgressionJobStatus::Completed {
            return Err(DomainError::Conflict(format!(
                "Only completed promotion jobs can be rolled back (current status: {:?})",
                progression_job.status
            )));
        }

        let mut rolled_back_result = job_row.result.clone();
        if let Some(obj) = rolled_back_result.as_object_mut() {
            obj.insert(
                "progression_status".to_string(),
                serde_json::Value::String("rolled_back".to_string()),
            );
        }
        let updated = txn
            .execute(Statement::from_sql_and_values(
                txn.get_database_backend(),
                "UPDATE jobs SET result = $3, updated_at = $4 \
                 WHERE id = $1 AND org_id = $2 AND job_type = $5 \
                   AND result->>'progression_status' = 'completed'",
                vec![
                    job_id.into(),
                    org_id.into(),
                    rolled_back_result.into(),
                    updated_at.into(),
                    jobs::STUDENT_PROGRESSION_JOB_TYPE.into(),
                ],
            ))
            .await
            .map_err(db_error)?;
        if updated.rows_affected() != 1 {
            return Err(DomainError::ConcurrencyConflict(
                "Promotion job was already rolled back".into(),
            ));
        }

        let details = ProgressionDetailEntity::find()
            .filter(progression_detail::Column::JobId.eq(job_id))
            .all(&txn)
            .await
            .map_err(db_error)?;

        let mut restore_enrollment_ids = Vec::new();
        let mut target_enrollment_ids = Vec::new();
        let mut legacy_target_student_ids = Vec::new();
        let mut revert_graduated_student_ids = Vec::new();
        for detail in &details {
            match detail.decision.as_str() {
                "promote" | "retain" => {
                    restore_enrollment_ids.push(detail.enrollment_id);
                    if let Some(target_enrollment_id) = detail.target_enrollment_id {
                        target_enrollment_ids.push(target_enrollment_id);
                    } else {
                        legacy_target_student_ids.push(detail.student_id);
                    }
                }
                "graduate" => {
                    restore_enrollment_ids.push(detail.enrollment_id);
                    revert_graduated_student_ids.push(detail.student_id);
                }
                _ => {}
            }
        }

        if let Some(target_period_id) = progression_job.target_period_id {
            if !target_enrollment_ids.is_empty() || !legacy_target_student_ids.is_empty() {
                let mut target_scope = Condition::any();
                if !target_enrollment_ids.is_empty() {
                    target_scope = target_scope
                        .add(enrollment::Column::Id.is_in(target_enrollment_ids.iter().copied()));
                }
                if !legacy_target_student_ids.is_empty() {
                    target_scope = target_scope.add(
                        enrollment::Column::StudentId
                            .is_in(legacy_target_student_ids.iter().copied()),
                    );
                }
                let target_enrollments = enrollment::Entity::find()
                    .filter(enrollment::Column::OrgId.eq(org_id))
                    .filter(enrollment::Column::PeriodId.eq(target_period_id))
                    .filter(target_scope)
                    .filter(enrollment::Column::EnrollmentType.is_in(["promotion", "repeat"]))
                    .all(&txn)
                    .await
                    .map_err(db_error)?;

                let target_enr_ids: Vec<Uuid> = target_enrollments.iter().map(|e| e.id).collect();
                if !target_enr_ids.is_empty() {
                    let has_grades = grade::Entity::find()
                        .filter(grade::Column::OrgId.eq(org_id))
                        .filter(grade::Column::EnrollmentId.is_in(target_enr_ids.iter().copied()))
                        .one(&txn)
                        .await
                        .map_err(db_error)?
                        .is_some();
                    if has_grades {
                        return Err(DomainError::BusinessRule(
                            "Cannot rollback promotion because grades have already been recorded in the target period".into(),
                        ));
                    }

                    let active_fees = student_fee::Entity::find()
                        .filter(student_fee::Column::OrgId.eq(org_id))
                        .filter(
                            student_fee::Column::EnrollmentId.is_in(target_enr_ids.iter().copied()),
                        )
                        .filter(student_fee::Column::Status.ne("cancelled"))
                        .all(&txn)
                        .await
                        .map_err(db_error)?;
                    if active_fees
                        .iter()
                        .any(|f| f.paid_amount.unwrap_or_default() > rust_decimal::Decimal::ZERO)
                    {
                        return Err(DomainError::BusinessRule(
                            "Cannot rollback promotion because payments have been applied to target period fees".into(),
                        ));
                    }
                    if !active_fees.is_empty() {
                        return Err(DomainError::BusinessRule(
                            "Cannot rollback promotion while target period fees are active; cancel target fees first".into(),
                        ));
                    }

                    enrollment::Entity::delete_many()
                        .filter(enrollment::Column::Id.is_in(target_enr_ids))
                        .filter(enrollment::Column::OrgId.eq(org_id))
                        .exec(&txn)
                        .await
                        .map_err(db_error)?;
                }
            }
        }

        if !restore_enrollment_ids.is_empty() {
            for batch in restore_enrollment_ids.chunks(200) {
                enrollment::Entity::update_many()
                    .set(enrollment::ActiveModel {
                        status: Set("active".into()),
                        updated_at: Set(updated_at.into()),
                        ..Default::default()
                    })
                    .filter(enrollment::Column::Id.is_in(batch.iter().copied()))
                    .filter(enrollment::Column::OrgId.eq(org_id))
                    .filter(enrollment::Column::PeriodId.eq(progression_job.source_period_id))
                    .exec(&txn)
                    .await
                    .map_err(db_error)?;
            }
        }

        if !revert_graduated_student_ids.is_empty() {
            for batch in revert_graduated_student_ids.chunks(200) {
                student::Entity::update_many()
                    .set(student::ActiveModel {
                        status: Set("active".into()),
                        graduated_at: Set(None),
                        updated_at: Set(updated_at.into()),
                        ..Default::default()
                    })
                    .filter(student::Column::Id.is_in(batch.iter().copied()))
                    .filter(student::Column::OrgId.eq(org_id))
                    .filter(student::Column::Status.eq("graduated"))
                    .exec(&txn)
                    .await
                    .map_err(db_error)?;
            }
        }

        txn.commit().await.map_err(db_error)?;

        let mut job = progression_job;
        job.status = ProgressionJobStatus::RolledBack;
        job.updated_at = updated_at;
        Ok(job)
    }

    async fn save_job(&self, job: &ProgressionJob) -> Result<(), DomainError> {
        let active = job_model(job);

        if JobEntity::find_by_id(job.id)
            .filter(jobs::Column::JobType.eq(jobs::STUDENT_PROGRESSION_JOB_TYPE))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
            active.update(&self.db).await.map_err(db_error)?;
        } else {
            if JobEntity::find_by_id(job.id)
                .one(&self.db)
                .await
                .map_err(db_error)?
                .is_some()
            {
                return Err(DomainError::Conflict(
                    "Job identifier belongs to a different job type".into(),
                ));
            }
            active.insert(&self.db).await.map_err(db_error)?;
        }
        Ok(())
    }

    async fn save_detail(&self, detail: &ProgressionDetail) -> Result<(), DomainError> {
        let active = detail_model(detail);

        if ProgressionDetailEntity::find_by_id(detail.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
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

    async fn save_details(&self, details: &[ProgressionDetail]) -> Result<(), DomainError> {
        for detail in details {
            self.save_detail(detail).await?;
        }
        Ok(())
    }
}

fn map_job_model(model: jobs::Model) -> Result<ProgressionJob, DomainError> {
    let parse_uuid = |key: &str| {
        model
            .payload
            .get(key)
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| DomainError::Internal(format!("Progression job is missing {key}")))
            .and_then(|value| {
                Uuid::parse_str(value).map_err(|error| {
                    DomainError::Internal(format!("Invalid progression job {key}: {error}"))
                })
            })
    };
    let parse_optional_uuid = |key: &str| -> Result<Option<Uuid>, DomainError> {
        model
            .payload
            .get(key)
            .filter(|value| !value.is_null())
            .and_then(serde_json::Value::as_str)
            .map(|value| {
                Uuid::parse_str(value).map_err(|error| {
                    DomainError::Internal(format!("Invalid progression job {key}: {error}"))
                })
            })
            .transpose()
    };
    let count = |key: &str| -> u32 {
        model
            .result
            .get(key)
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .unwrap_or_default()
    };
    let status = match model
        .result
        .get("progression_status")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(model.status.as_str())
    {
        "preview_ready" => ProgressionJobStatus::PreviewReady,
        "processing" | "executing" => ProgressionJobStatus::Executing,
        "completed" => ProgressionJobStatus::Completed,
        "failed" => ProgressionJobStatus::Failed,
        "rolled_back" => ProgressionJobStatus::RolledBack,
        _ => ProgressionJobStatus::Draft,
    };
    Ok(ProgressionJob {
        id: model.id,
        org_id: model.org_id,
        source_period_id: parse_uuid("source_period_id")?,
        target_period_id: parse_optional_uuid("target_period_id")?,
        name: model
            .payload
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Student progression")
            .to_owned(),
        status,
        total_students: count("total_students"),
        promoted_count: count("promoted_count"),
        retained_count: count("retained_count"),
        graduated_count: count("graduated_count"),
        excluded_count: count("excluded_count"),
        executed_by: model
            .payload
            .get("executed_by")
            .and_then(serde_json::Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
            .or(model.requested_by),
        executed_at: model
            .payload
            .get("executed_at")
            .and_then(serde_json::Value::as_str)
            .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
            .map(|value| value.with_timezone(&Utc)),
        created_at: model.created_at.into(),
        updated_at: model.updated_at.into(),
    })
}

fn job_model(job: &ProgressionJob) -> jobs::ActiveModel {
    let now = job.updated_at;
    jobs::ActiveModel {
        id: Set(job.id),
        org_id: Set(job.org_id),
        job_type: Set(jobs::STUDENT_PROGRESSION_JOB_TYPE.to_owned()),
        status: Set(match job.status {
            ProgressionJobStatus::Failed => "failed".into(),
            ProgressionJobStatus::Draft | ProgressionJobStatus::PreviewReady => "pending".into(),
            ProgressionJobStatus::Executing => "processing".into(),
            ProgressionJobStatus::Completed | ProgressionJobStatus::RolledBack => {
                "completed".into()
            }
        }),
        payload: Set(serde_json::json!({
            "source_period_id": job.source_period_id,
            "target_period_id": job.target_period_id,
            "name": job.name,
            "executed_by": job.executed_by,
            "executed_at": job.executed_at,
        })),
        result: Set(serde_json::json!({
            "progression_status": match job.status {
                ProgressionJobStatus::Draft => "draft",
                ProgressionJobStatus::PreviewReady => "preview_ready",
                ProgressionJobStatus::Executing => "executing",
                ProgressionJobStatus::Completed => "completed",
                ProgressionJobStatus::Failed => "failed",
                ProgressionJobStatus::RolledBack => "rolled_back",
            },
            "total_students": job.total_students,
            "promoted_count": job.promoted_count,
            "retained_count": job.retained_count,
            "graduated_count": job.graduated_count,
            "excluded_count": job.excluded_count,
        })),
        progress: Set(
            if matches!(
                job.status,
                ProgressionJobStatus::Completed | ProgressionJobStatus::RolledBack
            ) {
                100
            } else {
                0
            },
        ),
        attempts: Set(1),
        max_attempts: Set(1),
        requested_by: Set(job.executed_by),
        idempotency_key: Set(None),
        scheduled_at: Set(None),
        started_at: Set(Some(job.created_at.into())),
        heartbeat_at: Set(None),
        completed_at: Set(Some(job.executed_at.unwrap_or(now).into())),
        error_message: Set(None),
        created_at: Set(job.created_at.into()),
        updated_at: Set(job.updated_at.into()),
    }
}

fn detail_model(detail: &ProgressionDetail) -> progression_detail::ActiveModel {
    progression_detail::ActiveModel {
        id: Set(detail.id),
        job_id: Set(detail.job_id),
        student_id: Set(detail.student_id),
        enrollment_id: Set(detail.enrollment_id),
        target_enrollment_id: Set(detail.target_enrollment_id),
        source_section_id: Set(detail.source_section_id),
        target_section_id: Set(detail.target_section_id),
        decision: Set(detail.decision.to_string()),
        reason: Set(detail.reason.clone()),
        manual_override: Set(detail.manual_override),
        override_by: Set(detail.override_by),
        override_reason: Set(detail.override_reason.clone()),
        final_gpa: Set(detail.final_gpa),
        attendance_rate: Set(detail.attendance_rate),
        created_at: Set(detail.created_at.into()),
    }
}

fn db_error(error: sea_orm::DbErr) -> DomainError {
    DomainError::Internal(error.to_string())
}
