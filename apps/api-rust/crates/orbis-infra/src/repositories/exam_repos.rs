use async_trait::async_trait;
use chrono::Utc;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::{
    ExamProctorRepository, ExamScheduleRepository, ExamSessionRepository, SeatingNumberRepository,
    SecretNumberRepository,
};
use orbis_domain::entities::exam_proctor::ExamProctor as DomainExamProctor;
use orbis_domain::entities::exam_schedule::ExamSchedule as DomainExamSchedule;
use orbis_domain::entities::exam_session::{ControlPolicy, ExamSession as DomainExamSession};
use orbis_domain::entities::seating_number::SeatingNumber as DomainSeatingNumber;
use orbis_domain::entities::secret_number::SecretNumber as DomainSecretNumber;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    PaginatorTrait, QueryFilter, QuerySelect, Set, TransactionTrait,
};
use std::collections::HashSet;
use uuid::Uuid;

use crate::models::{
    employee::{self, Entity as EmployeeEntity},
    exam_proctor::{self, Entity as ExamProctorEntity},
    exam_schedule::{self, Entity as ExamScheduleEntity},
    exam_session::{self, Entity as ExamSessionEntity},
    room::{self, Entity as RoomEntity},
    seating_number::{self, Entity as SeatingNumberEntity},
    secret_number::{self, Entity as SecretNumberEntity},
    student::{self, Entity as StudentEntity},
};

pub struct ExamRepoImpl {
    pub db: DatabaseConnection,
}

async fn require_session_in_tenant<C: ConnectionTrait>(
    connection: &C,
    ctx: &RequestContext,
    session_id: Uuid,
) -> Result<exam_session::Model, DomainError> {
    ExamSessionEntity::find_by_id(session_id)
        .filter(exam_session::Column::OrgId.eq(ctx.tenant_id))
        .one(connection)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?
        .ok_or_else(|| DomainError::NotFound("Exam session not found".into()))
}

async fn require_schedule_in_tenant<C: ConnectionTrait>(
    connection: &C,
    ctx: &RequestContext,
    schedule_id: Uuid,
) -> Result<(exam_schedule::Model, exam_session::Model), DomainError> {
    let schedule = ExamScheduleEntity::find_by_id(schedule_id)
        .one(connection)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?
        .ok_or_else(|| DomainError::NotFound("Exam schedule not found".into()))?;
    let session = require_session_in_tenant(connection, ctx, schedule.exam_session_id).await?;
    Ok((schedule, session))
}

