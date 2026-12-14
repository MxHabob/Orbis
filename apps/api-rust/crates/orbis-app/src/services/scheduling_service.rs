use chrono::{Datelike, NaiveDate, NaiveTime, Utc};
use orbis_domain::entities::employee::EmployeeStatus;
use orbis_domain::entities::lesson_substitution::{LessonSubstitution, SubstituteCandidate};
use orbis_domain::entities::room::Room;
use orbis_domain::entities::scheduled_lesson::ScheduledLesson;
use orbis_domain::entities::time_slot::TimeSlot;
use orbis_domain::errors::DomainError;
use orbis_domain::iam::permission::Permission;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

use crate::context::RequestContext;
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::repositories::{
    AcademicPeriodRepository, EmployeeFilter, EmployeeRepository, EnrollmentRepository,
    ExamProctorRepository, ExamScheduleRepository, ExamSessionRepository,
    LessonSubstitutionRepository, OrgUnitRepository, PolicyRepository, RoomRepository,
    ScheduledLessonRepository, SeatingNumberRepository, SecretNumberRepository, SectionRepository,
    SectionSubjectRepository, StudentRepository, TimeSlotRepository,
};

pub struct SchedulingService {
    pub room_repo: Arc<dyn RoomRepository>,
    pub org_unit_repo: Arc<dyn OrgUnitRepository>,
    pub time_slot_repo: Arc<dyn TimeSlotRepository>,
    pub lesson_repo: Arc<dyn ScheduledLessonRepository>,
    #[allow(dead_code)]
    period_repo: Arc<dyn AcademicPeriodRepository>,
    section_subject_repo: Arc<dyn SectionSubjectRepository>,
    #[allow(dead_code)]
    enrollment_repo: Arc<dyn EnrollmentRepository>,
    pub exam_session_repo: Arc<dyn ExamSessionRepository>,
    pub exam_schedule_repo: Arc<dyn ExamScheduleRepository>,
    pub seating_number_repo: Arc<dyn SeatingNumberRepository>,
    pub secret_number_repo: Arc<dyn SecretNumberRepository>,
    pub exam_proctor_repo: Arc<dyn ExamProctorRepository>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
    policy_repo: Option<Arc<dyn PolicyRepository>>,
    student_repo: Option<Arc<dyn StudentRepository>>,
    section_repo: Option<Arc<dyn SectionRepository>>,
    pub substitution_repo: Option<Arc<dyn LessonSubstitutionRepository>>,
    employee_repo: Option<Arc<dyn EmployeeRepository>>,
}

#[derive(Debug, Clone, Copy)]
pub struct ExamScheduleInput {
    pub section_subject_id: Uuid,
    pub exam_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
}

fn validate_time_slots(existing: &[TimeSlot], candidates: &[TimeSlot]) -> Result<(), DomainError> {
    let mut seen: Vec<&TimeSlot> = Vec::with_capacity(existing.len() + candidates.len());
    for slot in existing {
        if !candidates.iter().any(|candidate| candidate.id == slot.id) {
            seen.push(slot);
        }
    }

    for candidate in candidates {
        if !(1..=7).contains(&candidate.day_of_week) {
            return Err(DomainError::Validation(
                "Day of week must be between 1 and 7".into(),
            ));
        }
        if candidate.slot_index < 1 {
            return Err(DomainError::Validation(
                "Slot index must be 1 or greater".into(),
            ));
        }
        if candidate.end_time <= candidate.start_time {
            return Err(DomainError::Validation(
                "Time slot end time must be after start time".into(),
            ));
        }

        for other in &seen {
            if other.day_of_week != candidate.day_of_week {
                continue;
            }
            if other.slot_index == candidate.slot_index {
                return Err(DomainError::Validation(format!(
                    "Duplicate slot index {} on day {}",
                    candidate.slot_index, candidate.day_of_week
                )));
            }
            if candidate.start_time < other.end_time && other.start_time < candidate.end_time {
                return Err(DomainError::Validation(format!(
                    "Time slot overlaps with existing slot on day {}",
                    candidate.day_of_week
                )));
            }
        }
        seen.push(candidate);
    }

    Ok(())
}

