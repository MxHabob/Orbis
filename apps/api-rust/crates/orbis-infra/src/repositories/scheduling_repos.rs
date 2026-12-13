use async_trait::async_trait;
use chrono::Utc;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::{
    LessonSubstitutionRepository, RoomRepository, ScheduledLessonRepository, TimeSlotRepository,
};
use orbis_domain::entities::lesson_substitution::LessonSubstitution as DomainLessonSubstitution;
use orbis_domain::entities::room::Room as DomainRoom;
use orbis_domain::entities::scheduled_lesson::ScheduledLesson as DomainScheduledLesson;
use orbis_domain::entities::time_slot::TimeSlot as DomainTimeSlot;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseBackend, DatabaseConnection,
    DatabaseTransaction, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
    SqlErr, TransactionTrait,
};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use crate::models::{
    academic_period::{self, Entity as AcademicPeriodEntity},
    employee::{self, Entity as EmployeeEntity},
    lesson_substitution::{self, Entity as LessonSubstitutionEntity},
    room::{self, Entity as RoomEntity},
    scheduled_lesson::{self, Entity as ScheduledLessonEntity},
    section_subject::{self, Entity as SectionSubjectEntity},
    time_slot::{self, Entity as TimeSlotEntity},
};

pub struct SchedulingRepoImpl {
    pub db: DatabaseConnection,
}

fn schedule_write_error(error: sea_orm::DbErr) -> DomainError {
    match error.sql_err() {
        Some(SqlErr::UniqueConstraintViolation(_)) => {
            DomainError::Conflict("Schedule conflicts with an existing time slot or lesson".into())
        }
        _ => DomainError::Internal(error.to_string()),
    }
}

async fn require_period_in_tenant<C: ConnectionTrait>(
    connection: &C,
    ctx: &RequestContext,
    period_id: Uuid,
) -> Result<(), DomainError> {
    let count = AcademicPeriodEntity::find_by_id(period_id)
        .select_only()
        .column(academic_period::Column::Id)
        .filter(academic_period::Column::OrgId.eq(ctx.tenant_id))
        .count(connection)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;
    if count != 1 {
        return Err(DomainError::NotFound("Academic period not found".into()));
    }
    Ok(())
}

fn time_slot_model(slot: &DomainTimeSlot) -> time_slot::ActiveModel {
    time_slot::ActiveModel {
        id: Set(slot.id),
        period_id: Set(slot.period_id),
        day_of_week: Set(slot.day_of_week),
        slot_index: Set(slot.slot_index),
        name: Set(slot.name.clone()),
        name_ar: Set(slot.name_ar.clone()),
        start_time: Set(slot.start_time),
        end_time: Set(slot.end_time),
        is_break: Set(slot.is_break),
        break_type: Set(slot.break_type.clone()),
        created_at: Set(slot.created_at),
        updated_at: Set(slot.updated_at),
    }
}

fn scheduled_lesson_model(lesson: &DomainScheduledLesson) -> scheduled_lesson::ActiveModel {
    scheduled_lesson::ActiveModel {
        id: Set(lesson.id),
        section_subject_id: Set(lesson.section_subject_id),
        room_id: Set(lesson.room_id),
        time_slot_id: Set(lesson.time_slot_id),
        teacher_id: Set(lesson.teacher_id),
        created_at: Set(lesson.created_at),
        updated_at: Set(lesson.updated_at),
    }
}