async fn validate_students_in_tenant<C: ConnectionTrait>(
    connection: &C,
    ctx: &RequestContext,
    student_ids: &[Uuid],
) -> Result<(), DomainError> {
    for ids in student_ids.chunks(500) {
        let count = StudentEntity::find()
            .select_only()
            .column(student::Column::Id)
            .filter(student::Column::OrgId.eq(ctx.tenant_id))
            .filter(student::Column::Id.is_in(ids.iter().copied()))
            .count(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if count != ids.len() as u64 {
            return Err(DomainError::Validation(
                "Exam assignments require students in the same organization".into(),
            ));
        }
    }
    Ok(())
}

async fn validate_rooms_in_tenant<C: ConnectionTrait>(
    connection: &C,
    ctx: &RequestContext,
    room_ids: &[Uuid],
) -> Result<(), DomainError> {
    for ids in room_ids.chunks(500) {
        let count = RoomEntity::find()
            .select_only()
            .column(room::Column::Id)
            .filter(room::Column::OrgId.eq(ctx.tenant_id))
            .filter(room::Column::Id.is_in(ids.iter().copied()))
            .count(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if count != ids.len() as u64 {
            return Err(DomainError::Validation(
                "Exam rooms must belong to the same organization".into(),
            ));
        }
    }
    Ok(())
}

fn session_from_model(m: exam_session::Model) -> DomainExamSession {
    let control_policy = ControlPolicy::from_json_value(Some(&m.control_policy));
    DomainExamSession {
        id: m.id,
        org_id: m.org_id,
        period_id: m.period_id,
        name: m.name,
        name_ar: m.name_ar,
        session_type: m.session_type,
        start_date: m.start_date,
        end_date: m.end_date,
        status: m.status,
        institution_scope: m.institution_scope,
        control_policy,
        seating_locked: m.seating_locked,
        secrets_locked: m.secrets_locked,
        grades_approved_at: m.grades_approved_at,
        grades_approved_by: m.grades_approved_by,
        results_published_at: m.results_published_at,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn schedule_from_model(m: exam_schedule::Model) -> DomainExamSchedule {
    DomainExamSchedule {
        id: m.id,
        exam_session_id: m.exam_session_id,
        section_subject_id: m.section_subject_id,
        org_id: m.org_id,
        subject_id: m.subject_id,
        grade_level_id: m.grade_level_id,
        section_id: m.section_id,
        exam_date: m.exam_date,
        start_time: m.start_time,
        end_time: m.end_time,
        max_score: m.max_score,
        passing_score: m.passing_score,
        exam_type: m.exam_type,
        component_code: m.component_code,
        notes: m.notes,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn seating_from_model(m: seating_number::Model) -> DomainSeatingNumber {
    DomainSeatingNumber {
        id: m.id,
        exam_session_id: m.exam_session_id,
        student_id: m.student_id,
        seating_number: m.seating_number,
        room_id: m.room_id,
        org_id: m.org_id,
        committee_id: m.committee_id,
        grade_level_id: m.grade_level_id,
        section_id: m.section_id,
        sort_order: m.sort_order,
        is_locked: m.is_locked,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn secret_from_model(m: secret_number::Model) -> DomainSecretNumber {
    DomainSecretNumber {
        id: m.id,
        org_id: m.org_id,
        exam_session_id: m.exam_session_id,
        exam_schedule_id: m.exam_schedule_id,
        student_id: m.student_id,
        secret_number: m.secret_number,
        format: m.format,
        is_delivered: m.is_delivered,
        delivered_at: m.delivered_at,
        delivered_by: m.delivered_by,
        is_locked: m.is_locked,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

#[async_trait]
impl ExamSessionRepository for ExamRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainExamSession>, DomainError> {
        let model = ExamSessionEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(session_from_model))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainExamSession>, DomainError> {
        let models = ExamSessionEntity::find()
            .filter(exam_session::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(session_from_model).collect())
    }

    async fn find_by_period(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<DomainExamSession>, DomainError> {
        let models = ExamSessionEntity::find()
            .filter(exam_session::Column::OrgId.eq(org_id))
            .filter(exam_session::Column::PeriodId.eq(period_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(session_from_model).collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        session: &DomainExamSession,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != session.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let active = exam_session::ActiveModel {
            id: Set(session.id),
            org_id: Set(session.org_id),
            period_id: Set(session.period_id),
            name: Set(session.name.clone()),
            name_ar: Set(session.name_ar.clone()),
            session_type: Set(session.session_type.clone()),
            start_date: Set(session.start_date),
            end_date: Set(session.end_date),
            status: Set(session.status.clone()),
            institution_scope: Set(session.institution_scope.clone()),
            control_policy: Set(session.control_policy.to_json_value()),
            seating_locked: Set(session.seating_locked),
            secrets_locked: Set(session.secrets_locked),
            grades_approved_at: Set(session.grades_approved_at),
            grades_approved_by: Set(session.grades_approved_by),
            results_published_at: Set(session.results_published_at),
            created_at: Set(session.created_at),
            updated_at: Set(session.updated_at),
        };

        let existing = ExamSessionEntity::find_by_id(session.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if existing
            .as_ref()
            .is_some_and(|stored| stored.org_id != session.org_id)
        {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let event = if existing.is_some() {
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::ExamSessionUpdated {
                session_id: session.id,
                org_id: session.org_id,
                timestamp: session.updated_at,
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::ExamSessionCreated {
                session_id: session.id,
                org_id: session.org_id,
                timestamp: session.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            session.org_id,
            "exam_session",
            Some(session.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        session: &DomainExamSession,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != session.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let deleted = ExamSessionEntity::delete_many()
            .filter(exam_session::Column::Id.eq(session.id))
            .filter(exam_session::Column::OrgId.eq(session.org_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Exam session not found".into()));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::ExamSessionDeleted {
                session_id: session.id,
                org_id: session.org_id,
                timestamp: Utc::now(),
            },
            session.org_id,
            "exam_session",
            Some(session.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

#[async_trait]
impl ExamScheduleRepository for ExamRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainExamSchedule>, DomainError> {
        let model = ExamScheduleEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(schedule_from_model))
    }

    async fn find_by_session(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<DomainExamSchedule>, DomainError> {
        use crate::models::{section, section_subject};
        use sea_orm::QueryOrder;

        let models = ExamScheduleEntity::find()
            .filter(exam_schedule::Column::ExamSessionId.eq(session_id))
            .order_by_asc(exam_schedule::Column::ExamDate)
            .order_by_asc(exam_schedule::Column::StartTime)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if models.is_empty() {
            return Ok(Vec::new());
        }

        let ss_ids: Vec<Uuid> = models.iter().filter_map(|m| m.section_subject_id).collect();
        let ss_section_map: std::collections::HashMap<Uuid, Uuid> = if ss_ids.is_empty() {
            std::collections::HashMap::new()
        } else {
            section_subject::Entity::find()
                .filter(section_subject::Column::Id.is_in(ss_ids))
                .all(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?
                .into_iter()
                .map(|ss| (ss.id, ss.section_id))
                .collect()
        };

        let sec_ids: Vec<Uuid> = models
            .iter()
            .filter_map(|m| {
                m.section_id.or_else(|| {
                    m.section_subject_id
                        .and_then(|id| ss_section_map.get(&id).copied())
                })
            })
            .collect();
        let sec_sort_map: std::collections::HashMap<Uuid, (String, String, String)> =
            if sec_ids.is_empty() {
                std::collections::HashMap::new()
            } else {
                section::Entity::find()
                    .filter(section::Column::Id.is_in(sec_ids))
                    .all(&self.db)
                    .await
                    .map_err(|e| DomainError::Internal(e.to_string()))?
                    .into_iter()
                    .map(|s| {
                        (
                            s.id,
                            (
                                s.level.unwrap_or_default(),
                                s.track.unwrap_or_default(),
                                s.code,
                            ),
                        )
                    })
                    .collect()
            };

        let mut schedules: Vec<DomainExamSchedule> =
            models.into_iter().map(schedule_from_model).collect();
        schedules.sort_by(|a, b| {
            let key = |s: &DomainExamSchedule| {
                let sec_id = s.section_id.or_else(|| {
                    s.section_subject_id
                        .and_then(|id| ss_section_map.get(&id).copied())
                });
                let sec_key = sec_id
                    .and_then(|id| sec_sort_map.get(&id))
                    .cloned()
                    .unwrap_or_default();
                (s.exam_date, s.start_time.clone(), sec_key)
            };
            key(a).cmp(&key(b))
        });
        Ok(schedules)
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        schedule: &DomainExamSchedule,
    ) -> Result<(), DomainError> {
        self.save_bulk(ctx, std::slice::from_ref(schedule)).await
    }

    async fn save_bulk(
        &self,
        ctx: &RequestContext,
        schedules: &[DomainExamSchedule],
    ) -> Result<(), DomainError> {
        if schedules.is_empty() {
            return Ok(());
        }
        let session_id = schedules[0].exam_session_id;
        if schedules
            .iter()
            .any(|schedule| schedule.exam_session_id != session_id)
        {
            return Err(DomainError::Validation(
                "Bulk exam schedules must share one session".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let session = require_session_in_tenant(&txn, ctx, session_id).await?;
        for schedule in schedules {
            if let Some(existing) = ExamScheduleEntity::find_by_id(schedule.id)
                .one(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?
            {
                let mut active: exam_schedule::ActiveModel = existing.into();
                active.exam_date = Set(schedule.exam_date);
                active.start_time = Set(schedule.start_time);
                active.end_time = Set(schedule.end_time);
                active.max_score = Set(schedule.max_score);
                active.passing_score = Set(schedule.passing_score);
                active.exam_type = Set(schedule.exam_type.clone());
                active.component_code = Set(schedule.component_code.clone());
                active.notes = Set(schedule.notes.clone());
                active.updated_at = Set(schedule.updated_at);
                active
                    .update(&txn)
                    .await
                    .map_err(|e| DomainError::Internal(e.to_string()))?;
                continue;
            }
            exam_schedule::ActiveModel {
                id: Set(schedule.id),
                exam_session_id: Set(schedule.exam_session_id),
                section_subject_id: Set(schedule.section_subject_id),
                org_id: Set(schedule.org_id.or(Some(session.org_id))),
                subject_id: Set(schedule.subject_id),
                grade_level_id: Set(schedule.grade_level_id),
                section_id: Set(schedule.section_id),
                exam_date: Set(schedule.exam_date),
                start_time: Set(schedule.start_time),
                end_time: Set(schedule.end_time),
                max_score: Set(schedule.max_score),
                passing_score: Set(schedule.passing_score),
                exam_type: Set(schedule.exam_type.clone()),
                component_code: Set(schedule.component_code.clone()),
                notes: Set(schedule.notes.clone()),
                created_at: Set(schedule.created_at),
                updated_at: Set(schedule.updated_at),
            }
            .insert(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
            super::domain_event_persistence::insert_event(
                &txn,
                ctx,
                &DomainEvent::ExamScheduled {
                    schedule_id: schedule.id,
                    session_id: session.id,
                    timestamp: schedule.created_at,
                },
                session.org_id,
                "exam_schedule",
                Some(schedule.id),
                None,
            )
            .await?;
        }
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        schedule: &DomainExamSchedule,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let session = require_session_in_tenant(&txn, ctx, schedule.exam_session_id).await?;
        let deleted = ExamScheduleEntity::delete_many()
            .filter(exam_schedule::Column::Id.eq(schedule.id))
            .filter(exam_schedule::Column::ExamSessionId.eq(schedule.exam_session_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Exam schedule not found".into()));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::ExamScheduleDeleted {
                schedule_id: schedule.id,
                session_id: session.id,
                timestamp: Utc::now(),
            },
            session.org_id,
            "exam_schedule",
            Some(schedule.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

#[async_trait]
impl SeatingNumberRepository for ExamRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainSeatingNumber>, DomainError> {
        let model = SeatingNumberEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(seating_from_model))
    }

    async fn find_by_session(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<DomainSeatingNumber>, DomainError> {
        let models = SeatingNumberEntity::find()
            .filter(seating_number::Column::ExamSessionId.eq(session_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(seating_from_model).collect())
    }

    async fn find_by_session_and_student(
        &self,
        session_id: Uuid,
        student_id: Uuid,
    ) -> Result<Option<DomainSeatingNumber>, DomainError> {
        let model = SeatingNumberEntity::find()
            .filter(seating_number::Column::ExamSessionId.eq(session_id))
            .filter(seating_number::Column::StudentId.eq(student_id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(seating_from_model))
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        seating: &DomainSeatingNumber,
    ) -> Result<(), DomainError> {
        if seating.seating_number.trim().is_empty() {
            return Err(DomainError::Validation(
                "Seating number cannot be empty".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let session = require_session_in_tenant(&txn, ctx, seating.exam_session_id).await?;
        validate_students_in_tenant(&txn, ctx, &[seating.student_id]).await?;
        if let Some(room_id) = seating.room_id {
            validate_rooms_in_tenant(&txn, ctx, &[room_id]).await?;
        }
        if SeatingNumberEntity::find_by_id(seating.id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some()
        {
            return Err(DomainError::ConcurrencyConflict(
                "Seating number assignment already exists".into(),
            ));
        }
        seating_model(seating)
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::SeatingNumberAssigned {
                seating_id: seating.id,
                session_id: seating.exam_session_id,
                timestamp: seating.created_at,
            },
            session.org_id,
            "seating_number",
            Some(seating.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn insert_bulk(
        &self,
        ctx: &RequestContext,
        seatings: &[DomainSeatingNumber],
    ) -> Result<(), DomainError> {
        let Some(first) = seatings.first() else {
            return Ok(());
        };
        let ids: HashSet<Uuid> = seatings.iter().map(|seating| seating.id).collect();
        let students: HashSet<Uuid> = seatings.iter().map(|seating| seating.student_id).collect();
        let numbers: HashSet<&str> = seatings
            .iter()
            .map(|seating| seating.seating_number.trim())
            .collect();
        if ids.len() != seatings.len()
            || students.len() != seatings.len()
            || numbers.len() != seatings.len()
            || seatings.iter().any(|seating| {
                seating.exam_session_id != first.exam_session_id
                    || seating.seating_number.trim().is_empty()
            })
        {
            return Err(DomainError::Validation(
                "Duplicate or invalid seating assignments in batch".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let session = require_session_in_tenant(&txn, ctx, first.exam_session_id).await?;
        let student_ids: Vec<Uuid> = students.into_iter().collect();
        validate_students_in_tenant(&txn, ctx, &student_ids).await?;
        let room_ids: HashSet<Uuid> = seatings
            .iter()
            .filter_map(|seating| seating.room_id)
            .collect();
        validate_rooms_in_tenant(&txn, ctx, &room_ids.into_iter().collect::<Vec<_>>()).await?;
        for batch in seatings.chunks(100) {
            SeatingNumberEntity::insert_many(batch.iter().map(seating_model))
                .exec(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::SeatingNumbersGenerated {
                session_id: first.exam_session_id,
                count: seatings.len(),
                timestamp: Utc::now(),
            },
            session.org_id,
            "exam_session",
            Some(first.exam_session_id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        seating: &DomainSeatingNumber,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let session = require_session_in_tenant(&txn, ctx, seating.exam_session_id).await?;
        let deleted = SeatingNumberEntity::delete_many()
            .filter(seating_number::Column::Id.eq(seating.id))
            .filter(seating_number::Column::ExamSessionId.eq(seating.exam_session_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Seating number not found".into()));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::SeatingNumberDeleted {
                seating_id: seating.id,
                timestamp: Utc::now(),
            },
            session.org_id,
            "seating_number",
            Some(seating.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete_by_session(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<u64, DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        require_session_in_tenant(&txn, ctx, session_id).await?;
        let deleted = SeatingNumberEntity::delete_many()
            .filter(seating_number::Column::ExamSessionId.eq(session_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(deleted.rows_affected)
    }
}

#[async_trait]
impl SecretNumberRepository for ExamRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainSecretNumber>, DomainError> {
        let model = SecretNumberEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(secret_from_model))
    }

    async fn find_by_session(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<DomainSecretNumber>, DomainError> {
        let models = SecretNumberEntity::find()
            .filter(secret_number::Column::ExamSessionId.eq(session_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(secret_from_model).collect())
    }

    async fn find_by_schedule(
        &self,
        schedule_id: Uuid,
    ) -> Result<Vec<DomainSecretNumber>, DomainError> {
        let models = SecretNumberEntity::find()
            .filter(secret_number::Column::ExamScheduleId.eq(schedule_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(secret_from_model).collect())
    }

    async fn find_by_schedule_and_student(
        &self,
        schedule_id: Uuid,
        student_id: Uuid,
    ) -> Result<Option<DomainSecretNumber>, DomainError> {
        let model = SecretNumberEntity::find()
            .filter(secret_number::Column::ExamScheduleId.eq(schedule_id))
            .filter(secret_number::Column::StudentId.eq(student_id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(secret_from_model))
    }

    async fn find_by_session_and_student(
        &self,
        session_id: Uuid,
        student_id: Uuid,
    ) -> Result<Option<DomainSecretNumber>, DomainError> {
        let model = SecretNumberEntity::find()
            .filter(secret_number::Column::ExamSessionId.eq(session_id))
            .filter(secret_number::Column::ExamScheduleId.is_null())
            .filter(secret_number::Column::StudentId.eq(student_id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(secret_from_model))
    }

    async fn find_by_schedule_and_secret_number(
        &self,
        schedule_id: Uuid,
        number: &str,
    ) -> Result<Option<DomainSecretNumber>, DomainError> {
        let mut models = SecretNumberEntity::find()
            .filter(secret_number::Column::ExamScheduleId.eq(schedule_id))
            .filter(secret_number::Column::SecretNumber.eq(number.trim()))
            .limit(2)
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if models.len() > 1 {
            return Err(DomainError::Conflict(
                "Secret number is ambiguous in this exam schedule; resolve duplicate assignments before marking".into(),
            ));
        }
        Ok(models.pop().map(secret_from_model))
    }

    async fn find_by_session_and_secret_number(
        &self,
        session_id: Uuid,
        number: &str,
    ) -> Result<Option<DomainSecretNumber>, DomainError> {
        let mut models = SecretNumberEntity::find()
            .filter(secret_number::Column::ExamSessionId.eq(session_id))
            .filter(secret_number::Column::ExamScheduleId.is_null())
            .filter(secret_number::Column::SecretNumber.eq(number.trim()))
            .limit(2)
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if models.len() > 1 {
            return Err(DomainError::Conflict(
                "Secret number is ambiguous in this exam session".into(),
            ));
        }
        Ok(models.pop().map(secret_from_model))
    }

    async fn find_by_schedule_and_secret_numbers(
        &self,
        schedule_id: Uuid,
        numbers: &[String],
    ) -> Result<Vec<DomainSecretNumber>, DomainError> {
        if numbers.is_empty() {
            return Ok(Vec::new());
        }
        let normalized: Vec<String> = numbers
            .iter()
            .map(|number| number.trim().to_owned())
            .collect();
        let models = SecretNumberEntity::find()
            .filter(secret_number::Column::ExamScheduleId.eq(schedule_id))
            .filter(secret_number::Column::SecretNumber.is_in(normalized))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models.into_iter().map(secret_from_model).collect())
    }

    async fn find_by_session_and_secret_numbers(
        &self,
        session_id: Uuid,
        numbers: &[String],
    ) -> Result<Vec<DomainSecretNumber>, DomainError> {
        if numbers.is_empty() {
            return Ok(Vec::new());
        }
        let normalized: Vec<String> = numbers
            .iter()
            .map(|number| number.trim().to_owned())
            .collect();
        let models = SecretNumberEntity::find()
            .filter(secret_number::Column::ExamSessionId.eq(session_id))
            .filter(secret_number::Column::ExamScheduleId.is_null())
            .filter(secret_number::Column::SecretNumber.is_in(normalized))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models.into_iter().map(secret_from_model).collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        secret: &DomainSecretNumber,
    ) -> Result<(), DomainError> {
        if secret.secret_number.trim().is_empty() {
            return Err(DomainError::Validation(
                "Secret number cannot be empty".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let session = if let Some(schedule_id) = secret.exam_schedule_id {
            let (_, session) = require_schedule_in_tenant(&txn, ctx, schedule_id).await?;
            session
        } else if let Some(session_id) = secret.exam_session_id {
            require_session_in_tenant(&txn, ctx, session_id).await?
        } else {
            return Err(DomainError::Validation(
                "Secret number requires exam_schedule_id or exam_session_id".into(),
            ));
        };
        validate_students_in_tenant(&txn, ctx, &[secret.student_id]).await?;
        if SecretNumberEntity::find_by_id(secret.id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some()
        {
            return Err(DomainError::ConcurrencyConflict(
                "Secret number assignment already exists".into(),
            ));
        }
        secret_model(secret)
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::SecretNumberAssigned {
                secret_id: secret.id,
                schedule_id: secret.exam_schedule_id.unwrap_or(session.id),
                timestamp: secret.created_at,
            },
            session.org_id,
            "secret_number",
            Some(secret.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn insert_bulk(
        &self,
        ctx: &RequestContext,
        secrets: &[DomainSecretNumber],
    ) -> Result<(), DomainError> {
        let Some(first) = secrets.first() else {
            return Ok(());
        };
        let ids: HashSet<Uuid> = secrets.iter().map(|secret| secret.id).collect();
        let students: HashSet<Uuid> = secrets.iter().map(|secret| secret.student_id).collect();
        let numbers: HashSet<&str> = secrets
            .iter()
            .map(|secret| secret.secret_number.trim())
            .collect();
        if ids.len() != secrets.len()
            || students.len() != secrets.len()
            || numbers.len() != secrets.len()
            || secrets.iter().any(|secret| {
                secret.exam_schedule_id != first.exam_schedule_id
                    || secret.exam_session_id != first.exam_session_id
                    || secret.secret_number.trim().is_empty()
            })
        {
            return Err(DomainError::Validation(
                "Duplicate or invalid secret assignments in batch".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let session = if let Some(schedule_id) = first.exam_schedule_id {
            let (_, session) = require_schedule_in_tenant(&txn, ctx, schedule_id).await?;
            session
        } else if let Some(session_id) = first.exam_session_id {
            require_session_in_tenant(&txn, ctx, session_id).await?
        } else {
            return Err(DomainError::Validation(
                "Secret numbers require exam_schedule_id or exam_session_id".into(),
            ));
        };
        let student_ids: Vec<Uuid> = students.into_iter().collect();
        validate_students_in_tenant(&txn, ctx, &student_ids).await?;
        for batch in secrets.chunks(100) {
            SecretNumberEntity::insert_many(batch.iter().map(secret_model))
                .exec(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
        }
        let target_id = first.exam_schedule_id.unwrap_or(session.id);
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::SecretNumbersGenerated {
                schedule_id: target_id,
                count: secrets.len(),
                timestamp: Utc::now(),
            },
            session.org_id,
            "exam_schedule",
            Some(target_id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }

    async fn mark_delivered_bulk(
        &self,
        ctx: &RequestContext,
        ids: &[Uuid],
        delivered_by: Uuid,
    ) -> Result<u64, DomainError> {
        if ids.is_empty() {
            return Ok(0);
        }
        let now = Utc::now();
        let res = SecretNumberEntity::update_many()
            .col_expr(
                secret_number::Column::IsDelivered,
                sea_orm::sea_query::Expr::value(true),
            )
            .col_expr(
                secret_number::Column::DeliveredAt,
                sea_orm::sea_query::Expr::value(Some(now)),
            )
            .col_expr(
                secret_number::Column::DeliveredBy,
                sea_orm::sea_query::Expr::value(Some(delivered_by)),
            )
            .col_expr(
                secret_number::Column::UpdatedAt,
                sea_orm::sea_query::Expr::value(now),
            )
            .filter(secret_number::Column::Id.is_in(ids.iter().copied()))
            .filter(secret_number::Column::OrgId.eq(ctx.tenant_id))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(res.rows_affected)
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        secret: &DomainSecretNumber,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let session = if let Some(schedule_id) = secret.exam_schedule_id {
            let (_, session) = require_schedule_in_tenant(&txn, ctx, schedule_id).await?;
            session
        } else if let Some(session_id) = secret.exam_session_id {
            require_session_in_tenant(&txn, ctx, session_id).await?
        } else {
            return Err(DomainError::NotFound("Secret number not found".into()));
        };
        let deleted = SecretNumberEntity::delete_many()
            .filter(secret_number::Column::Id.eq(secret.id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Secret number not found".into()));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::SecretNumberDeleted {
                secret_id: secret.id,
                timestamp: Utc::now(),
            },
            session.org_id,
            "secret_number",
            Some(secret.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete_by_schedule(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
    ) -> Result<u64, DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        require_schedule_in_tenant(&txn, ctx, schedule_id).await?;
        let deleted = SecretNumberEntity::delete_many()
            .filter(secret_number::Column::ExamScheduleId.eq(schedule_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(deleted.rows_affected)
    }

    async fn delete_by_session(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<u64, DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        require_session_in_tenant(&txn, ctx, session_id).await?;
        let deleted = SecretNumberEntity::delete_many()
            .filter(secret_number::Column::ExamSessionId.eq(session_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(deleted.rows_affected)
    }
}

#[async_trait]
impl ExamProctorRepository for ExamRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainExamProctor>, DomainError> {
        let model = ExamProctorEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainExamProctor {
            id: m.id,
            exam_schedule_id: m.exam_schedule_id,
            room_id: m.room_id,
            teacher_id: m.teacher_id,
            is_chief: m.is_chief,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_by_schedule(
        &self,
        schedule_id: Uuid,
    ) -> Result<Vec<DomainExamProctor>, DomainError> {
        let models = ExamProctorEntity::find()
            .filter(exam_proctor::Column::ExamScheduleId.eq(schedule_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainExamProctor {
                id: m.id,
                exam_schedule_id: m.exam_schedule_id,
                room_id: m.room_id,
                teacher_id: m.teacher_id,
                is_chief: m.is_chief,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        proctor: &DomainExamProctor,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let (target_schedule, session) =
            require_schedule_in_tenant(&txn, ctx, proctor.exam_schedule_id).await?;
        let room = RoomEntity::find_by_id(proctor.room_id)
            .filter(room::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Exam room not found".into()))?;
        if !room.is_exam_hall {
            return Err(DomainError::Validation(
                "Room is not enabled as an exam hall".into(),
            ));
        }
        let teacher_exists = EmployeeEntity::find_by_id(proctor.teacher_id)
            .select_only()
            .column(employee::Column::Id)
            .filter(employee::Column::OrgId.eq(ctx.tenant_id))
            .filter(employee::Column::IsDeleted.eq(false))
            .filter(employee::Column::Status.eq("active"))
            .count(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            == 1;
        if !teacher_exists {
            return Err(DomainError::NotFound(
                "Active proctor employee not found".into(),
            ));
        }
        let already_assigned = ExamProctorEntity::find()
            .filter(exam_proctor::Column::ExamScheduleId.eq(proctor.exam_schedule_id))
            .filter(exam_proctor::Column::TeacherId.eq(proctor.teacher_id))
            .count(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            > 0;
        if already_assigned {
            return Err(DomainError::Validation(
                "Employee is already assigned to this exam".into(),
            ));
        }
        let other_duties = ExamProctorEntity::find()
            .filter(exam_proctor::Column::TeacherId.eq(proctor.teacher_id))
            .all(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if !other_duties.is_empty() {
            let other_schedules = ExamScheduleEntity::find()
                .filter(
                    exam_schedule::Column::Id
                        .is_in(other_duties.iter().map(|duty| duty.exam_schedule_id)),
                )
                .all(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if other_schedules.iter().any(|other_schedule| {
                other_schedule.exam_date == target_schedule.exam_date
                    && target_schedule.start_time < other_schedule.end_time
                    && other_schedule.start_time < target_schedule.end_time
            }) {
                return Err(DomainError::Conflict(
                    "Employee has an overlapping exam proctor duty".into(),
                ));
            }
        }
        let active = exam_proctor::ActiveModel {
            id: Set(proctor.id),
            exam_schedule_id: Set(proctor.exam_schedule_id),
            room_id: Set(proctor.room_id),
            teacher_id: Set(proctor.teacher_id),
            is_chief: Set(proctor.is_chief),
            created_at: Set(proctor.created_at),
            updated_at: Set(proctor.updated_at),
        };

        if ExamProctorEntity::find_by_id(proctor.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
            return Err(DomainError::ConcurrencyConflict(
                "Proctor assignment already exists".into(),
            ));
        }
        active
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::ProctorAssigned {
                proctor_id: proctor.id,
                schedule_id: proctor.exam_schedule_id,
                timestamp: proctor.created_at,
            },
            session.org_id,
            "exam_proctor",
            Some(proctor.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        proctor: &DomainExamProctor,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let (_, session) = require_schedule_in_tenant(&txn, ctx, proctor.exam_schedule_id).await?;
        let deleted = ExamProctorEntity::delete_many()
            .filter(exam_proctor::Column::Id.eq(proctor.id))
            .filter(exam_proctor::Column::ExamScheduleId.eq(proctor.exam_schedule_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Proctor assignment not found".into()));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::ProctorDeleted {
                proctor_id: proctor.id,
                timestamp: Utc::now(),
            },
            session.org_id,
            "exam_proctor",
            Some(proctor.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

fn seating_model(seating: &DomainSeatingNumber) -> seating_number::ActiveModel {
    seating_number::ActiveModel {
        id: Set(seating.id),
        exam_session_id: Set(seating.exam_session_id),
        student_id: Set(seating.student_id),
        seating_number: Set(seating.seating_number.trim().to_owned()),
        room_id: Set(seating.room_id),
        org_id: Set(seating.org_id),
        committee_id: Set(seating.committee_id),
        grade_level_id: Set(seating.grade_level_id),
        section_id: Set(seating.section_id),
        sort_order: Set(seating.sort_order),
        is_locked: Set(seating.is_locked),
        created_at: Set(seating.created_at),
        updated_at: Set(seating.updated_at),
    }
}

fn secret_model(secret: &DomainSecretNumber) -> secret_number::ActiveModel {
    secret_number::ActiveModel {
        id: Set(secret.id),
        org_id: Set(secret.org_id),
        exam_session_id: Set(secret.exam_session_id),
        exam_schedule_id: Set(secret.exam_schedule_id),
        student_id: Set(secret.student_id),
        secret_number: Set(secret.secret_number.trim().to_owned()),
        format: Set(secret.format.clone()),
        is_delivered: Set(secret.is_delivered),
        delivered_at: Set(secret.delivered_at),
        delivered_by: Set(secret.delivered_by),
        is_locked: Set(secret.is_locked),
        created_at: Set(secret.created_at),
        updated_at: Set(secret.updated_at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use sea_orm::{Database, PaginatorTrait, Schema};

    #[tokio::test]
    async fn exam_session_and_schedule_require_audit_in_same_transaction() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema
                .create_table_from_entity(ExamSessionEntity)
                .to_owned(),
            schema
                .create_table_from_entity(ExamScheduleEntity)
                .to_owned(),
            schema
                .create_table_from_entity(SecretNumberEntity)
                .to_owned(),
            schema
                .create_table_from_entity(SeatingNumberEntity)
                .to_owned(),
            schema
                .create_table_from_entity(ExamProctorEntity)
                .to_owned(),
            schema.create_table_from_entity(RoomEntity).to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE TABLE section_subjects (id TEXT PRIMARY KEY)".to_string(),
        ))
        .await
        .unwrap();
        db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE TABLE students (id TEXT PRIMARY KEY, org_id TEXT NOT NULL)".to_string(),
        ))
        .await
        .unwrap();
        db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE TABLE employees (id TEXT PRIMARY KEY, org_id TEXT NOT NULL, is_deleted BOOLEAN NOT NULL, status TEXT NOT NULL)".to_string(),
        ))
        .await
        .unwrap();
        let repo = ExamRepoImpl { db };
        let org_id = Uuid::new_v4();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "exam-audit-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let now = Utc::now();
        let date = now.date_naive();
        let session = DomainExamSession {
            id: Uuid::new_v4(),
            org_id,
            period_id: Uuid::new_v4(),
            name: "Final".into(),
            name_ar: None,
            session_type: "final".into(),
            start_date: date,
            end_date: date,
            status: "draft".into(),
            institution_scope: "school".into(),
            control_policy: ControlPolicy::default(),
            seating_locked: false,
            secrets_locked: false,
            grades_approved_at: None,
            grades_approved_by: None,
            results_published_at: None,
            created_at: now,
            updated_at: now,
        };
        ExamSessionRepository::save(&repo, &ctx, &session)
            .await
            .unwrap();
        let schedule = DomainExamSchedule {
            id: Uuid::new_v4(),
            exam_session_id: session.id,
            section_subject_id: Some(Uuid::new_v4()),
            org_id: Some(org_id),
            subject_id: None,
            grade_level_id: None,
            section_id: None,
            exam_date: date,
            start_time: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            end_time: chrono::NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
            max_score: None,
            passing_score: None,
            exam_type: "written".into(),
            component_code: None,
            notes: None,
            created_at: now,
            updated_at: now,
        };
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO section_subjects (id) VALUES (?)",
                [schedule.section_subject_id.into()],
            ))
            .await
            .unwrap();
        ExamScheduleRepository::save(&repo, &ctx, &schedule)
            .await
            .unwrap();
        let mut tentative = schedule.clone();
        tentative.id = Uuid::new_v4();
        let mut invalid_second = schedule.clone();
        invalid_second.id = Uuid::new_v4();
        invalid_second.section_subject_id = Some(Uuid::new_v4());
        assert!(
            ExamScheduleRepository::save_bulk(&repo, &ctx, &[tentative.clone(), invalid_second])
                .await
                .is_err()
        );
        assert!(
            ExamScheduleRepository::find_by_id(&repo, tentative.id)
                .await
                .unwrap()
                .is_none()
        );
        let mut empty_session = session.clone();
        empty_session.id = Uuid::new_v4();
        ExamSessionRepository::save(&repo, &ctx, &empty_session)
            .await
            .unwrap();
        let student_id = Uuid::new_v4();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO students (id, org_id) VALUES (?, ?)",
                [student_id.into(), org_id.into()],
            ))
            .await
            .unwrap();
        let secret = DomainSecretNumber {
            id: Uuid::new_v4(),
            org_id: Some(org_id),
            exam_session_id: Some(session.id),
            exam_schedule_id: Some(schedule.id),
            student_id,
            secret_number: " 123456 ".into(),
            format: "numeric".into(),
            is_delivered: false,
            delivered_at: None,
            delivered_by: None,
            is_locked: false,
            created_at: now,
            updated_at: now,
        };
        SecretNumberRepository::save(&repo, &ctx, &secret)
            .await
            .unwrap();
        let seating = DomainSeatingNumber {
            id: Uuid::new_v4(),
            exam_session_id: session.id,
            student_id,
            room_id: None,
            org_id: Some(org_id),
            committee_id: None,
            grade_level_id: None,
            section_id: None,
            sort_order: 1,
            is_locked: false,
            seating_number: " A-1 ".into(),
            created_at: now,
            updated_at: now,
        };
        SeatingNumberRepository::save(&repo, &ctx, &seating)
            .await
            .unwrap();
        assert_eq!(
            SecretNumberRepository::find_by_schedule_and_secret_number(
                &repo,
                schedule.id,
                "123456"
            )
            .await
            .unwrap()
            .unwrap()
            .id,
            secret.id
        );
        assert_eq!(
            SeatingNumberRepository::find_by_id(&repo, seating.id)
                .await
                .unwrap()
                .unwrap()
                .seating_number,
            "A-1"
        );
        let room_id = Uuid::new_v4();
        room::ActiveModel {
            id: Set(room_id),
            org_id: Set(org_id),
            name: Set("Hall".into()),
            name_ar: Set(None),
            capacity: Set(30),
            room_type: Set("classroom".into()),
            is_exam_hall: Set(true),
            floor: Set(None),
            org_unit_id: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        }
        .insert(&repo.db)
        .await
        .unwrap();
        let teacher_id = Uuid::new_v4();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO employees (id, org_id, is_deleted, status) VALUES (?, ?, ?, ?)",
                [
                    teacher_id.into(),
                    org_id.into(),
                    false.into(),
                    "active".into(),
                ],
            ))
            .await
            .unwrap();
        let proctor = DomainExamProctor {
            id: Uuid::new_v4(),
            exam_schedule_id: schedule.id,
            room_id,
            teacher_id,
            is_chief: true,
            created_at: now,
            updated_at: now,
        };
        ExamProctorRepository::save(&repo, &ctx, &proctor)
            .await
            .unwrap();
        let mut foreign_proctor = proctor.clone();
        foreign_proctor.id = Uuid::new_v4();
        foreign_proctor.teacher_id = Uuid::new_v4();
        assert!(
            ExamProctorRepository::save(&repo, &ctx, &foreign_proctor)
                .await
                .is_err()
        );
        let mut foreign = secret.clone();
        foreign.id = Uuid::new_v4();
        foreign.student_id = Uuid::new_v4();
        foreign.secret_number = "654321".into();
        assert!(
            SecretNumberRepository::save(&repo, &ctx, &foreign)
                .await
                .is_err()
        );
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&repo.db)
                .await
                .unwrap(),
            6
        );

        let mut concurrent_schedule = schedule.clone();
        concurrent_schedule.id = Uuid::new_v4();
        concurrent_schedule.section_subject_id = Some(Uuid::new_v4());
        concurrent_schedule.start_time = chrono::NaiveTime::from_hms_opt(9, 30, 0).unwrap();
        concurrent_schedule.end_time = chrono::NaiveTime::from_hms_opt(10, 30, 0).unwrap();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO section_subjects (id) VALUES (?)",
                [concurrent_schedule.section_subject_id.into()],
            ))
            .await
            .unwrap();
        ExamScheduleRepository::save(&repo, &ctx, &concurrent_schedule)
            .await
            .unwrap();
        let mut overlapping_duty = proctor.clone();
        overlapping_duty.id = Uuid::new_v4();
        overlapping_duty.exam_schedule_id = concurrent_schedule.id;
        overlapping_duty.is_chief = false;
        assert!(matches!(
            ExamProctorRepository::save(&repo, &ctx, &overlapping_duty).await,
            Err(DomainError::Conflict(_))
        ));

        repo.db
            .execute(sea_orm::Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "DROP TABLE audit_events".to_string(),
            ))
            .await
            .unwrap();
        assert!(
            ExamScheduleRepository::delete(&repo, &ctx, &schedule)
                .await
                .is_err()
        );
        assert!(
            ExamScheduleRepository::find_by_id(&repo, schedule.id)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            ExamSessionRepository::delete(&repo, &ctx, &empty_session)
                .await
                .is_err()
        );
        assert!(
            ExamSessionRepository::find_by_id(&repo, empty_session.id)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            SecretNumberRepository::delete(&repo, &ctx, &secret)
                .await
                .is_err()
        );
        assert!(
            SeatingNumberRepository::delete(&repo, &ctx, &seating)
                .await
                .is_err()
        );
        assert!(
            SeatingNumberRepository::find_by_id(&repo, seating.id)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            ExamProctorRepository::delete(&repo, &ctx, &proctor)
                .await
                .is_err()
        );
        assert!(
            ExamProctorRepository::find_by_id(&repo, proctor.id)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            SecretNumberRepository::find_by_id(&repo, secret.id)
                .await
                .unwrap()
                .is_some()
        );
        let new_student_id = Uuid::new_v4();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO students (id, org_id) VALUES (?, ?)",
                [new_student_id.into(), org_id.into()],
            ))
            .await
            .unwrap();
        let generated = DomainSecretNumber {
            id: Uuid::new_v4(),
            org_id: Some(org_id),
            exam_session_id: Some(session.id),
            exam_schedule_id: Some(schedule.id),
            student_id: new_student_id,
            secret_number: "789012".into(),
            format: "numeric".into(),
            is_delivered: false,
            delivered_at: None,
            delivered_by: None,
            is_locked: false,
            created_at: now,
            updated_at: now,
        };
        assert!(
            SecretNumberRepository::insert_bulk(&repo, &ctx, &[generated.clone()])
                .await
                .is_err()
        );
        let generated_seating = DomainSeatingNumber {
            id: Uuid::new_v4(),
            exam_session_id: session.id,
            student_id: new_student_id,
            room_id: None,
            org_id: Some(org_id),
            committee_id: None,
            grade_level_id: None,
            section_id: None,
            sort_order: 2,
            is_locked: false,
            seating_number: "A-2".into(),
            created_at: now,
            updated_at: now,
        };
        assert!(
            SeatingNumberRepository::insert_bulk(&repo, &ctx, &[generated_seating.clone()])
                .await
                .is_err()
        );
        assert!(
            SeatingNumberRepository::find_by_id(&repo, generated_seating.id)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            SecretNumberRepository::find_by_id(&repo, generated.id)
                .await
                .unwrap()
                .is_none()
        );
        let mut updated = session.clone();
        updated.status = "published".into();
        assert!(
            ExamSessionRepository::save(&repo, &ctx, &updated)
                .await
                .is_err()
        );
        assert_eq!(
            ExamSessionRepository::find_by_id(&repo, session.id)
                .await
                .unwrap()
                .unwrap()
                .status,
            "draft"
        );
    }

    #[tokio::test]
    async fn seating_insert_rolls_back_earlier_batches_when_a_later_batch_fails() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        db.execute(backend.build(&schema.create_table_from_entity(ExamSessionEntity)))
            .await
            .unwrap();
        db.execute(backend.build(&schema.create_table_from_entity(SeatingNumberEntity)))
            .await
            .unwrap();
        db.execute(
            backend.build(&schema.create_table_from_entity(crate::models::audit_event::Entity)),
        )
        .await
        .unwrap();
        db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE TABLE students (id TEXT PRIMARY KEY, org_id TEXT NOT NULL)".to_string(),
        ))
        .await
        .unwrap();
        let repo = ExamRepoImpl { db };
        let org_id = Uuid::new_v4();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "seating-batch-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let now = Utc::now();
        let session = DomainExamSession {
            id: Uuid::new_v4(),
            org_id,
            period_id: Uuid::new_v4(),
            name: "Final".into(),
            name_ar: None,
            session_type: "final".into(),
            start_date: now.date_naive(),
            end_date: now.date_naive(),
            status: "draft".into(),
            institution_scope: "school".into(),
            control_policy: ControlPolicy::default(),
            seating_locked: false,
            secrets_locked: false,
            grades_approved_at: None,
            grades_approved_by: None,
            results_published_at: None,
            created_at: now,
            updated_at: now,
        };
        ExamSessionRepository::save(&repo, &ctx, &session)
            .await
            .unwrap();
        let mut records = Vec::new();
        for number in 0..101 {
            let student_id = Uuid::new_v4();
            repo.db
                .execute(sea_orm::Statement::from_sql_and_values(
                    backend,
                    "INSERT INTO students (id, org_id) VALUES (?, ?)",
                    [student_id.into(), org_id.into()],
                ))
                .await
                .unwrap();
            records.push(DomainSeatingNumber {
                id: Uuid::new_v4(),
                exam_session_id: session.id,
                student_id,
                room_id: None,
                org_id: Some(org_id),
                committee_id: None,
                grade_level_id: None,
                section_id: None,
                sort_order: number,
                is_locked: false,
                seating_number: number.to_string(),
                created_at: now,
                updated_at: now,
            });
        }
        SeatingNumberRepository::save(&repo, &ctx, &records[100])
            .await
            .unwrap();

        assert!(
            SeatingNumberRepository::insert_bulk(&repo, &ctx, &records)
                .await
                .is_err()
        );
        assert_eq!(
            SeatingNumberEntity::find().count(&repo.db).await.unwrap(),
            1
        );
    }
}