impl SchedulingService {
    pub fn new(
        room_repo: Arc<dyn RoomRepository>,
        org_unit_repo: Arc<dyn OrgUnitRepository>,
        time_slot_repo: Arc<dyn TimeSlotRepository>,
        lesson_repo: Arc<dyn ScheduledLessonRepository>,
        period_repo: Arc<dyn AcademicPeriodRepository>,
        section_subject_repo: Arc<dyn SectionSubjectRepository>,
        enrollment_repo: Arc<dyn EnrollmentRepository>,
        exam_session_repo: Arc<dyn ExamSessionRepository>,
        exam_schedule_repo: Arc<dyn ExamScheduleRepository>,
        seating_number_repo: Arc<dyn SeatingNumberRepository>,
        secret_number_repo: Arc<dyn SecretNumberRepository>,
        exam_proctor_repo: Arc<dyn ExamProctorRepository>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            room_repo,
            org_unit_repo,
            time_slot_repo,
            lesson_repo,
            period_repo,
            section_subject_repo,
            enrollment_repo,
            exam_session_repo,
            exam_schedule_repo,
            seating_number_repo,
            secret_number_repo,
            exam_proctor_repo,
            permission_checker,
            policy_repo: None,
            student_repo: None,
            section_repo: None,
            substitution_repo: None,
            employee_repo: None,
        }
    }

    pub fn with_student_sort_repos(
        mut self,
        policy_repo: Arc<dyn PolicyRepository>,
        student_repo: Arc<dyn StudentRepository>,
        section_repo: Arc<dyn SectionRepository>,
    ) -> Self {
        self.policy_repo = Some(policy_repo);
        self.student_repo = Some(student_repo);
        self.section_repo = Some(section_repo);
        self
    }

    pub fn with_substitution_repos(
        mut self,
        substitution_repo: Arc<dyn LessonSubstitutionRepository>,
        employee_repo: Arc<dyn EmployeeRepository>,
    ) -> Self {
        self.substitution_repo = Some(substitution_repo);
        self.employee_repo = Some(employee_repo);
        self
    }

    // ── Rooms ────────────────────────────────────────────────────────

    pub async fn create_room(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        name: String,
        name_ar: Option<String>,
        capacity: i32,
        room_type: String,
        floor: Option<i32>,
        org_unit_id: Option<Uuid>,
        is_exam_hall: bool,
    ) -> Result<Room, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        if org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Organization not found".into()));
        }

        if let Some(unit_id) = org_unit_id {
            self.validate_room_org_unit(org_id, unit_id).await?;
        }

        let now = Utc::now();
        let room_id = Uuid::new_v4();

        let room = Room {
            id: room_id,
            org_id,
            name,
            name_ar,
            capacity,
            room_type,
            is_exam_hall,
            floor,
            org_unit_id,
            created_at: now,
            updated_at: now,
        };

        self.room_repo.save(ctx, &room).await?;

        Ok(room)
    }

    pub async fn update_room(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        name: Option<String>,
        name_ar: Option<String>,
        capacity: Option<i32>,
        room_type: Option<String>,
        is_exam_hall: Option<bool>,
        floor: Option<i32>,
        org_unit_id: Option<Option<Uuid>>,
    ) -> Result<Room, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        let mut room = self
            .room_repo
            .find_by_id(id)
            .await?
            .filter(|room| room.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Room not found".into()))?;

        if let Some(Some(unit_id)) = org_unit_id {
            self.validate_room_org_unit(room.org_id, unit_id).await?;
        }

        let now = Utc::now();
        if let Some(n) = name {
            room.name = n;
        }
        if let Some(n) = name_ar {
            room.name_ar = Some(n);
        }
        if let Some(c) = capacity {
            room.capacity = c;
        }
        if let Some(rt) = room_type {
            room.room_type = rt;
        }
        if let Some(is_exam_hall) = is_exam_hall {
            room.is_exam_hall = is_exam_hall;
        }
        if let Some(f) = floor {
            room.floor = Some(f);
        }
        if let Some(ou_id) = org_unit_id {
            room.org_unit_id = ou_id;
        }
        room.updated_at = now;

        self.room_repo.save(ctx, &room).await?;

        Ok(room)
    }

    pub async fn delete_room(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        let room = self
            .room_repo
            .find_by_id(id)
            .await?
            .filter(|room| room.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Room not found".into()))?;

        self.room_repo.delete(ctx, &room).await?;

        Ok(())
    }

    pub async fn list_rooms(&self, org_id: Uuid) -> Result<Vec<Room>, DomainError> {
        self.room_repo.find_by_org(org_id).await
    }

    pub async fn get_room(&self, id: Uuid) -> Result<Option<Room>, DomainError> {
        self.room_repo.find_by_id(id).await
    }

    async fn validate_room_org_unit(
        &self,
        org_id: Uuid,
        org_unit_id: Uuid,
    ) -> Result<(), DomainError> {
        match self.org_unit_repo.find_by_id(org_unit_id).await? {
            Some(unit)
                if unit.org_id == org_id
                    && unit.is_active
                    && ["branch", "building", "facility"]
                        .iter()
                        .any(|kind| unit.unit_type.eq_ignore_ascii_case(kind)) =>
            {
                Ok(())
            }
            _ => Err(DomainError::Validation("Invalid room location".into())),
        }
    }

    // ── Time Slots ──────────────────────────────────────────────────

    pub async fn create_time_slot(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        day_of_week: i16,
        slot_index: i32,
        name: Option<String>,
        name_ar: Option<String>,
        start_time: NaiveTime,
        end_time: NaiveTime,
        is_break: bool,
        break_type: Option<String>,
    ) -> Result<TimeSlot, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        let now = Utc::now();
        let slot_id = Uuid::new_v4();

        let slot = TimeSlot {
            id: slot_id,
            period_id,
            day_of_week,
            slot_index,
            name,
            name_ar,
            start_time,
            end_time,
            is_break,
            break_type,
            created_at: now,
            updated_at: now,
        };

        let existing = self.time_slot_repo.find_by_period(period_id).await?;
        validate_time_slots(&existing, std::slice::from_ref(&slot))?;

        self.time_slot_repo.save(ctx, &slot).await?;

        Ok(slot)
    }

    pub async fn update_time_slot(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        day_of_week: Option<i16>,
        slot_index: Option<i32>,
        name: Option<Option<String>>,
        name_ar: Option<Option<String>>,
        start_time: Option<NaiveTime>,
        end_time: Option<NaiveTime>,
        is_break: Option<bool>,
        break_type: Option<Option<String>>,
    ) -> Result<TimeSlot, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        let mut slot = self
            .time_slot_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Time slot not found".into()))?;

        let now = Utc::now();
        if let Some(dow) = day_of_week {
            slot.day_of_week = dow;
        }
        if let Some(si) = slot_index {
            slot.slot_index = si;
        }
        if let Some(n) = name {
            slot.name = n;
        }
        if let Some(na) = name_ar {
            slot.name_ar = na;
        }
        if let Some(st) = start_time {
            slot.start_time = st;
        }
        if let Some(et) = end_time {
            slot.end_time = et;
        }
        if let Some(ib) = is_break {
            slot.is_break = ib;
        }
        if let Some(bt) = break_type {
            slot.break_type = bt;
        }
        slot.updated_at = now;

        let existing = self.time_slot_repo.find_by_period(slot.period_id).await?;
        validate_time_slots(&existing, std::slice::from_ref(&slot))?;

        self.time_slot_repo.save(ctx, &slot).await?;

        Ok(slot)
    }

    pub async fn delete_time_slot(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        let slot = self
            .time_slot_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Time slot not found".into()))?;

        self.time_slot_repo.delete(ctx, &slot).await?;

        Ok(())
    }

    pub async fn batch_create_time_slots(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        items: Vec<(
            i16,
            i32,
            Option<String>,
            Option<String>,
            NaiveTime,
            NaiveTime,
            bool,
            Option<String>,
        )>,
    ) -> Result<Vec<TimeSlot>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        let now = Utc::now();
        let mut slots = Vec::with_capacity(items.len());
        for (day_of_week, slot_index, name, name_ar, start_time, end_time, is_break, break_type) in
            items
        {
            let slot = TimeSlot {
                id: Uuid::new_v4(),
                period_id,
                day_of_week,
                slot_index,
                name,
                name_ar,
                start_time,
                end_time,
                is_break,
                break_type,
                created_at: now,
                updated_at: now,
            };
            slots.push(slot);
        }

        let existing = self.time_slot_repo.find_by_period(period_id).await?;
        validate_time_slots(&existing, &slots)?;

        self.time_slot_repo.save_bulk(ctx, &slots).await?;

        Ok(slots)
    }

    pub async fn list_time_slots(&self, period_id: Uuid) -> Result<Vec<TimeSlot>, DomainError> {
        self.time_slot_repo.find_by_period(period_id).await
    }

    pub async fn get_time_slot(&self, id: Uuid) -> Result<Option<TimeSlot>, DomainError> {
        self.time_slot_repo.find_by_id(id).await
    }

    // ── Scheduled Lessons ───────────────────────────────────────────

    pub async fn schedule_lesson(
        &self,
        ctx: &RequestContext,
        section_subject_id: Uuid,
        time_slot_id: Uuid,
        room_id: Option<Uuid>,
        teacher_id: Option<Uuid>,
    ) -> Result<ScheduledLesson, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        let now = Utc::now();
        let lesson = ScheduledLesson {
            id: Uuid::new_v4(),
            section_subject_id,
            time_slot_id,
            room_id,
            teacher_id,
            created_at: now,
            updated_at: now,
        };

        self.lesson_repo.save(ctx, &lesson).await?;

        Ok(lesson)
    }

    pub async fn update_scheduled_lesson(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        section_subject_id: Uuid,
        time_slot_id: Uuid,
        room_id: Option<Uuid>,
        teacher_id: Option<Uuid>,
    ) -> Result<ScheduledLesson, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        let mut lesson = self
            .lesson_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Scheduled lesson not found".into()))?;
        lesson.section_subject_id = section_subject_id;
        lesson.time_slot_id = time_slot_id;
        lesson.room_id = room_id;
        lesson.teacher_id = teacher_id;
        lesson.updated_at = Utc::now();

        self.lesson_repo.save(ctx, &lesson).await?;

        Ok(lesson)
    }

    pub async fn delete_scheduled_lesson(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        self.lesson_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Scheduled lesson not found".into()))?;

        self.lesson_repo.delete(ctx, id).await?;

        Ok(())
    }

    pub async fn bulk_schedule_lessons(
        &self,
        ctx: &RequestContext,
        items: Vec<(Uuid, Uuid, Option<Uuid>, Option<Uuid>)>,
    ) -> Result<Vec<ScheduledLesson>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await?;

        let now = Utc::now();
        let mut lessons = Vec::with_capacity(items.len());
        for (section_subject_id, time_slot_id, room_id, teacher_id) in items {
            let lesson = ScheduledLesson {
                id: Uuid::new_v4(),
                section_subject_id,
                time_slot_id,
                room_id,
                teacher_id,
                created_at: now,
                updated_at: now,
            };
            lessons.push(lesson);
        }

        self.lesson_repo.save_bulk(ctx, &lessons).await?;

        Ok(lessons)
    }

    pub async fn list_lessons_by_class(
        &self,
        section_id: Uuid,
    ) -> Result<Vec<ScheduledLesson>, DomainError> {
        self.lesson_repo.find_by_section(section_id).await
    }

    pub async fn list_lessons_by_teacher(
        &self,
        teacher_id: Uuid,
    ) -> Result<Vec<ScheduledLesson>, DomainError> {
        self.lesson_repo.find_by_teacher(teacher_id).await
    }

    pub async fn list_lessons_by_section_subject(
        &self,
        section_subject_id: Uuid,
    ) -> Result<Vec<ScheduledLesson>, DomainError> {
        self.lesson_repo
            .find_by_section_subject(section_subject_id)
            .await
    }

    pub async fn list_lessons_by_period(
        &self,
        period_id: Uuid,
    ) -> Result<Vec<ScheduledLesson>, DomainError> {
        self.lesson_repo.find_by_period(period_id).await
    }

    // ── Lesson Substitutions (reuses HR Employee status for leaves/suspensions) ──

    async fn check_substitution_read(&self, ctx: &RequestContext) -> Result<(), DomainError> {
        if self
            .permission_checker
            .check(ctx, Permission::ScheduleSubstitutionRead)
            .await
            .is_ok()
        {
            return Ok(());
        }
        self.permission_checker
            .check(ctx, Permission::ScheduleRead)
            .await
    }

    async fn check_substitution_write(&self, ctx: &RequestContext) -> Result<(), DomainError> {
        if self
            .permission_checker
            .check(ctx, Permission::ScheduleSubstitutionWrite)
            .await
            .is_ok()
        {
            return Ok(());
        }
        self.permission_checker
            .check(ctx, Permission::ScheduleWrite)
            .await
    }

    pub async fn list_lesson_substitutions(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        substitute_date: Option<NaiveDate>,
    ) -> Result<Vec<LessonSubstitution>, DomainError> {
        self.check_substitution_read(ctx).await?;
        let Some(repo) = &self.substitution_repo else {
            return Ok(Vec::new());
        };
        repo.list_by_period_and_date(ctx.tenant_id, period_id, substitute_date)
            .await
    }

    pub async fn assign_lesson_substitution(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        scheduled_lesson_id: Uuid,
        substitute_date: NaiveDate,
        substitute_teacher_id: Uuid,
        notes: Option<String>,
    ) -> Result<LessonSubstitution, DomainError> {
        self.check_substitution_write(ctx).await?;
        let sub_repo = self.substitution_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("LessonSubstitutionRepository is not configured".into())
        })?;

        let period_lessons = self.lesson_repo.find_by_period(period_id).await?;
        let target_lesson = period_lessons
            .iter()
            .find(|l| l.id == scheduled_lesson_id)
            .ok_or_else(|| DomainError::NotFound("Scheduled lesson not found in period".into()))?;

        let original_teacher_id = match target_lesson.teacher_id {
            Some(tid) => tid,
            None => self
                .section_subject_repo
                .find_by_id(target_lesson.section_subject_id)
                .await?
                .and_then(|ss| ss.instructor_id)
                .unwrap_or_default(),
        };
        if substitute_teacher_id == original_teacher_id {
            return Err(DomainError::Validation(
                "Substitute teacher must differ from the original teacher".into(),
            ));
        }

        if let Some(emp_repo) = &self.employee_repo {
            let emp = emp_repo
                .find_by_id(substitute_teacher_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Substitute teacher not found".into()))?;
            if emp.org_id != ctx.tenant_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            if emp.status != EmployeeStatus::Active {
                return Err(DomainError::BusinessRule(
                    "Selected substitute teacher is not active (on leave or suspended)".into(),
                ));
            }
        }

        // Check regular schedule conflict at the exact same time_slot_id
        let has_regular_conflict = period_lessons.iter().any(|l| {
            l.id != scheduled_lesson_id
                && l.time_slot_id == target_lesson.time_slot_id
                && l.teacher_id == Some(substitute_teacher_id)
        });
        if has_regular_conflict {
            return Err(DomainError::Conflict(
                "Substitute teacher already has a scheduled lesson in this time slot".into(),
            ));
        }

        // Check existing substitution conflict on the same date & time_slot_id
        let date_subs = sub_repo
            .list_by_period_and_date(ctx.tenant_id, period_id, Some(substitute_date))
            .await?;
        let lesson_slot_by_id: HashMap<Uuid, Uuid> = period_lessons
            .iter()
            .map(|l| (l.id, l.time_slot_id))
            .collect();
        let has_sub_conflict = date_subs.iter().any(|s| {
            s.scheduled_lesson_id != scheduled_lesson_id
                && s.status != "cancelled"
                && s.substitute_teacher_id == substitute_teacher_id
                && lesson_slot_by_id.get(&s.scheduled_lesson_id)
                    == Some(&target_lesson.time_slot_id)
        });
        if has_sub_conflict {
            return Err(DomainError::Conflict(
                "Substitute teacher is already covering another lesson in this time slot".into(),
            ));
        }

        let existing = date_subs
            .into_iter()
            .find(|s| s.scheduled_lesson_id == scheduled_lesson_id);
        let now = Utc::now();
        let sub = LessonSubstitution {
            id: existing.as_ref().map_or_else(Uuid::new_v4, |s| s.id),
            org_id: ctx.tenant_id,
            period_id,
            scheduled_lesson_id,
            substitute_date,
            original_teacher_id,
            substitute_teacher_id,
            notes,
            status: "assigned".to_string(),
            created_by: ctx.user_id(),
            created_at: existing.as_ref().map_or(now, |s| s.created_at),
            updated_at: now,
        };
        sub_repo.save(&sub).await?;
        Ok(sub)
    }

    pub async fn delete_lesson_substitution(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.check_substitution_write(ctx).await?;
        let sub_repo = self.substitution_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("LessonSubstitutionRepository is not configured".into())
        })?;
        let existing = sub_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Lesson substitution not found".into()))?;
        if existing.org_id != ctx.tenant_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        sub_repo.delete(id).await
    }

    pub async fn find_available_substitutes(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        scheduled_lesson_id: Uuid,
        substitute_date: NaiveDate,
    ) -> Result<Vec<SubstituteCandidate>, DomainError> {
        self.check_substitution_read(ctx).await?;
        let Some(emp_repo) = &self.employee_repo else {
            return Ok(Vec::new());
        };
        let period_lessons = self.lesson_repo.find_by_period(period_id).await?;
        let target_lesson = period_lessons
            .iter()
            .find(|l| l.id == scheduled_lesson_id)
            .ok_or_else(|| DomainError::NotFound("Scheduled lesson not found in period".into()))?;
        let section_subject = self
            .section_subject_repo
            .find_by_id(target_lesson.section_subject_id)
            .await?;
        let designated_sub_id = section_subject
            .as_ref()
            .and_then(|ss| ss.substitute_instructor_id);
        let assistant_id = section_subject
            .as_ref()
            .and_then(|ss| ss.assistant_instructor_id);
        let original_teacher_id = target_lesson
            .teacher_id
            .or_else(|| section_subject.as_ref().and_then(|ss| ss.instructor_id));

        let active_teachers = emp_repo
            .list(
                ctx.tenant_id,
                EmployeeFilter {
                    search: None,
                    employee_type: Some("teacher".into()),
                    department: None,
                    org_unit_id: None,
                    status: Some("active".into()),
                    limit: Some(500),
                    offset: Some(0),
                },
            )
            .await?;

        let mut weekly_load: HashMap<Uuid, usize> = HashMap::new();
        let mut busy_in_slot: HashSet<Uuid> = HashSet::new();
        for lesson in &period_lessons {
            if let Some(tid) = lesson.teacher_id {
                *weekly_load.entry(tid).or_insert(0) += 1;
                if lesson.time_slot_id == target_lesson.time_slot_id
                    && lesson.id != scheduled_lesson_id
                {
                    busy_in_slot.insert(tid);
                }
            }
        }

        if let Some(sub_repo) = &self.substitution_repo {
            let lesson_slot_by_id: HashMap<Uuid, Uuid> = period_lessons
                .iter()
                .map(|l| (l.id, l.time_slot_id))
                .collect();
            let date_subs = sub_repo
                .list_by_period_and_date(ctx.tenant_id, period_id, Some(substitute_date))
                .await?;
            for sub in date_subs {
                if sub.scheduled_lesson_id != scheduled_lesson_id
                    && sub.status != "cancelled"
                    && lesson_slot_by_id.get(&sub.scheduled_lesson_id)
                        == Some(&target_lesson.time_slot_id)
                {
                    busy_in_slot.insert(sub.substitute_teacher_id);
                }
            }
        }

        let mut candidates: Vec<SubstituteCandidate> = active_teachers
            .items
            .into_iter()
            .filter(|detail| Some(detail.employee.id) != original_teacher_id)
            .map(|detail| {
                let tid = detail.employee.id;
                SubstituteCandidate {
                    teacher_id: tid,
                    full_name: detail.person.full_name(),
                    full_name_ar: detail.person.full_name_ar(),
                    is_designated_substitute: designated_sub_id == Some(tid),
                    is_assistant: assistant_id == Some(tid),
                    weekly_load: weekly_load.get(&tid).copied().unwrap_or(0),
                    has_conflict: busy_in_slot.contains(&tid),
                }
            })
            .collect();

        candidates.sort_by(|a, b| {
            a.has_conflict
                .cmp(&b.has_conflict)
                .then_with(|| b.is_designated_substitute.cmp(&a.is_designated_substitute))
                .then_with(|| b.is_assistant.cmp(&a.is_assistant))
                .then_with(|| a.weekly_load.cmp(&b.weekly_load))
        });

        Ok(candidates)
    }

    /// Automatically assign the best available active substitutes for all uncovered lessons
    /// on `substitute_date` whose original teacher is inactive/on-leave in HR.
    /// Prioritizes designated `substitute_instructor_id`, then `assistant_instructor_id`,
    /// then lowest weekly load while preventing slot double-booking.
    pub async fn auto_assign_substitutions(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        substitute_date: NaiveDate,
    ) -> Result<Vec<LessonSubstitution>, DomainError> {
        self.check_substitution_write(ctx).await?;
        let sub_repo = self.substitution_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("LessonSubstitutionRepository is not configured".into())
        })?;
        let emp_repo = self
            .employee_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("EmployeeRepository is not configured".into()))?;

        let target_day = (substitute_date.weekday().num_days_from_sunday() + 1) as i16;
        let slots = self.time_slot_repo.find_by_period(period_id).await?;
        let slot_by_id: HashMap<Uuid, TimeSlot> = slots.into_iter().map(|s| (s.id, s)).collect();
        let period_lessons = self.lesson_repo.find_by_period(period_id).await?;
        let section_subjects = self.section_subject_repo.find_by_period(period_id).await?;
        let ss_by_id: HashMap<Uuid, _> =
            section_subjects.into_iter().map(|ss| (ss.id, ss)).collect();

        let active_teachers = emp_repo
            .list(
                ctx.tenant_id,
                EmployeeFilter {
                    search: None,
                    employee_type: Some("teacher".into()),
                    department: None,
                    org_unit_id: None,
                    status: Some("active".into()),
                    limit: Some(500),
                    offset: Some(0),
                },
            )
            .await?;
        let active_ids: HashSet<Uuid> = active_teachers
            .items
            .iter()
            .map(|d| d.employee.id)
            .collect();

        let mut weekly_load: HashMap<Uuid, i32> = HashMap::new();
        let mut daily_load: HashMap<Uuid, i32> = HashMap::new();
        let mut busy_slots_by_teacher: HashMap<Uuid, HashSet<Uuid>> = HashMap::new();
        for lesson in &period_lessons {
            if let Some(tid) = lesson.teacher_id.or_else(|| {
                ss_by_id
                    .get(&lesson.section_subject_id)
                    .and_then(|s| s.instructor_id)
            }) {
                *weekly_load.entry(tid).or_insert(0) += 1;
                if slot_by_id
                    .get(&lesson.time_slot_id)
                    .is_some_and(|s| s.day_of_week == target_day)
                {
                    *daily_load.entry(tid).or_insert(0) += 1;
                }
                busy_slots_by_teacher
                    .entry(tid)
                    .or_default()
                    .insert(lesson.time_slot_id);
            }
        }

        let date_subs = sub_repo
            .list_by_period_and_date(ctx.tenant_id, period_id, Some(substitute_date))
            .await?;
        let lesson_slot_by_id: HashMap<Uuid, Uuid> = period_lessons
            .iter()
            .map(|l| (l.id, l.time_slot_id))
            .collect();
        let mut already_covered_lessons: HashSet<Uuid> = HashSet::new();
        for sub in &date_subs {
            if sub.status != "cancelled" {
                already_covered_lessons.insert(sub.scheduled_lesson_id);
                if let Some(slot_id) = lesson_slot_by_id.get(&sub.scheduled_lesson_id) {
                    busy_slots_by_teacher
                        .entry(sub.substitute_teacher_id)
                        .or_default()
                        .insert(*slot_id);
                }
                *weekly_load.entry(sub.substitute_teacher_id).or_insert(0) += 1;
                *daily_load.entry(sub.substitute_teacher_id).or_insert(0) += 1;
            }
        }

        let mut solver_lessons = Vec::new();
        let mut original_teacher_by_lesson: HashMap<Uuid, Uuid> = HashMap::new();

        for lesson in &period_lessons {
            let Some(slot) = slot_by_id.get(&lesson.time_slot_id) else {
                continue;
            };
            if slot.is_break || slot.day_of_week != target_day {
                continue;
            }
            if already_covered_lessons.contains(&lesson.id) {
                continue;
            }
            let ss = ss_by_id.get(&lesson.section_subject_id);
            let Some(original_teacher_id) = lesson
                .teacher_id
                .or_else(|| ss.and_then(|s| s.instructor_id))
            else {
                continue;
            };
            if active_ids.contains(&original_teacher_id) {
                continue;
            }

            original_teacher_by_lesson.insert(lesson.id, original_teacher_id);
            solver_lessons.push(orbis_solver::SubstitutionLessonInput {
                lesson_id: lesson.id.to_string(),
                time_slot_id: lesson.time_slot_id.to_string(),
                original_teacher_id: original_teacher_id.to_string(),
                designated_substitute_id: ss
                    .and_then(|s| s.substitute_instructor_id)
                    .map(|id| id.to_string()),
                assistant_instructor_id: ss
                    .and_then(|s| s.assistant_instructor_id)
                    .map(|id| id.to_string()),
            });
        }

        if solver_lessons.is_empty() {
            return Ok(Vec::new());
        }

        let solver_teachers: Vec<orbis_solver::SubstitutionTeacherInput> = active_ids
            .iter()
            .map(|tid| orbis_solver::SubstitutionTeacherInput {
                teacher_id: tid.to_string(),
                weekly_load: weekly_load.get(tid).copied().unwrap_or(0),
                daily_load: daily_load.get(tid).copied().unwrap_or(0),
                busy_slot_ids: busy_slots_by_teacher
                    .get(tid)
                    .map(|s| s.iter().map(Uuid::to_string).collect())
                    .unwrap_or_default(),
            })
            .collect();

        let assignments = orbis_solver::solve_substitutions(&solver_lessons, &solver_teachers);
        let now = Utc::now();
        let mut created = Vec::new();
        for assignment in assignments {
            let Ok(lesson_id) = Uuid::parse_str(&assignment.lesson_id) else {
                continue;
            };
            let Ok(sub_teacher_id) = Uuid::parse_str(&assignment.substitute_teacher_id) else {
                continue;
            };
            let Some(&original_teacher_id) = original_teacher_by_lesson.get(&lesson_id) else {
                continue;
            };
            let sub = LessonSubstitution {
                id: Uuid::new_v4(),
                org_id: ctx.tenant_id,
                period_id,
                scheduled_lesson_id: lesson_id,
                substitute_date,
                original_teacher_id,
                substitute_teacher_id: sub_teacher_id,
                notes: Some("Auto-assigned by Orbis Solver".into()),
                status: "assigned".into(),
                created_by: ctx.user_id(),
                created_at: now,
                updated_at: now,
            };
            sub_repo.save(&sub).await?;
            created.push(sub);
        }

        Ok(created)
    }
}

