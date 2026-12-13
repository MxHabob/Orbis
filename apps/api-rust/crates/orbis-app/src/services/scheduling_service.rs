use chrono::{Datelike, NaiveDate, NaiveTime, Utc};
use orbis_domain::entities::employee::EmployeeStatus;
use orbis_domain::entities::enrollment::{Enrollment, EnrollmentStatus};
use orbis_domain::entities::exam_proctor::ExamProctor;
use orbis_domain::entities::exam_schedule::ExamSchedule;
use orbis_domain::entities::exam_session::ExamSession;
use orbis_domain::entities::lesson_substitution::{LessonSubstitution, SubstituteCandidate};
use orbis_domain::entities::room::Room;
use orbis_domain::entities::scheduled_lesson::ScheduledLesson;
use orbis_domain::entities::seating_number::SeatingNumber;
use orbis_domain::entities::secret_number::SecretNumber;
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
    period_repo: Arc<dyn AcademicPeriodRepository>,
    section_subject_repo: Arc<dyn SectionSubjectRepository>,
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

fn validate_exam_session(
    session_type: &str,
    start_date: NaiveDate,
    end_date: NaiveDate,
) -> Result<(), DomainError> {
    if !["final", "midterm", "quiz", "practical"].contains(&session_type) {
        return Err(DomainError::Validation("Invalid exam session type".into()));
    }
    if end_date < start_date {
        return Err(DomainError::Validation(
            "Exam session end date must be on or after its start date".into(),
        ));
    }
    Ok(())
}

fn eligible_exam_students(
    enrollments: impl IntoIterator<Item = Enrollment>,
    org_id: Uuid,
    period_chain: &[Uuid],
    section_ids: &HashSet<Uuid>,
) -> HashSet<Uuid> {
    let rank = period_chain
        .iter()
        .enumerate()
        .map(|(position, id)| (*id, position))
        .collect::<HashMap<_, _>>();
    let mut effective = HashMap::<Uuid, (usize, Enrollment)>::new();
    for enrollment in enrollments {
        if enrollment.org_id != org_id {
            continue;
        }
        let Some(&position) = rank.get(&enrollment.period_id) else {
            continue;
        };
        let replace = effective
            .get(&enrollment.student_id)
            .is_none_or(|(previous, chosen)| {
                position < *previous
                    || (position == *previous && enrollment.updated_at > chosen.updated_at)
            });
        if replace {
            effective.insert(enrollment.student_id, (position, enrollment));
        }
    }
    effective
        .into_values()
        .filter(|(_, enrollment)| {
            enrollment.status == EnrollmentStatus::Active
                && enrollment
                    .section_id
                    .is_none_or(|section_id| section_ids.contains(&section_id))
        })
        .map(|(_, enrollment)| enrollment.student_id)
        .collect()
}

fn exam_times_overlap(
    start: NaiveTime,
    end: NaiveTime,
    other_start: NaiveTime,
    other_end: NaiveTime,
) -> bool {
    start < other_end && other_start < end
}

fn valid_exam_session_transition(current: &str, next: &str) -> bool {
    current == next
        || matches!(
            (current, next),
            ("draft", "scheduled")
                | ("draft", "active")
                | ("scheduled", "active")
                | ("active", "grading")
                | ("active", "completed")
                | ("grading", "completed")
                | ("completed", "archived")
        )
}