async fn validate_lesson_refs_in_tenant<C: ConnectionTrait>(
    connection: &C,
    ctx: &RequestContext,
    lessons: &[DomainScheduledLesson],
    validate_resources: bool,
) -> Result<(), DomainError> {
    let offering_ids: Vec<Uuid> = lessons
        .iter()
        .map(|lesson| lesson.section_subject_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let slot_ids: Vec<Uuid> = lessons
        .iter()
        .map(|lesson| lesson.time_slot_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let room_ids: Vec<Uuid> = lessons
        .iter()
        .filter_map(|lesson| lesson.room_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let teacher_ids: Vec<Uuid> = lessons
        .iter()
        .filter_map(|lesson| lesson.teacher_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let mut offering_periods = HashMap::new();
    for ids in offering_ids.chunks(500) {
        let rows: Vec<(Uuid, Uuid)> = SectionSubjectEntity::find()
            .select_only()
            .columns([
                section_subject::Column::Id,
                section_subject::Column::PeriodId,
            ])
            .filter(section_subject::Column::Id.is_in(ids.iter().copied()))
            .filter(section_subject::Column::OrgId.eq(ctx.tenant_id))
            .into_tuple()
            .all(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        offering_periods.extend(rows);
    }
    let mut slot_periods = HashMap::new();
    for ids in slot_ids.chunks(500) {
        let rows: Vec<(Uuid, Uuid)> = TimeSlotEntity::find()
            .select_only()
            .columns([time_slot::Column::Id, time_slot::Column::PeriodId])
            .filter(time_slot::Column::Id.is_in(ids.iter().copied()))
            .into_tuple()
            .all(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        slot_periods.extend(rows);
    }
    if offering_periods.len() != offering_ids.len() || slot_periods.len() != slot_ids.len() {
        return Err(DomainError::NotFound(
            "Lesson offering or time slot not found".into(),
        ));
    }
    for period_id in offering_periods.values().copied().collect::<HashSet<_>>() {
        require_period_in_tenant(connection, ctx, period_id).await?;
    }
    for lesson in lessons {
        if offering_periods.get(&lesson.section_subject_id)
            != slot_periods.get(&lesson.time_slot_id)
        {
            return Err(DomainError::Validation(
                "Lesson offering and time slot must share a period".into(),
            ));
        }
    }
    if !validate_resources {
        return Ok(());
    }
    for ids in room_ids.chunks(500) {
        let count = RoomEntity::find()
            .select_only()
            .column(room::Column::Id)
            .filter(room::Column::Id.is_in(ids.iter().copied()))
            .filter(room::Column::OrgId.eq(ctx.tenant_id))
            .count(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if count != ids.len() as u64 {
            return Err(DomainError::NotFound("Lesson room not found".into()));
        }
    }
    for ids in teacher_ids.chunks(500) {
        let count = EmployeeEntity::find()
            .select_only()
            .column(employee::Column::Id)
            .filter(employee::Column::Id.is_in(ids.iter().copied()))
            .filter(employee::Column::OrgId.eq(ctx.tenant_id))
            .filter(employee::Column::IsDeleted.eq(false))
            .count(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if count != ids.len() as u64 {
            return Err(DomainError::NotFound("Lesson teacher not found".into()));
        }
    }
    Ok(())
}

#[async_trait]
impl RoomRepository for SchedulingRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainRoom>, DomainError> {
        let model = RoomEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainRoom {
            id: m.id,
            org_id: m.org_id,
            name: m.name,
            name_ar: m.name_ar,
            capacity: m.capacity,
            room_type: m.room_type,
            is_exam_hall: m.is_exam_hall,
            floor: m.floor,
            org_unit_id: m.org_unit_id,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainRoom>, DomainError> {
        let models = RoomEntity::find()
            .filter(room::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainRoom {
                id: m.id,
                org_id: m.org_id,
                name: m.name,
                name_ar: m.name_ar,
                capacity: m.capacity,
                room_type: m.room_type,
                is_exam_hall: m.is_exam_hall,
                floor: m.floor,
                org_unit_id: m.org_unit_id,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn save(&self, ctx: &RequestContext, room: &DomainRoom) -> Result<(), DomainError> {
        if room.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Room not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let active = room::ActiveModel {
            id: Set(room.id),
            org_id: Set(room.org_id),
            name: Set(room.name.clone()),
            name_ar: Set(room.name_ar.clone()),
            capacity: Set(room.capacity),
            room_type: Set(room.room_type.clone()),
            is_exam_hall: Set(room.is_exam_hall),
            floor: Set(room.floor),
            org_unit_id: Set(room.org_unit_id),
            created_at: Set(room.created_at),
            updated_at: Set(room.updated_at),
        };

        let existing = RoomEntity::find_by_id(room.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let event = if let Some(previous) = existing {
            if previous.org_id != ctx.tenant_id {
                return Err(DomainError::NotFound("Room not found".into()));
            }
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::RoomUpdated {
                room_id: room.id,
                org_id: room.org_id,
                timestamp: room.updated_at,
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::RoomCreated {
                room_id: room.id,
                org_id: room.org_id,
                timestamp: room.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            room.org_id,
            "room",
            Some(room.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(&self, ctx: &RequestContext, room: &DomainRoom) -> Result<(), DomainError> {
        if room.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Room not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let deleted = RoomEntity::delete_many()
            .filter(room::Column::Id.eq(room.id))
            .filter(room::Column::OrgId.eq(ctx.tenant_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Room not found".into()));
        }
        let event = DomainEvent::RoomDeleted {
            room_id: room.id,
            org_id: room.org_id,
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            room.org_id,
            "room",
            Some(room.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

#[async_trait]
impl TimeSlotRepository for SchedulingRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainTimeSlot>, DomainError> {
        let model = TimeSlotEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainTimeSlot {
            id: m.id,
            period_id: m.period_id,
            day_of_week: m.day_of_week,
            slot_index: m.slot_index,
            name: m.name,
            name_ar: m.name_ar,
            start_time: m.start_time,
            end_time: m.end_time,
            is_break: m.is_break,
            break_type: m.break_type,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_by_period(&self, period_id: Uuid) -> Result<Vec<DomainTimeSlot>, DomainError> {
        let models = TimeSlotEntity::find()
            .filter(time_slot::Column::PeriodId.eq(period_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainTimeSlot {
                id: m.id,
                period_id: m.period_id,
                day_of_week: m.day_of_week,
                slot_index: m.slot_index,
                name: m.name,
                name_ar: m.name_ar,
                start_time: m.start_time,
                end_time: m.end_time,
                is_break: m.is_break,
                break_type: m.break_type,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn save(&self, ctx: &RequestContext, slot: &DomainTimeSlot) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        require_period_in_tenant(&txn, ctx, slot.period_id).await?;
        let existing = TimeSlotEntity::find_by_id(slot.id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let event = if let Some(previous) = existing {
            if previous.period_id != slot.period_id {
                return Err(DomainError::Validation(
                    "Time slot period cannot change".into(),
                ));
            }
            time_slot_model(slot)
                .update(&txn)
                .await
                .map_err(schedule_write_error)?;
            DomainEvent::TimeSlotUpdated {
                time_slot_id: slot.id,
                period_id: slot.period_id,
                timestamp: slot.updated_at,
            }
        } else {
            time_slot_model(slot)
                .insert(&txn)
                .await
                .map_err(schedule_write_error)?;
            DomainEvent::TimeSlotCreated {
                time_slot_id: slot.id,
                period_id: slot.period_id,
                timestamp: slot.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            ctx.tenant_id,
            "time_slot",
            Some(slot.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_bulk(
        &self,
        ctx: &RequestContext,
        slots: &[DomainTimeSlot],
    ) -> Result<(), DomainError> {
        let Some(first) = slots.first() else {
            return Ok(());
        };
        let ids: HashSet<Uuid> = slots.iter().map(|slot| slot.id).collect();
        if ids.len() != slots.len() || slots.iter().any(|slot| slot.period_id != first.period_id) {
            return Err(DomainError::Validation(
                "Time slot batch must contain unique IDs in one period".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        require_period_in_tenant(&txn, ctx, first.period_id).await?;
        for batch in slots.chunks(50) {
            TimeSlotEntity::insert_many(batch.iter().map(time_slot_model))
                .exec(&txn)
                .await
                .map_err(schedule_write_error)?;
        }
        let event = DomainEvent::TimeSlotsCreated {
            period_id: first.period_id,
            count: slots.len(),
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            ctx.tenant_id,
            "academic_period",
            Some(first.period_id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(&self, ctx: &RequestContext, slot: &DomainTimeSlot) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        require_period_in_tenant(&txn, ctx, slot.period_id).await?;
        let deleted = TimeSlotEntity::delete_many()
            .filter(time_slot::Column::Id.eq(slot.id))
            .filter(time_slot::Column::PeriodId.eq(slot.period_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Time slot not found".into()));
        }
        let event = DomainEvent::TimeSlotDeleted {
            time_slot_id: slot.id,
            period_id: slot.period_id,
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            ctx.tenant_id,
            "time_slot",
            Some(slot.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

async fn has_conflicts_on<C: ConnectionTrait>(
    connection: &C,
    lessons: &[DomainScheduledLesson],
    exclude_ids: &[Uuid],
) -> Result<bool, DomainError> {
    if lessons.is_empty() {
        return Ok(false);
    }
    let slot_ids: Vec<Uuid> = lessons
        .iter()
        .map(|lesson| lesson.time_slot_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let mut existing = Vec::new();
    for ids in slot_ids.chunks(500) {
        let mut query = ScheduledLessonEntity::find()
            .filter(scheduled_lesson::Column::TimeSlotId.is_in(ids.iter().copied()));
        if !exclude_ids.is_empty() {
            query =
                query.filter(scheduled_lesson::Column::Id.is_not_in(exclude_ids.iter().copied()));
        }
        existing.extend(
            query
                .all(connection)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?,
        );
    }
    let offering_ids: Vec<Uuid> = lessons
        .iter()
        .map(|lesson| lesson.section_subject_id)
        .chain(existing.iter().map(|lesson| lesson.section_subject_id))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let mut section_by_offering = HashMap::new();
    for ids in offering_ids.chunks(500) {
        let rows: Vec<(Uuid, Uuid, Uuid)> = SectionSubjectEntity::find()
            .select_only()
            .columns([
                section_subject::Column::Id,
                section_subject::Column::SectionId,
                section_subject::Column::PeriodId,
            ])
            .filter(section_subject::Column::Id.is_in(ids.iter().copied()))
            .into_tuple()
            .all(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        section_by_offering.extend(
            rows.into_iter()
                .map(|(id, section_id, period_id)| (id, (section_id, period_id))),
        );
    }
    let mut period_by_slot = HashMap::new();
    for ids in slot_ids.chunks(500) {
        let rows: Vec<(Uuid, Uuid)> = TimeSlotEntity::find()
            .select_only()
            .columns([time_slot::Column::Id, time_slot::Column::PeriodId])
            .filter(time_slot::Column::Id.is_in(ids.iter().copied()))
            .into_tuple()
            .all(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        period_by_slot.extend(rows);
    }
    for lesson in lessons {
        let Some((_, offering_period)) = section_by_offering.get(&lesson.section_subject_id) else {
            return Err(DomainError::NotFound("Section subject not found".into()));
        };
        let Some(slot_period) = period_by_slot.get(&lesson.time_slot_id) else {
            return Err(DomainError::NotFound("Time slot not found".into()));
        };
        if offering_period != slot_period {
            return Err(DomainError::Validation(
                "Section subject and time slot must belong to the same academic period".into(),
            ));
        }
    }
    let mut occupied_sections = HashSet::new();
    let mut occupied_teachers = HashSet::new();
    let mut occupied_rooms = HashSet::new();
    for lesson in &existing {
        if let Some((section_id, _)) = section_by_offering.get(&lesson.section_subject_id) {
            occupied_sections.insert((lesson.time_slot_id, *section_id));
        }
        if let Some(teacher_id) = lesson.teacher_id {
            occupied_teachers.insert((lesson.time_slot_id, teacher_id));
        }
        if let Some(room_id) = lesson.room_id {
            occupied_rooms.insert((lesson.time_slot_id, room_id));
        }
    }
    for lesson in lessons {
        let section_id = section_by_offering[&lesson.section_subject_id].0;
        if !occupied_sections.insert((lesson.time_slot_id, section_id)) {
            return Ok(true);
        }
        if let Some(teacher_id) = lesson.teacher_id {
            if !occupied_teachers.insert((lesson.time_slot_id, teacher_id)) {
                return Ok(true);
            }
        }
        if let Some(room_id) = lesson.room_id {
            if !occupied_rooms.insert((lesson.time_slot_id, room_id)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[async_trait]
impl ScheduledLessonRepository for SchedulingRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainScheduledLesson>, DomainError> {
        let model = ScheduledLessonEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainScheduledLesson {
            id: m.id,
            section_subject_id: m.section_subject_id,
            room_id: m.room_id,
            time_slot_id: m.time_slot_id,
            teacher_id: m.teacher_id,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_by_section_subject(
        &self,
        section_subject_id: Uuid,
    ) -> Result<Vec<DomainScheduledLesson>, DomainError> {
        let models = ScheduledLessonEntity::find()
            .filter(scheduled_lesson::Column::SectionSubjectId.eq(section_subject_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainScheduledLesson {
                id: m.id,
                section_subject_id: m.section_subject_id,
                room_id: m.room_id,
                time_slot_id: m.time_slot_id,
                teacher_id: m.teacher_id,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn find_by_section(
        &self,
        section_id: Uuid,
    ) -> Result<Vec<DomainScheduledLesson>, DomainError> {
        let section_subjects = crate::models::section_subject::Entity::find()
            .filter(crate::models::section_subject::Column::SectionId.eq(section_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let cs_ids: Vec<Uuid> = section_subjects.into_iter().map(|cs| cs.id).collect();
        if cs_ids.is_empty() {
            return Ok(Vec::new());
        }
        let models = ScheduledLessonEntity::find()
            .filter(scheduled_lesson::Column::SectionSubjectId.is_in(cs_ids))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainScheduledLesson {
                id: m.id,
                section_subject_id: m.section_subject_id,
                room_id: m.room_id,
                time_slot_id: m.time_slot_id,
                teacher_id: m.teacher_id,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn find_by_teacher(
        &self,
        teacher_id: Uuid,
    ) -> Result<Vec<DomainScheduledLesson>, DomainError> {
        let models = ScheduledLessonEntity::find()
            .filter(scheduled_lesson::Column::TeacherId.eq(teacher_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainScheduledLesson {
                id: m.id,
                section_subject_id: m.section_subject_id,
                room_id: m.room_id,
                time_slot_id: m.time_slot_id,
                teacher_id: m.teacher_id,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn find_by_period(
        &self,
        period_id: Uuid,
    ) -> Result<Vec<DomainScheduledLesson>, DomainError> {
        let slots = TimeSlotEntity::find()
            .filter(time_slot::Column::PeriodId.eq(period_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let slot_ids: Vec<Uuid> = slots.into_iter().map(|s| s.id).collect();

        if slot_ids.is_empty() {
            return Ok(Vec::new());
        }

        let models = ScheduledLessonEntity::find()
            .filter(scheduled_lesson::Column::TimeSlotId.is_in(slot_ids))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainScheduledLesson {
                id: m.id,
                section_subject_id: m.section_subject_id,
                room_id: m.room_id,
                time_slot_id: m.time_slot_id,
                teacher_id: m.teacher_id,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        lesson: &DomainScheduledLesson,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        validate_lesson_refs_in_tenant(&txn, ctx, std::slice::from_ref(lesson), true).await?;
        let existing = ScheduledLessonEntity::find_by_id(lesson.id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if let Some(previous) = &existing {
            let old = DomainScheduledLesson {
                id: previous.id,
                section_subject_id: previous.section_subject_id,
                room_id: previous.room_id,
                time_slot_id: previous.time_slot_id,
                teacher_id: previous.teacher_id,
                created_at: previous.created_at,
                updated_at: previous.updated_at,
            };
            validate_lesson_refs_in_tenant(&txn, ctx, std::slice::from_ref(&old), false).await?;
        }
        lock_lesson_slots(&txn, std::slice::from_ref(lesson)).await?;
        let exclude_ids: Vec<Uuid> = existing.as_ref().map(|_| lesson.id).into_iter().collect();
        if has_conflicts_on(&txn, std::slice::from_ref(lesson), &exclude_ids).await? {
            return Err(DomainError::Conflict(
                "The section, teacher, or room is already scheduled in this time slot".into(),
            ));
        }
        let event = if existing.is_some() {
            scheduled_lesson_model(lesson)
                .update(&txn)
                .await
                .map_err(schedule_write_error)?;
            DomainEvent::LessonUpdated {
                lesson_id: lesson.id,
                section_subject_id: lesson.section_subject_id,
                time_slot_id: lesson.time_slot_id,
                timestamp: lesson.updated_at,
            }
        } else {
            scheduled_lesson_model(lesson)
                .insert(&txn)
                .await
                .map_err(schedule_write_error)?;
            DomainEvent::LessonScheduled {
                lesson_id: lesson.id,
                section_subject_id: lesson.section_subject_id,
                time_slot_id: lesson.time_slot_id,
                timestamp: lesson.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            ctx.tenant_id,
            "scheduled_lesson",
            Some(lesson.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_bulk(
        &self,
        ctx: &RequestContext,
        lessons: &[DomainScheduledLesson],
    ) -> Result<(), DomainError> {
        if lessons.is_empty() {
            return Ok(());
        }
        let ids: HashSet<Uuid> = lessons.iter().map(|lesson| lesson.id).collect();
        if ids.len() != lessons.len() {
            return Err(DomainError::Validation(
                "Duplicate lesson IDs in batch".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        validate_lesson_refs_in_tenant(&txn, ctx, lessons, true).await?;
        lock_lesson_slots(&txn, lessons).await?;
        if has_conflicts_on(&txn, lessons, &[]).await? {
            return Err(DomainError::Conflict(
                "The section, teacher, or room is already scheduled in this time slot".into(),
            ));
        }
        for batch in lessons.chunks(50) {
            ScheduledLessonEntity::insert_many(batch.iter().map(scheduled_lesson_model))
                .exec(&txn)
                .await
                .map_err(schedule_write_error)?;
        }
        let event = DomainEvent::LessonsScheduled {
            org_id: ctx.tenant_id,
            count: lessons.len(),
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            ctx.tenant_id,
            "organization",
            Some(ctx.tenant_id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let previous = ScheduledLessonEntity::find_by_id(id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Scheduled lesson not found".into()))?;
        let old = DomainScheduledLesson {
            id: previous.id,
            section_subject_id: previous.section_subject_id,
            room_id: previous.room_id,
            time_slot_id: previous.time_slot_id,
            teacher_id: previous.teacher_id,
            created_at: previous.created_at,
            updated_at: previous.updated_at,
        };
        validate_lesson_refs_in_tenant(&txn, ctx, std::slice::from_ref(&old), false).await?;
        let deleted = ScheduledLessonEntity::delete_by_id(id)
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Scheduled lesson not found".into()));
        }
        let event = DomainEvent::LessonDeleted {
            lesson_id: id,
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            ctx.tenant_id,
            "scheduled_lesson",
            Some(id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

fn substitution_model_to_domain(m: lesson_substitution::Model) -> DomainLessonSubstitution {
    DomainLessonSubstitution {
        id: m.id,
        org_id: m.org_id,
        period_id: m.period_id,
        scheduled_lesson_id: m.scheduled_lesson_id,
        substitute_date: m.substitute_date,
        original_teacher_id: m.original_teacher_id,
        substitute_teacher_id: m.substitute_teacher_id,
        notes: m.notes,
        status: m.status,
        created_by: m.created_by,
        created_at: m.created_at.with_timezone(&Utc),
        updated_at: m.updated_at.with_timezone(&Utc),
    }
}

#[async_trait]
impl LessonSubstitutionRepository for SchedulingRepoImpl {
    async fn save(&self, sub: &DomainLessonSubstitution) -> Result<(), DomainError> {
        let existing = LessonSubstitutionEntity::find_by_id(sub.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let active = lesson_substitution::ActiveModel {
            id: Set(sub.id),
            org_id: Set(sub.org_id),
            period_id: Set(sub.period_id),
            scheduled_lesson_id: Set(sub.scheduled_lesson_id),
            substitute_date: Set(sub.substitute_date),
            original_teacher_id: Set(sub.original_teacher_id),
            substitute_teacher_id: Set(sub.substitute_teacher_id),
            notes: Set(sub.notes.clone()),
            status: Set(sub.status.clone()),
            created_by: Set(sub.created_by),
            created_at: Set(sub.created_at.fixed_offset()),
            updated_at: Set(sub.updated_at.fixed_offset()),
        };

        if existing.is_some() {
            active
                .update(&self.db)
                .await
                .map_err(schedule_write_error)?;
        } else {
            active
                .insert(&self.db)
                .await
                .map_err(schedule_write_error)?;
        }
        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainLessonSubstitution>, DomainError> {
        let row = LessonSubstitutionEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(row.map(substitution_model_to_domain))
    }

    async fn list_by_period_and_date(
        &self,
        org_id: Uuid,
        period_id: Uuid,
        substitute_date: Option<chrono::NaiveDate>,
    ) -> Result<Vec<DomainLessonSubstitution>, DomainError> {
        let mut query = LessonSubstitutionEntity::find()
            .filter(lesson_substitution::Column::OrgId.eq(org_id))
            .filter(lesson_substitution::Column::PeriodId.eq(period_id));
        if let Some(date) = substitute_date {
            query = query.filter(lesson_substitution::Column::SubstituteDate.eq(date));
        }
        let rows = query
            .order_by_asc(lesson_substitution::Column::SubstituteDate)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(rows.into_iter().map(substitution_model_to_domain).collect())
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        LessonSubstitutionEntity::delete_by_id(id)
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }
}

async fn lock_lesson_slots(
    txn: &DatabaseTransaction,
    lessons: &[DomainScheduledLesson],
) -> Result<(), DomainError> {
    let mut ids: Vec<Uuid> = lessons
        .iter()
        .map(|lesson| lesson.time_slot_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    ids.sort_unstable();
    for batch in ids.chunks(500) {
        let query = TimeSlotEntity::find()
            .select_only()
            .column(time_slot::Column::Id)
            .filter(time_slot::Column::Id.is_in(batch.iter().copied()))
            .order_by_asc(time_slot::Column::Id);
        let found: Vec<Uuid> = if txn.get_database_backend() == DatabaseBackend::Postgres {
            query.lock_exclusive().into_tuple().all(txn).await
        } else {
            query.into_tuple().all(txn).await
        }
        .map_err(|error| DomainError::Internal(error.to_string()))?;
        if found.len() != batch.len() {
            return Err(DomainError::NotFound("Time slot not found".into()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod room_audit_tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database, PaginatorTrait, Schema};

    #[tokio::test]
    async fn room_writes_and_audit_are_atomic_and_tenant_scoped() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(RoomEntity).to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let repo = SchedulingRepoImpl { db };
        let org_id = Uuid::new_v4();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "room-audit-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let now = Utc::now();
        let mut room = DomainRoom {
            id: Uuid::new_v4(),
            org_id,
            name: "Hall".into(),
            name_ar: None,
            capacity: 30,
            room_type: "classroom".into(),
            is_exam_hall: true,
            floor: None,
            org_unit_id: None,
            created_at: now,
            updated_at: now,
        };
        RoomRepository::save(&repo, &ctx, &room).await.unwrap();
        room.capacity = 40;
        RoomRepository::save(&repo, &ctx, &room).await.unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&repo.db)
                .await
                .unwrap(),
            2
        );
        let foreign_ctx = RequestContext {
            tenant_id: Uuid::new_v4(),
            ..ctx.clone()
        };
        assert!(
            RoomRepository::save(&repo, &foreign_ctx, &room)
                .await
                .is_err()
        );
        assert!(
            RoomRepository::delete(&repo, &foreign_ctx, &room)
                .await
                .is_err()
        );
        repo.db
            .execute(sea_orm::Statement::from_string(
                backend,
                "DROP TABLE audit_events",
            ))
            .await
            .unwrap();
        assert!(RoomRepository::delete(&repo, &ctx, &room).await.is_err());
        assert_eq!(
            RoomRepository::find_by_id(&repo, room.id)
                .await
                .unwrap()
                .unwrap()
                .capacity,
            40
        );
        room.capacity = 50;
        assert!(RoomRepository::save(&repo, &ctx, &room).await.is_err());
        let mut new_room = room.clone();
        new_room.id = Uuid::new_v4();
        assert!(RoomRepository::save(&repo, &ctx, &new_room).await.is_err());
        assert!(
            RoomRepository::find_by_id(&repo, new_room.id)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            RoomRepository::find_by_id(&repo, room.id)
                .await
                .unwrap()
                .unwrap()
                .capacity,
            40
        );
    }

    #[tokio::test]
    async fn time_slot_writes_and_bulk_audit_are_atomic_and_tenant_scoped() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(TimeSlotEntity).to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE TABLE academic_periods (id TEXT PRIMARY KEY, org_id TEXT NOT NULL)",
        ))
        .await
        .unwrap();
        let repo = SchedulingRepoImpl { db };
        let org_id = Uuid::new_v4();
        let period_id = Uuid::new_v4();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO academic_periods (id, org_id) VALUES (?, ?)",
                [period_id.into(), org_id.into()],
            ))
            .await
            .unwrap();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "slot-audit-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let now = Utc::now();
        let mut slot = DomainTimeSlot {
            id: Uuid::new_v4(),
            period_id,
            day_of_week: 1,
            slot_index: 1,
            name: Some("First".into()),
            name_ar: None,
            start_time: chrono::NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
            end_time: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            is_break: false,
            break_type: None,
            created_at: now,
            updated_at: now,
        };
        TimeSlotRepository::save(&repo, &ctx, &slot).await.unwrap();
        slot.name = Some("Updated".into());
        TimeSlotRepository::save(&repo, &ctx, &slot).await.unwrap();
        let mut second = slot.clone();
        second.id = Uuid::new_v4();
        second.slot_index = 2;
        let foreign_ctx = RequestContext {
            tenant_id: Uuid::new_v4(),
            ..ctx.clone()
        };
        assert!(
            TimeSlotRepository::save_bulk(&repo, &foreign_ctx, &[second.clone()])
                .await
                .is_err()
        );
        TimeSlotRepository::save_bulk(&repo, &ctx, &[second.clone()])
            .await
            .unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&repo.db)
                .await
                .unwrap(),
            3
        );
        repo.db
            .execute(sea_orm::Statement::from_string(
                backend,
                "DROP TABLE audit_events",
            ))
            .await
            .unwrap();
        assert!(
            TimeSlotRepository::delete(&repo, &ctx, &slot)
                .await
                .is_err()
        );
        assert!(
            TimeSlotRepository::find_by_id(&repo, slot.id)
                .await
                .unwrap()
                .is_some()
        );
        let mut third = second.clone();
        third.id = Uuid::new_v4();
        third.slot_index = 3;
        assert!(
            TimeSlotRepository::save_bulk(&repo, &ctx, &[third.clone()])
                .await
                .is_err()
        );
        assert!(
            TimeSlotRepository::find_by_id(&repo, third.id)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn lesson_writes_and_bulk_audit_are_atomic_and_tenant_scoped() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(TimeSlotEntity).to_owned(),
            schema
                .create_table_from_entity(ScheduledLessonEntity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE TABLE academic_periods (id TEXT PRIMARY KEY, org_id TEXT NOT NULL)",
        ))
        .await
        .unwrap();
        db.execute(sea_orm::Statement::from_string(
            backend, "CREATE TABLE section_subjects (id TEXT PRIMARY KEY, org_id TEXT NOT NULL, section_id TEXT NOT NULL, period_id TEXT NOT NULL)",
        )).await.unwrap();
        let repo = SchedulingRepoImpl { db };
        let org_id = Uuid::new_v4();
        let period_id = Uuid::new_v4();
        let offering_id = Uuid::new_v4();
        let section_id = Uuid::new_v4();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO academic_periods (id, org_id) VALUES (?, ?)",
                [period_id.into(), org_id.into()],
            ))
            .await
            .unwrap();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO section_subjects (id, org_id, section_id, period_id) VALUES (?, ?, ?, ?)",
                [offering_id.into(), org_id.into(), section_id.into(), period_id.into()],
            ))
            .await
            .unwrap();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "lesson-audit-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let now = Utc::now();
        let slot = DomainTimeSlot {
            id: Uuid::new_v4(),
            period_id,
            day_of_week: 1,
            slot_index: 1,
            name: None,
            name_ar: None,
            start_time: chrono::NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
            end_time: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            is_break: false,
            break_type: None,
            created_at: now,
            updated_at: now,
        };
        TimeSlotRepository::save(&repo, &ctx, &slot).await.unwrap();
        let mut lesson = DomainScheduledLesson {
            id: Uuid::new_v4(),
            section_subject_id: offering_id,
            room_id: None,
            time_slot_id: slot.id,
            teacher_id: None,
            created_at: now,
            updated_at: now,
        };
        ScheduledLessonRepository::save(&repo, &ctx, &lesson)
            .await
            .unwrap();
        let other_offering_id = Uuid::new_v4();
        repo.db.execute(sea_orm::Statement::from_sql_and_values(
            backend,
            "INSERT INTO section_subjects (id, org_id, section_id, period_id) VALUES (?, ?, ?, ?)",
            [other_offering_id.into(), org_id.into(), section_id.into(), period_id.into()],
        )).await.unwrap();
        let mut overlapping_section = lesson.clone();
        overlapping_section.id = Uuid::new_v4();
        overlapping_section.section_subject_id = other_offering_id;
        assert!(matches!(
            ScheduledLessonRepository::save(&repo, &ctx, &overlapping_section).await,
            Err(DomainError::Conflict(_))
        ));
        let mut slot_two = slot.clone();
        slot_two.id = Uuid::new_v4();
        slot_two.slot_index = 2;
        time_slot_model(&slot_two).insert(&repo.db).await.unwrap();
        let mut slot_three = slot.clone();
        slot_three.id = Uuid::new_v4();
        slot_three.slot_index = 3;
        time_slot_model(&slot_three).insert(&repo.db).await.unwrap();
        repo.db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE UNIQUE INDEX uq_lesson_test_offering_slot ON scheduled_lessons (section_subject_id, time_slot_id)",
        )).await.unwrap();
        lesson.updated_at = now + chrono::Duration::seconds(1);
        ScheduledLessonRepository::save(&repo, &ctx, &lesson)
            .await
            .unwrap();
        let mut second = lesson.clone();
        second.id = Uuid::new_v4();
        second.time_slot_id = slot_two.id;
        let foreign_ctx = RequestContext {
            tenant_id: Uuid::new_v4(),
            ..ctx.clone()
        };
        assert!(
            ScheduledLessonRepository::save(&repo, &foreign_ctx, &second)
                .await
                .is_err()
        );
        ScheduledLessonRepository::save_bulk(&repo, &ctx, &[second.clone()])
            .await
            .unwrap();
        let mut conflicting = second.clone();
        conflicting.id = Uuid::new_v4();
        assert!(matches!(
            ScheduledLessonRepository::save(&repo, &ctx, &conflicting).await,
            Err(DomainError::Conflict(_))
        ));
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&repo.db)
                .await
                .unwrap(),
            4
        );
        repo.db
            .execute(sea_orm::Statement::from_string(
                backend,
                "DROP TABLE audit_events",
            ))
            .await
            .unwrap();
        assert!(
            ScheduledLessonRepository::delete(&repo, &ctx, lesson.id)
                .await
                .is_err()
        );
        assert!(
            ScheduledLessonRepository::find_by_id(&repo, lesson.id)
                .await
                .unwrap()
                .is_some()
        );
        let mut third = lesson.clone();
        third.id = Uuid::new_v4();
        third.time_slot_id = slot_three.id;
        assert!(
            ScheduledLessonRepository::save_bulk(&repo, &ctx, &[third.clone()])
                .await
                .is_err()
        );
        assert!(
            ScheduledLessonRepository::find_by_id(&repo, third.id)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn large_lesson_batch_uses_bounded_queries_and_one_audit_event() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(TimeSlotEntity).to_owned(),
            schema
                .create_table_from_entity(ScheduledLessonEntity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE TABLE academic_periods (id TEXT PRIMARY KEY, org_id TEXT NOT NULL)",
        ))
        .await
        .unwrap();
        db.execute(sea_orm::Statement::from_string(
            backend, "CREATE TABLE section_subjects (id TEXT PRIMARY KEY, org_id TEXT NOT NULL, section_id TEXT NOT NULL, period_id TEXT NOT NULL)",
        )).await.unwrap();
        let repo = SchedulingRepoImpl { db };
        let org_id = Uuid::new_v4();
        let period_id = Uuid::new_v4();
        let offering_id = Uuid::new_v4();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO academic_periods (id, org_id) VALUES (?, ?)",
                [period_id.into(), org_id.into()],
            ))
            .await
            .unwrap();
        repo.db.execute(sea_orm::Statement::from_sql_and_values(
            backend, "INSERT INTO section_subjects (id, org_id, section_id, period_id) VALUES (?, ?, ?, ?)",
            [offering_id.into(), org_id.into(), Uuid::new_v4().into(), period_id.into()],
        )).await.unwrap();
        let now = Utc::now();
        let mut slots = Vec::new();
        let mut lessons = Vec::new();
        for index in 1..=600 {
            let slot = DomainTimeSlot {
                id: Uuid::new_v4(),
                period_id,
                day_of_week: 1,
                slot_index: index,
                name: None,
                name_ar: None,
                start_time: chrono::NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
                end_time: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                is_break: false,
                break_type: None,
                created_at: now,
                updated_at: now,
            };
            lessons.push(DomainScheduledLesson {
                id: Uuid::new_v4(),
                section_subject_id: offering_id,
                room_id: None,
                time_slot_id: slot.id,
                teacher_id: None,
                created_at: now,
                updated_at: now,
            });
            slots.push(slot);
        }
        for batch in slots.chunks(50) {
            TimeSlotEntity::insert_many(batch.iter().map(time_slot_model))
                .exec(&repo.db)
                .await
                .unwrap();
        }
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "large-lesson-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        ScheduledLessonRepository::save_bulk(&repo, &ctx, &lessons)
            .await
            .unwrap();
        assert_eq!(
            ScheduledLessonEntity::find().count(&repo.db).await.unwrap(),
            600
        );
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&repo.db)
                .await
                .unwrap(),
            1
        );
    }
}