#[cfg(test)]
mod time_slot_validation_tests {
    use super::validate_time_slots;
    use chrono::{NaiveTime, Utc};
    use orbis_domain::entities::time_slot::TimeSlot;
    use orbis_domain::errors::DomainError;
    use uuid::Uuid;

    fn make_slot(
        day_of_week: i16,
        slot_index: i32,
        start: (u32, u32),
        end: (u32, u32),
    ) -> TimeSlot {
        let now = Utc::now();
        TimeSlot {
            id: Uuid::new_v4(),
            period_id: Uuid::nil(),
            day_of_week,
            slot_index,
            name: None,
            name_ar: None,
            start_time: NaiveTime::from_hms_opt(start.0, start.1, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(end.0, end.1, 0).unwrap(),
            is_break: false,
            break_type: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn accepts_adjacent_slots_and_same_index_across_different_days() {
        let existing = vec![make_slot(1, 1, (8, 0), (8, 45))];
        let candidates = vec![
            make_slot(1, 2, (8, 45), (9, 30)),
            make_slot(2, 1, (8, 0), (8, 45)),
        ];
        assert!(validate_time_slots(&existing, &candidates).is_ok());
    }

    #[test]
    fn rejects_overlapping_or_duplicate_slots_on_same_day() {
        let existing = vec![make_slot(1, 1, (8, 0), (8, 45))];
        let duplicate_index = vec![make_slot(1, 1, (9, 0), (9, 45))];
        let overlapping_time = vec![make_slot(1, 2, (8, 30), (9, 15))];
        let reversed_time = vec![make_slot(1, 2, (9, 30), (9, 0))];

        assert!(matches!(
            validate_time_slots(&existing, &duplicate_index),
            Err(DomainError::Validation(_))
        ));
        assert!(matches!(
            validate_time_slots(&existing, &overlapping_time),
            Err(DomainError::Validation(_))
        ));
        assert!(matches!(
            validate_time_slots(&existing, &reversed_time),
            Err(DomainError::Validation(_))
        ));
    }
}