fn exam_accepts_new_numbers(status: &str) -> bool {
    matches!(status, "draft" | "scheduled" | "active")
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

    // ── Exam Sessions ───────────────────────────────────────────────

    pub async fn create_exam_session(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        period_id: Uuid,
        name: String,
        name_ar: Option<String>,
        session_type: String,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<ExamSession, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamSessionWrite)
            .await?;
        self.period_repo
            .find_by_id(period_id)
            .await?
            .filter(|period| period.org_id == ctx.tenant_id && org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?;
        validate_exam_session(&session_type, start_date, end_date)?;

        let now = Utc::now();
        let session_id = Uuid::new_v4();

        let session = ExamSession {
            id: session_id,
            org_id,
            period_id,
            name,
            name_ar,
            session_type,
            start_date,
            end_date,
            status: "draft".to_string(),
            created_at: now,
            updated_at: now,
        };

        self.exam_session_repo.save(ctx, &session).await?;

        Ok(session)
    }

    pub async fn list_exam_sessions(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
    ) -> Result<Vec<ExamSession>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamSessionRead)
            .await?;
        self.exam_session_repo
            .find_by_period(ctx.tenant_id, period_id)
            .await
    }

    pub async fn get_exam_session(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<ExamSession, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamSessionRead)
            .await?;
        self.exam_session_in_tenant(ctx, id).await
    }

    // ── Exam Schedules ──────────────────────────────────────────────

    async fn exam_session_in_tenant(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<ExamSession, DomainError> {
        self.exam_session_repo
            .find_by_id(id)
            .await?
            .filter(|session| session.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Exam session not found".into()))
    }

    async fn exam_schedule_in_tenant(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<ExamSchedule, DomainError> {
        let schedule = self
            .exam_schedule_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam schedule not found".into()))?;
        self.exam_session_in_tenant(ctx, schedule.exam_session_id)
            .await?;
        Ok(schedule)
    }

    async fn validate_exam_candidates(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        section_ids: &HashSet<Uuid>,
        student_ids: &[Uuid],
    ) -> Result<(), DomainError> {
        if student_ids.is_empty() {
            return Ok(());
        }
        if section_ids.is_empty() {
            return Err(DomainError::Validation(
                "An exam must be scheduled for a section before assigning candidates".into(),
            ));
        }
        let requested: HashSet<Uuid> = student_ids.iter().copied().collect();
        let period_chain = self.exam_enrollment_period_chain(ctx, period_id).await?;
        let enrollments = self
            .enrollment_repo
            .find_by_org_students_and_periods(
                ctx.tenant_id,
                &requested.iter().copied().collect::<Vec<_>>(),
                &period_chain,
            )
            .await?;
        let eligible =
            eligible_exam_students(enrollments, ctx.tenant_id, &period_chain, section_ids);
        if !requested.is_subset(&eligible) {
            return Err(DomainError::Validation(
                "Exam candidates need active period enrollment and a matching section when assigned".into(),
            ));
        }
        Ok(())
    }

    async fn exam_enrollment_period_chain(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
    ) -> Result<Vec<Uuid>, DomainError> {
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        let mut next = Some(period_id);
        let mut year_id = None;
        while let Some(id) = next {
            if !seen.insert(id) {
                return Err(DomainError::Conflict(
                    "Academic period hierarchy contains a cycle".into(),
                ));
            }
            let period = self
                .period_repo
                .find_by_id(id)
                .await?
                .filter(|period| period.org_id == ctx.tenant_id)
                .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?;
            if year_id.is_some_and(|expected| expected != period.year_id) {
                return Err(DomainError::Conflict(
                    "Academic period hierarchy crosses academic years".into(),
                ));
            }
            year_id = Some(period.year_id);
            chain.push(id);
            next = period.parent_id;
        }
        Ok(chain)
    }

    async fn session_exam_sections(
        &self,
        ctx: &RequestContext,
        session: &ExamSession,
    ) -> Result<HashSet<Uuid>, DomainError> {
        let scheduled: HashSet<Uuid> = self
            .exam_schedule_repo
            .find_by_session(session.id)
            .await?
            .into_iter()
            .map(|schedule| schedule.section_subject_id)
            .collect();
        if scheduled.is_empty() {
            return Ok(HashSet::new());
        }
        let period_chain = self.session_period_chain(ctx, session.period_id).await?;
        let mut matching = Vec::new();
        let mut seen_offering_ids = HashSet::new();
        for period_id in period_chain {
            for offering in self.section_subject_repo.find_by_period(period_id).await? {
                if offering.org_id == session.org_id
                    && scheduled.contains(&offering.id)
                    && seen_offering_ids.insert(offering.id)
                {
                    matching.push(offering);
                }
            }
        }
        if matching.len() != scheduled.len() {
            return Err(DomainError::Conflict(
                "An exam schedule no longer matches a subject in its session period".into(),
            ));
        }
        Ok(matching
            .into_iter()
            .map(|offering| offering.section_id)
            .collect())
    }

    async fn session_period_chain(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
    ) -> Result<Vec<Uuid>, DomainError> {
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        let mut cursor = Some(period_id);
        while let Some(id) = cursor {
            if !seen.insert(id) {
                break;
            }
            chain.push(id);
            let period = self
                .period_repo
                .find_by_id(id)
                .await?
                .filter(|p| p.org_id == ctx.tenant_id);
            cursor = period.and_then(|p| p.parent_id);
        }
        Ok(chain)
    }

    async fn schedule_exam_section(
        &self,
        ctx: &RequestContext,
        schedule: &ExamSchedule,
    ) -> Result<(Uuid, Uuid, String), DomainError> {
        let session = self
            .exam_session_in_tenant(ctx, schedule.exam_session_id)
            .await?;
        let period_chain = self.session_period_chain(ctx, session.period_id).await?;
        let offering = self
            .section_subject_repo
            .find_by_id(schedule.section_subject_id)
            .await?
            .filter(|offering| {
                offering.org_id == ctx.tenant_id && period_chain.contains(&offering.period_id)
            })
            .ok_or_else(|| {
                DomainError::Conflict(
                    "Exam schedule no longer matches a subject in its session period".into(),
                )
            })?;
        Ok((session.period_id, offering.section_id, session.status))
    }

    pub async fn schedule_exam(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        section_subject_id: Uuid,
        exam_date: NaiveDate,
        start_time: NaiveTime,
        end_time: NaiveTime,
    ) -> Result<ExamSchedule, DomainError> {
        self.schedule_exams_bulk(
            ctx,
            session_id,
            vec![ExamScheduleInput {
                section_subject_id,
                exam_date,
                start_time,
                end_time,
            }],
        )
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| DomainError::Internal("Exam schedule was not saved".into()))
    }

    pub async fn schedule_exams_bulk(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        inputs: Vec<ExamScheduleInput>,
    ) -> Result<Vec<ExamSchedule>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamScheduleWrite)
            .await?;
        if inputs.is_empty() || inputs.len() > 500 {
            return Err(DomainError::Validation(
                "Provide between 1 and 500 exam schedules".into(),
            ));
        }
        let session = self.exam_session_in_tenant(ctx, session_id).await?;
        if !matches!(session.status.as_str(), "draft" | "scheduled") {
            return Err(DomainError::Conflict(
                "Exam schedules can only be changed before the session becomes active".into(),
            ));
        }
        let period_chain = self.session_period_chain(ctx, session.period_id).await?;
        let mut offerings = HashMap::new();
        for period_id in period_chain {
            for offering in self.section_subject_repo.find_by_period(period_id).await? {
                if offering.org_id == ctx.tenant_id {
                    offerings.entry(offering.id).or_insert(offering.section_id);
                }
            }
        }
        let mut occupied = self.exam_schedule_repo.find_by_session(session_id).await?;
        let mut used_offerings = occupied
            .iter()
            .map(|schedule| schedule.section_subject_id)
            .collect::<HashSet<_>>();
        let now = Utc::now();
        let mut schedules = Vec::with_capacity(inputs.len());
        for (index, input) in inputs.into_iter().enumerate() {
            let row = index + 1;
            let section_id = offerings.get(&input.section_subject_id).ok_or_else(|| {
                DomainError::Validation(format!(
                    "Row {row}: subject offering is not in this session period"
                ))
            })?;
            if input.end_time <= input.start_time {
                return Err(DomainError::Validation(format!(
                    "Row {row}: end time must be after start time"
                )));
            }
            if !(session.start_date..=session.end_date).contains(&input.exam_date) {
                return Err(DomainError::Validation(format!(
                    "Row {row}: exam date is outside the session"
                )));
            }
            if !used_offerings.insert(input.section_subject_id) {
                return Err(DomainError::Conflict(format!(
                    "Row {row}: subject offering is already scheduled"
                )));
            }
            if occupied.iter().any(|other| {
                other.exam_date == input.exam_date
                    && offerings.get(&other.section_subject_id) == Some(section_id)
                    && exam_times_overlap(
                        input.start_time,
                        input.end_time,
                        other.start_time,
                        other.end_time,
                    )
            }) {
                return Err(DomainError::Conflict(format!(
                    "Row {row}: section has an overlapping exam"
                )));
            }
            let schedule = ExamSchedule {
                id: Uuid::new_v4(),
                exam_session_id: session_id,
                section_subject_id: input.section_subject_id,
                exam_date: input.exam_date,
                start_time: input.start_time,
                end_time: input.end_time,
                created_at: now,
                updated_at: now,
            };
            occupied.push(schedule.clone());
            schedules.push(schedule);
        }
        self.exam_schedule_repo.save_bulk(ctx, &schedules).await?;
        Ok(schedules)
    }

    pub async fn list_exam_schedules(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<Vec<ExamSchedule>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamScheduleRead)
            .await?;
        self.exam_session_in_tenant(ctx, session_id).await?;
        self.exam_schedule_repo.find_by_session(session_id).await
    }

    pub async fn get_exam_schedule(&self, id: Uuid) -> Result<Option<ExamSchedule>, DomainError> {
        self.exam_schedule_repo.find_by_id(id).await
    }

    // ── Seating Numbers ─────────────────────────────────────────────

    pub async fn assign_seating_number(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        student_id: Uuid,
        seating_number: String,
        room_id: Option<Uuid>,
    ) -> Result<SeatingNumber, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        let session = self.exam_session_in_tenant(ctx, session_id).await?;
        if !exam_accepts_new_numbers(&session.status) {
            return Err(DomainError::Conflict(
                "Exam numbers cannot be issued after grading begins".into(),
            ));
        }
        let sections = self.session_exam_sections(ctx, &session).await?;
        self.validate_exam_candidates(ctx, session.period_id, &sections, &[student_id])
            .await?;
        if let Some(room_id) = room_id {
            let room = self
                .room_repo
                .find_by_id(room_id)
                .await?
                .filter(|room| room.org_id == ctx.tenant_id && room.is_exam_hall)
                .ok_or_else(|| {
                    DomainError::Validation("Selected room is not an exam hall".into())
                })?;
            let occupied = self
                .seating_number_repo
                .find_by_session(session_id)
                .await?
                .into_iter()
                .filter(|seat| seat.room_id == Some(room_id))
                .count();
            if occupied >= room.capacity.max(0) as usize {
                return Err(DomainError::Validation("Exam hall capacity is full".into()));
            }
        }

        let now = Utc::now();
        let seating_id = Uuid::new_v4();

        let seating = SeatingNumber {
            id: seating_id,
            exam_session_id: session_id,
            student_id,
            room_id,
            seating_number: seating_number.clone(),
            created_at: now,
            updated_at: now,
        };

        self.seating_number_repo.save(ctx, &seating).await?;

        Ok(seating)
    }

    async fn resolve_student_sort_context(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> (
        orbis_domain::entities::settings::StudentSortSettings,
        HashMap<Uuid, orbis_domain::entities::student::StudentDetail>,
        HashMap<Uuid, String>,
    ) {
        let sort_settings = match &self.policy_repo {
            Some(repo) => repo
                .get_settings(org_id)
                .await
                .map(|s| s.student_sort)
                .unwrap_or_default(),
            None => Default::default(),
        };
        let details: HashMap<Uuid, orbis_domain::entities::student::StudentDetail> =
            match &self.student_repo {
                Some(repo) => repo
                    .find_active_details_by_org(org_id)
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .map(|d| (d.student.id, d))
                    .collect(),
                None => HashMap::new(),
            };
        let mut student_sections: HashMap<Uuid, String> = HashMap::new();
        if let Some(sec_repo) = &self.section_repo {
            if let (Ok(sections), Ok(enrollments)) = (
                sec_repo.find_by_org(org_id).await,
                self.enrollment_repo.find_by_period(period_id).await,
            ) {
                let sec_names: HashMap<Uuid, String> = sections
                    .into_iter()
                    .map(|s| (s.id, s.name_ar.unwrap_or(s.name)))
                    .collect();
                for enr in enrollments {
                    if enr.org_id == org_id {
                        if let Some(sec_name) = enr.section_id.and_then(|id| sec_names.get(&id)) {
                            student_sections.insert(enr.student_id, sec_name.clone());
                        }
                    }
                }
            }
        }
        (sort_settings, details, student_sections)
    }

    pub async fn list_seating_numbers(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<Vec<SeatingNumber>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberRead)
            .await?;
        let session = self.exam_session_in_tenant(ctx, session_id).await?;
        let mut seatings = self.seating_number_repo.find_by_session(session_id).await?;
        if !seatings.is_empty() && self.student_repo.is_some() {
            let (sort_settings, details, student_sections) = self
                .resolve_student_sort_context(ctx.tenant_id, session.period_id)
                .await;
            seatings.sort_by(|a, b| {
                orbis_domain::arabic::compare_student_details(
                    a.student_id,
                    None,
                    details.get(&a.student_id),
                    student_sections.get(&a.student_id).map(String::as_str),
                    b.student_id,
                    None,
                    details.get(&b.student_id),
                    student_sections.get(&b.student_id).map(String::as_str),
                    &sort_settings,
                )
            });
        }
        Ok(seatings)
    }

    pub async fn get_student_seating(
        &self,
        session_id: Uuid,
        student_id: Uuid,
    ) -> Result<Option<SeatingNumber>, DomainError> {
        self.seating_number_repo
            .find_by_session_and_student(session_id, student_id)
            .await
    }

    pub async fn generate_seating_numbers(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        student_ids: Vec<Uuid>,
        room_ids: Vec<Uuid>,
        prefix: Option<String>,
        start_number: Option<u32>,
        fill_mode: Option<String>,
    ) -> Result<Vec<SeatingNumber>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        let session = self.exam_session_in_tenant(ctx, session_id).await?;
        if !exam_accepts_new_numbers(&session.status) {
            return Err(DomainError::Conflict(
                "Exam numbers cannot be issued after grading begins".into(),
            ));
        }

        let now = Utc::now();
        let prefix = prefix.unwrap_or_else(|| "SEAT-".to_string());
        let mut next_number = start_number.unwrap_or(1);
        let existing = self.seating_number_repo.find_by_session(session_id).await?;
        let assigned_students: HashSet<Uuid> =
            existing.iter().map(|seat| seat.student_id).collect();
        let mut used_numbers: HashSet<String> = existing
            .iter()
            .map(|seat| seat.seating_number.clone())
            .collect();
        let mut requested_students = HashSet::new();
        let mut student_ids: Vec<Uuid> = student_ids
            .into_iter()
            .filter(|student_id| {
                requested_students.insert(*student_id) && !assigned_students.contains(student_id)
            })
            .collect();
        let sections = self.session_exam_sections(ctx, &session).await?;
        self.validate_exam_candidates(ctx, session.period_id, &sections, &student_ids)
            .await?;
        if !student_ids.is_empty() && self.student_repo.is_some() {
            let (sort_settings, details, student_sections) = self
                .resolve_student_sort_context(ctx.tenant_id, session.period_id)
                .await;
            student_ids.sort_by(|a, b| {
                orbis_domain::arabic::compare_student_details(
                    *a,
                    None,
                    details.get(a),
                    student_sections.get(a).map(String::as_str),
                    *b,
                    None,
                    details.get(b),
                    student_sections.get(b).map(String::as_str),
                    &sort_settings,
                )
            });
        }

        let mut room_capacity = Vec::with_capacity(room_ids.len());
        let unique_room_ids: HashSet<Uuid> = room_ids.iter().copied().collect();
        if unique_room_ids.len() != room_ids.len() {
            return Err(DomainError::Validation(
                "Exam hall list contains duplicate rooms".into(),
            ));
        }
        for room_id in room_ids {
            let room = self
                .room_repo
                .find_by_id(room_id)
                .await?
                .ok_or_else(|| DomainError::NotFound(format!("Room {room_id} not found")))?;
            if room.org_id != ctx.tenant_id || !room.is_exam_hall {
                return Err(DomainError::Validation(format!(
                    "Room {} is unavailable as an exam hall",
                    room.name
                )));
            }
            let used = existing
                .iter()
                .filter(|seat| seat.room_id == Some(room_id))
                .count() as i32;
            room_capacity.push((room_id, room.capacity.max(0), used));
        }

        let sequential_fill = matches!(fill_mode.as_deref(), Some("sequential"));
        let mut next_room = 0;
        let mut seatings = Vec::with_capacity(student_ids.len());
        for student_id in student_ids {
            let room_id = if room_capacity.is_empty() {
                None
            } else {
                let available_room = if sequential_fill {
                    (0..room_capacity.len())
                        .find(|&index| room_capacity[index].2 < room_capacity[index].1)
                } else {
                    (0..room_capacity.len())
                        .map(|offset| (next_room + offset) % room_capacity.len())
                        .find(|&index| room_capacity[index].2 < room_capacity[index].1)
                }
                .ok_or_else(|| {
                    DomainError::Validation(
                        "Selected exam halls do not have enough remaining capacity".into(),
                    )
                })?;
                room_capacity[available_room].2 += 1;
                if !sequential_fill {
                    next_room = (available_room + 1) % room_capacity.len();
                }
                Some(room_capacity[available_room].0)
            };

            let seating_number = loop {
                let candidate = format!("{prefix}{next_number:04}");
                next_number = next_number.checked_add(1).ok_or_else(|| {
                    DomainError::Validation("Seating number range is exhausted".into())
                })?;
                if used_numbers.insert(candidate.clone()) {
                    break candidate;
                }
            };
            let seating = SeatingNumber {
                id: Uuid::new_v4(),
                exam_session_id: session_id,
                student_id,
                room_id,
                seating_number,
                created_at: now,
                updated_at: now,
            };
            seatings.push(seating);
        }

        if !seatings.is_empty() {
            self.seating_number_repo.insert_bulk(ctx, &seatings).await?;
        }

        Ok(seatings)
    }

    // ── Secret Numbers ──────────────────────────────────────────────

    /// Resolve the private identity for a secret-marking request. This method
    /// is intentionally permissioned for grade entry and callers must not
    /// return the resolved student identity to the marking operator.
    pub async fn resolve_secret_grade_target(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        secret_number: &str,
    ) -> Result<(Uuid, Uuid, Uuid), DomainError> {
        self.resolve_secret_grade_targets(ctx, schedule_id, &[secret_number.to_owned()])
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| DomainError::NotFound("Secret candidate number not found".into()))
    }

    pub async fn resolve_secret_grade_targets(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        secret_numbers: &[String],
    ) -> Result<Vec<(Uuid, Uuid, Uuid)>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GradeWrite)
            .await?;
        let schedule = self.exam_schedule_in_tenant(ctx, schedule_id).await?;
        let session = self
            .exam_session_in_tenant(ctx, schedule.exam_session_id)
            .await?;
        let requested: HashSet<String> = secret_numbers
            .iter()
            .map(|number| number.trim().to_owned())
            .collect();
        if requested.len() != secret_numbers.len() {
            return Err(DomainError::Validation(
                "A secret-grade batch cannot contain duplicate secret numbers".into(),
            ));
        }
        let secrets = self
            .secret_number_repo
            .find_by_schedule_and_secret_numbers(schedule_id, secret_numbers)
            .await?;
        let mut student_by_number = std::collections::HashMap::new();
        for secret in secrets {
            if student_by_number
                .insert(secret.secret_number.trim().to_owned(), secret.student_id)
                .is_some()
            {
                return Err(DomainError::Conflict(
                    "Secret number is ambiguous in this exam schedule; resolve duplicate assignments before marking".into(),
                ));
            }
        }
        secret_numbers
            .iter()
            .map(|number| {
                let student_id =
                    student_by_number
                        .get(number.trim())
                        .copied()
                        .ok_or_else(|| {
                            DomainError::NotFound("Secret candidate number not found".into())
                        })?;
                Ok((session.period_id, student_id, schedule.section_subject_id))
            })
            .collect()
    }

    pub async fn preview_secret_grade_targets(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        secret_numbers: &[String],
    ) -> Result<(Uuid, Uuid, Vec<Result<Uuid, String>>), DomainError> {
        self.permission_checker
            .check(ctx, Permission::GradeWrite)
            .await?;
        let schedule = self.exam_schedule_in_tenant(ctx, schedule_id).await?;
        let session = self
            .exam_session_in_tenant(ctx, schedule.exam_session_id)
            .await?;
        let secrets = self
            .secret_number_repo
            .find_by_schedule_and_secret_numbers(schedule_id, secret_numbers)
            .await?;
        let mut student_by_number = std::collections::HashMap::<String, Vec<Uuid>>::new();
        for secret in secrets {
            student_by_number
                .entry(secret.secret_number.trim().to_owned())
                .or_default()
                .push(secret.student_id);
        }
        let mut counts = HashSet::<String>::new();
        let matches = secret_numbers
            .iter()
            .map(|number| {
                let normalized = number.trim().to_lowercase();
                if normalized.is_empty() {
                    return Err("Secret number is required".to_owned());
                }
                if !counts.insert(normalized) {
                    return Err("Secret number occurs more than once in this import".to_owned());
                }
                match student_by_number.get(number.trim()).map(Vec::as_slice) {
                    Some([student_id]) => Ok(*student_id),
                    Some([]) | None => {
                        Err("Secret candidate number was not found in this schedule".into())
                    }
                    Some(_) => Err("Secret candidate number is ambiguous in this schedule".into()),
                }
            })
            .collect();
        Ok((session.period_id, schedule.section_subject_id, matches))
    }

    pub async fn assign_secret_number(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        student_id: Uuid,
        secret_number: String,
    ) -> Result<SecretNumber, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SecretNumberGenerate)
            .await?;
        let schedule = self.exam_schedule_in_tenant(ctx, schedule_id).await?;
        let (period_id, section_id, status) = self.schedule_exam_section(ctx, &schedule).await?;
        if !exam_accepts_new_numbers(&status) {
            return Err(DomainError::Conflict(
                "Exam numbers cannot be issued after grading begins".into(),
            ));
        }
        self.validate_exam_candidates(ctx, period_id, &HashSet::from([section_id]), &[student_id])
            .await?;
        let secret_number = secret_number.trim().to_owned();
        if secret_number.is_empty() {
            return Err(DomainError::Validation(
                "Secret number cannot be empty".into(),
            ));
        }

        if let Some(existing) = self
            .secret_number_repo
            .find_by_schedule_and_secret_number(schedule_id, &secret_number)
            .await?
        {
            if existing.student_id == student_id {
                return Ok(existing);
            }
            return Err(DomainError::Conflict(
                "Secret number is already assigned in this exam schedule".into(),
            ));
        }
        if self
            .secret_number_repo
            .find_by_schedule_and_student(schedule_id, student_id)
            .await?
            .is_some()
        {
            return Err(DomainError::Conflict(
                "Student already has a secret number in this exam schedule".into(),
            ));
        }

        let now = Utc::now();
        let id = Uuid::new_v4();

        let secret = SecretNumber {
            id,
            exam_schedule_id: schedule_id,
            student_id,
            secret_number,
            created_at: now,
            updated_at: now,
        };

        self.secret_number_repo.save(ctx, &secret).await?;
        Ok(secret)
    }

    pub async fn list_secret_numbers(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
    ) -> Result<Vec<SecretNumber>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SecretNumberReveal)
            .await?;
        self.exam_schedule_in_tenant(ctx, schedule_id).await?;
        self.secret_number_repo.find_by_schedule(schedule_id).await
    }

    /// Resolve `(academic_period_id, section_subject_id, [(secret_number, student_id)])`
    /// for blind grading without exposing student identities externally.
    pub async fn list_anonymous_secret_candidates(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
    ) -> Result<(Uuid, Uuid, Vec<(String, Uuid)>), DomainError> {
        if self
            .permission_checker
            .check(ctx, Permission::GradeRead)
            .await
            .is_err()
        {
            self.permission_checker
                .check(ctx, Permission::GradeWrite)
                .await?;
        }
        let schedule = self.exam_schedule_in_tenant(ctx, schedule_id).await?;
        let session = self
            .exam_session_in_tenant(ctx, schedule.exam_session_id)
            .await?;
        let mut secrets = self
            .secret_number_repo
            .find_by_schedule(schedule_id)
            .await?;
        secrets.sort_by(|a, b| a.secret_number.cmp(&b.secret_number));
        let candidates = secrets
            .into_iter()
            .map(|secret| (secret.secret_number, secret.student_id))
            .collect();
        Ok((session.period_id, schedule.section_subject_id, candidates))
    }

    pub async fn generate_secret_numbers(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        student_ids: Vec<Uuid>,
    ) -> Result<Vec<SecretNumber>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SecretNumberGenerate)
            .await?;

        let schedule = self.exam_schedule_in_tenant(ctx, schedule_id).await?;

        let now = Utc::now();
        let existing = self
            .secret_number_repo
            .find_by_schedule(schedule_id)
            .await?;
        let mut assigned_students: HashSet<Uuid> =
            existing.iter().map(|secret| secret.student_id).collect();
        let mut used_secrets: HashSet<String> = existing
            .iter()
            .map(|secret| secret.secret_number.clone())
            .collect();
        let mut requested_students = HashSet::new();
        let student_ids: Vec<Uuid> = student_ids
            .into_iter()
            .filter(|student_id| {
                requested_students.insert(*student_id) && !assigned_students.contains(student_id)
            })
            .collect();
        let (period_id, section_id, status) = self.schedule_exam_section(ctx, &schedule).await?;
        if !exam_accepts_new_numbers(&status) {
            return Err(DomainError::Conflict(
                "Exam numbers cannot be issued after grading begins".into(),
            ));
        }
        self.validate_exam_candidates(ctx, period_id, &HashSet::from([section_id]), &student_ids)
            .await?;
        let used_six_digit_numbers = used_secrets
            .iter()
            .filter(|number| {
                number.len() == 6
                    && number.as_bytes().iter().all(u8::is_ascii_digit)
                    && number.as_str() >= "100000"
            })
            .count();
        if student_ids.len() > 900_000usize.saturating_sub(used_six_digit_numbers) {
            return Err(DomainError::Validation(
                "Six-digit secret number space is exhausted for this exam".into(),
            ));
        }
        let mut secrets = Vec::with_capacity(student_ids.len());

        for student_id in student_ids {
            let mut candidate;
            loop {
                let u = Uuid::new_v4();
                let num = (u.as_u128() % 900_000) + 100_000;
                candidate = format!("{:06}", num);
                if used_secrets.insert(candidate.clone()) {
                    break;
                }
            }
            assigned_students.insert(student_id);

            secrets.push(SecretNumber {
                id: Uuid::new_v4(),
                exam_schedule_id: schedule_id,
                student_id,
                secret_number: candidate,
                created_at: now,
                updated_at: now,
            });
        }

        if !secrets.is_empty() {
            self.secret_number_repo.insert_bulk(ctx, &secrets).await?;
        }
        Ok(secrets)
    }

    // ── Exam Proctors ───────────────────────────────────────────────

    pub async fn assign_proctor(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
        room_id: Uuid,
        teacher_id: Uuid,
        is_chief: bool,
    ) -> Result<ExamProctor, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProctorAssign)
            .await?;

        self.exam_schedule_in_tenant(ctx, schedule_id).await?;
        let room = self
            .room_repo
            .find_by_id(room_id)
            .await?
            .filter(|room| room.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Room not found".to_string()))?;
        if !room.is_exam_hall {
            return Err(DomainError::Validation(
                "Room is not enabled as an exam hall".into(),
            ));
        }
        let assigned = self.exam_proctor_repo.find_by_schedule(schedule_id).await?;
        if assigned
            .iter()
            .any(|proctor| proctor.teacher_id == teacher_id)
        {
            return Err(DomainError::Validation(
                "Employee is already assigned to this exam".into(),
            ));
        }
        if is_chief
            && assigned
                .iter()
                .any(|proctor| proctor.room_id == room_id && proctor.is_chief)
        {
            return Err(DomainError::Validation(
                "This exam hall already has a chief proctor".into(),
            ));
        }

        let now = Utc::now();
        let id = Uuid::new_v4();

        let proctor = ExamProctor {
            id,
            exam_schedule_id: schedule_id,
            room_id,
            teacher_id,
            is_chief,
            created_at: now,
            updated_at: now,
        };

        self.exam_proctor_repo.save(ctx, &proctor).await?;
        Ok(proctor)
    }

    pub async fn update_exam_session(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        name: Option<String>,
        name_ar: Option<String>,
        session_type: Option<String>,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
        status: Option<String>,
    ) -> Result<ExamSession, DomainError> {
        let changes_metadata = name.is_some()
            || name_ar.is_some()
            || session_type.is_some()
            || start_date.is_some()
            || end_date.is_some();
        if changes_metadata || status.is_none() {
            self.permission_checker
                .check(ctx, Permission::ExamSessionWrite)
                .await?;
        }
        if let Some(next_status) = status.as_deref() {
            self.permission_checker
                .check(ctx, Permission::ExamSessionActivate)
                .await?;
            if !matches!(
                next_status,
                "draft" | "scheduled" | "active" | "grading" | "completed" | "archived"
            ) {
                return Err(DomainError::Validation(
                    "Invalid exam session status".into(),
                ));
            }
        }
        let mut session = self.exam_session_in_tenant(ctx, id).await?;
        if let Some(next_status) = status.as_deref() {
            if !valid_exam_session_transition(&session.status, next_status) {
                return Err(DomainError::Conflict(
                    "Exam session status cannot move backwards or skip from its current state"
                        .into(),
                ));
            }
        }

        if let Some(n) = name {
            session.name = n;
        }
        if let Some(n) = name_ar {
            session.name_ar = Some(n);
        }
        if let Some(session_type) = session_type {
            session.session_type = session_type;
        }
        if let Some(s) = start_date {
            session.start_date = s;
        }
        if let Some(e) = end_date {
            session.end_date = e;
        }
        let activating = status.as_deref() == Some("active");
        if let Some(st) = status {
            session.status = st;
        }
        validate_exam_session(&session.session_type, session.start_date, session.end_date)?;
        let schedules = self.exam_schedule_repo.find_by_session(id).await?;
        if activating && schedules.is_empty() {
            return Err(DomainError::Conflict(
                "Schedule at least one exam before activating the session".into(),
            ));
        }
        if schedules
            .iter()
            .any(|schedule| !(session.start_date..=session.end_date).contains(&schedule.exam_date))
        {
            return Err(DomainError::Conflict(
                "Session dates must contain every scheduled exam".into(),
            ));
        }
        session.updated_at = Utc::now();

        self.exam_session_repo.save(ctx, &session).await?;
        Ok(session)
    }

    pub async fn delete_exam_session(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamSessionDelete)
            .await?;
        let session = self.exam_session_in_tenant(ctx, id).await?;
        if session.status != "draft"
            || !self
                .exam_schedule_repo
                .find_by_session(id)
                .await?
                .is_empty()
            || !self
                .seating_number_repo
                .find_by_session(id)
                .await?
                .is_empty()
        {
            return Err(DomainError::Conflict(
                "Only an empty draft exam session can be deleted".into(),
            ));
        }

        self.exam_session_repo.delete(ctx, &session).await?;
        Ok(())
    }

    pub async fn delete_exam_schedule(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ExamScheduleWrite)
            .await?;
        let schedule = self.exam_schedule_in_tenant(ctx, id).await?;
        let session = self
            .exam_session_in_tenant(ctx, schedule.exam_session_id)
            .await?;
        if !matches!(session.status.as_str(), "draft" | "scheduled")
            || !self
                .secret_number_repo
                .find_by_schedule(id)
                .await?
                .is_empty()
            || !self
                .exam_proctor_repo
                .find_by_schedule(id)
                .await?
                .is_empty()
            || !self
                .seating_number_repo
                .find_by_session(session.id)
                .await?
                .is_empty()
        {
            return Err(DomainError::Conflict(
                "Remove issued numbers and proctor duties before deleting a draft exam schedule"
                    .into(),
            ));
        }

        self.exam_schedule_repo.delete(ctx, &schedule).await?;
        Ok(())
    }

    pub async fn delete_seating_number(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::SeatingNumberGenerate)
            .await?;
        let record = self
            .seating_number_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam record not found".into()))?;
        let session = self
            .exam_session_in_tenant(ctx, record.exam_session_id)
            .await?;
        if !matches!(session.status.as_str(), "draft" | "scheduled") {
            return Err(DomainError::Conflict(
                "Issued seating numbers cannot be deleted after exam activation".into(),
            ));
        }
        self.seating_number_repo.delete(ctx, &record).await?;
        Ok(())
    }

    pub async fn delete_secret_number(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::SecretNumberGenerate)
            .await?;
        let record = self
            .secret_number_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam record not found".into()))?;
        let schedule = self
            .exam_schedule_in_tenant(ctx, record.exam_schedule_id)
            .await?;
        let session = self
            .exam_session_in_tenant(ctx, schedule.exam_session_id)
            .await?;
        if !matches!(session.status.as_str(), "draft" | "scheduled") {
            return Err(DomainError::Conflict(
                "Issued secret numbers cannot be deleted after exam activation".into(),
            ));
        }
        self.secret_number_repo.delete(ctx, &record).await?;
        Ok(())
    }

    pub async fn delete_proctor(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProctorAssign)
            .await?;
        let record = self
            .exam_proctor_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Exam record not found".into()))?;
        self.exam_schedule_in_tenant(ctx, record.exam_schedule_id)
            .await?;
        self.exam_proctor_repo.delete(ctx, &record).await?;
        Ok(())
    }

    pub async fn list_proctors(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
    ) -> Result<Vec<ExamProctor>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProctorRead)
            .await?;
        self.exam_schedule_in_tenant(ctx, schedule_id).await?;
        self.exam_proctor_repo.find_by_schedule(schedule_id).await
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
mod exam_session_validation_tests {
    use super::{
        eligible_exam_students, exam_times_overlap, valid_exam_session_transition,
        validate_exam_session,
    };
    use chrono::{NaiveDate, NaiveTime};
    use orbis_domain::entities::enrollment::{Enrollment, EnrollmentStatus, StudyMode};
    use orbis_domain::errors::DomainError;
    use std::collections::HashSet;
    use uuid::Uuid;

    #[test]
    fn accepts_supported_types_and_valid_date_ranges() {
        let start = NaiveDate::from_ymd_opt(2026, 10, 16).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 10, 28).unwrap();
        for session_type in ["final", "midterm", "quiz", "practical"] {
            assert!(validate_exam_session(session_type, start, end).is_ok());
        }
    }

    #[test]
    fn rejects_unknown_types_and_end_dates_before_start() {
        let start = NaiveDate::from_ymd_opt(2026, 10, 16).unwrap();
        let earlier = NaiveDate::from_ymd_opt(2026, 10, 15).unwrap();
        assert!(matches!(
            validate_exam_session("unknown", start, start),
            Err(DomainError::Validation(_))
        ));
        assert!(matches!(
            validate_exam_session("final", start, earlier),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn candidates_require_active_period_enrollment_and_matching_section_when_known() {
        let org = Uuid::new_v4();
        let period = Uuid::new_v4();
        let scheduled_section = Uuid::new_v4();
        let other_section = Uuid::new_v4();
        let make = |section| {
            Enrollment::new(
                org,
                period,
                Uuid::new_v4(),
                section,
                "S-1".into(),
                StudyMode::Regular,
            )
        };
        let scheduled = make(Some(scheduled_section));
        let sectionless = make(None);
        let unrelated = make(Some(other_section));
        let mut withdrawn = make(Some(scheduled_section));
        withdrawn.status = EnrollmentStatus::Withdrawn;
        let eligible = eligible_exam_students(
            vec![scheduled.clone(), sectionless.clone(), unrelated, withdrawn],
            org,
            &[period],
            &HashSet::from([scheduled_section]),
        );
        assert_eq!(
            eligible,
            HashSet::from([scheduled.student_id, sectionless.student_id])
        );
    }

    #[test]
    fn annual_enrollment_applies_to_child_exam_period_but_nearest_record_wins() {
        let org = Uuid::new_v4();
        let year = Uuid::new_v4();
        let month = Uuid::new_v4();
        let section = Uuid::new_v4();
        let mut annual = Enrollment::new(
            org,
            year,
            Uuid::new_v4(),
            Some(section),
            "S-1".into(),
            StudyMode::Regular,
        );
        let inherited = annual.student_id;
        let chain = [month, year];
        assert!(
            eligible_exam_students([annual.clone()], org, &chain, &HashSet::from([section]),)
                .contains(&inherited)
        );
        let mut monthly = annual.clone();
        monthly.id = Uuid::new_v4();
        monthly.period_id = month;
        monthly.status = EnrollmentStatus::Withdrawn;
        assert!(
            !eligible_exam_students(
                [annual.clone(), monthly],
                org,
                &chain,
                &HashSet::from([section]),
            )
            .contains(&inherited)
        );
        annual.section_id = Some(Uuid::new_v4());
        assert!(
            !eligible_exam_students([annual], org, &chain, &HashSet::from([section]),)
                .contains(&inherited)
        );
    }

    #[test]
    fn adjacent_exams_do_not_conflict_but_overlapping_exams_do() {
        let time = |hour, minute| NaiveTime::from_hms_opt(hour, minute, 0).unwrap();
        assert!(exam_times_overlap(
            time(8, 0),
            time(10, 0),
            time(9, 30),
            time(11, 0)
        ));
        assert!(!exam_times_overlap(
            time(8, 0),
            time(10, 0),
            time(10, 0),
            time(12, 0)
        ));
    }

    #[test]
    fn session_status_moves_forward_only() {
        for (current, next) in [
            ("draft", "scheduled"),
            ("draft", "active"),
            ("active", "grading"),
            ("grading", "completed"),
            ("completed", "archived"),
        ] {
            assert!(valid_exam_session_transition(current, next));
        }
        for (current, next) in [
            ("active", "draft"),
            ("completed", "active"),
            ("archived", "draft"),
        ] {
            assert!(!valid_exam_session_transition(current, next));
        }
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
