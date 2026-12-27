use crate::context::RequestContext;
use async_trait::async_trait;
use chrono::NaiveDate;
use orbis_domain::entities::audit::{AuditEvent, AuditEventFilter};
use orbis_domain::events::DomainEvent;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use orbis_domain::{
    autopilot::task::{AutopilotTask, TaskStatus},
    entities::{
        academic_calendar::AcademicCalendar,
        academic_period::AcademicPeriod,
        account::Account,
        account_balance::AccountBalance,
        assessment_scheme::AssessmentScheme,
        attendance::Attendance,
        behavior_record::BehaviorRecord,
        cost_center::CostCenter,
        currency::Currency,
        device::UserDevice,
        discount_template::DiscountTemplate,
        document::Document,
        document_requirement::DocumentRequirement,
        employee::{Employee, EmployeeDetail},
        enrollment::{Enrollment, EnrollmentStatus},
        exam_committee::{ExamCommittee, ExamCommitteeAssignment},
        exam_control_ops::ExamCustodyLog,
        exam_proctor::ExamProctor,
        exam_schedule::ExamSchedule,
        exam_session::ExamSession,
        exchange_rate::ExchangeRate,
        fee_template::FeeTemplate,
        folder::Folder,
        grade::Grade,
        group::{Group, GroupDetail, GroupMemberInfo, UserGroupMembership},
        identity::UserIdentity,
        integration::{IntegrationConfig, IntegrationSecret},
        journal_entry::JournalEntry,
        mfa::{MfaFactor, MfaRecoveryCode},
        org_unit::OrgUnit,
        organization::Organization,
        override_request::AcademicOverrideRequest,
        payment::Payment,
        period_type::PeriodType,
        person::Person,
        prerequisite::Prerequisite,
        progression::{ProgressionDetail, ProgressionJob},
        role::Role,
        role_permission::RolePermission,
        room::Room,
        scheduled_lesson::ScheduledLesson,
        seating_number::SeatingNumber,
        secret_number::SecretNumber,
        section::Section,
        section_subject::SectionSubject,
        settings::OrganizationSettings,
        student::{Student, StudentDetail},
        student_fee::StudentFee,
        student_fee::{FinanceOverviewSummary, StudentFeeCurrencySummary},
        student_guardian::StudentGuardian,
        subject::Subject,
        time_slot::TimeSlot,
        user::User,
        user_role_assignment::UserRoleAssignment,
        workflow::{WorkflowAction, WorkflowExecution, WorkflowRule},
    },
    errors::DomainError,
    queries::filters::{EnrollmentFilter, PaginatedList, PaginationParams, StudentFilter},
};

// =========================================================================
// Organization & Unit
// =========================================================================

#[async_trait]
pub trait OrganizationRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Organization>, DomainError>;
    async fn find_by_slug(&self, slug: &str) -> Result<Option<Organization>, DomainError>;
    async fn find_first(&self) -> Result<Option<Organization>, DomainError>;
    async fn list_all(&self) -> Result<Vec<Organization>, DomainError>;
    async fn save(&self, ctx: &RequestContext, org: &Organization) -> Result<(), DomainError>;
}

#[async_trait]
pub trait OrgUnitRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<OrgUnit>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<OrgUnit>, DomainError>;
    async fn find_children(&self, parent_id: Uuid) -> Result<Vec<OrgUnit>, DomainError>;
    async fn find_descendants(
        &self,
        org_id: Uuid,
        path_prefix: &str,
    ) -> Result<Vec<OrgUnit>, DomainError>;
    async fn count_branches(&self, org_id: Uuid) -> Result<u32, DomainError>;
    async fn save(&self, ctx: &RequestContext, unit: &OrgUnit) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError>;
}

// =========================================================================
// User, Identity, MFA & Device
// =========================================================================

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, DomainError>;
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<User>, DomainError>;
    async fn active_ids_by_person(
        &self,
        org_id: Uuid,
        person_id: Uuid,
    ) -> Result<Vec<Uuid>, DomainError> {
        Ok(self
            .find_by_org(org_id)
            .await?
            .into_iter()
            .filter(|user| {
                user.org_id == org_id
                    && user.person_id == person_id
                    && !user.is_deleted
                    && user.status == "active"
            })
            .map(|user| user.id)
            .collect())
    }
    async fn save(&self, user: &User) -> Result<(), DomainError>;
    async fn create_with_person(
        &self,
        ctx: &RequestContext,
        person: &Person,
        user: &User,
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait PersonRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Person>, DomainError>;
    async fn find_by_national_id(
        &self,
        org_id: Option<Uuid>,
        national_id: &str,
    ) -> Result<Option<Person>, DomainError> {
        let _ = (org_id, national_id);
        Ok(None)
    }
    async fn find_by_email(
        &self,
        org_id: Option<Uuid>,
        email: &str,
    ) -> Result<Option<Person>, DomainError> {
        let _ = (org_id, email);
        Ok(None)
    }
    async fn find_by_phone(
        &self,
        org_id: Option<Uuid>,
        phone: &str,
    ) -> Result<Option<Person>, DomainError> {
        let _ = (org_id, phone);
        Ok(None)
    }
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Person>, DomainError> {
        let _ = org_id;
        Ok(vec![])
    }
    async fn save(&self, person: &Person) -> Result<(), DomainError>;
    async fn save_with_event(
        &self,
        person: &Person,
        ctx: &RequestContext,
        event: &DomainEvent,
        org_unit_id: Option<Uuid>,
    ) -> Result<(), DomainError>;
    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        let _ = id;
        Ok(())
    }
}

#[async_trait]
pub trait UserIdentityRepository: Send + Sync {
    async fn find_by_provider(
        &self,
        provider: &str,
        provider_user_id: &str,
    ) -> Result<Option<UserIdentity>, DomainError>;
    async fn find_by_user(&self, user_id: Uuid) -> Result<Vec<UserIdentity>, DomainError>;
    async fn save(&self, identity: &UserIdentity) -> Result<(), DomainError>;
    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait UserDeviceRepository: Send + Sync {
    async fn find_by_user(&self, user_id: Uuid) -> Result<Vec<UserDevice>, DomainError>;
    async fn find_by_device_id(
        &self,
        user_id: Uuid,
        device_id: &str,
    ) -> Result<Option<UserDevice>, DomainError>;
    async fn save(&self, device: &UserDevice) -> Result<(), DomainError>;
    /// Revoke all sessions linked to this device and remove its registration atomically.
    async fn revoke_for_user(&self, user_id: Uuid, device_id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait SessionRepository: Send + Sync {
    async fn find_by_id(
        &self,
        id: Uuid,
    ) -> Result<Option<orbis_domain::entities::session::Session>, DomainError>;
    async fn find_by_token(
        &self,
        token_hash: &str,
    ) -> Result<Option<orbis_domain::entities::session::Session>, DomainError>;
    async fn find_by_refresh_token(
        &self,
        refresh_token_hash: &str,
    ) -> Result<Option<orbis_domain::entities::session::Session>, DomainError>;
    async fn find_active_by_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::session::Session>, DomainError>;
    async fn save(
        &self,
        session: &orbis_domain::entities::session::Session,
    ) -> Result<(), DomainError>;
    async fn touch_last_active(
        &self,
        session_id: Uuid,
        at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), DomainError>;
    async fn revoke_by_id(&self, session_id: Uuid, reason: &str) -> Result<bool, DomainError>;
    async fn revoke_family(&self, family_id: &str, reason: &str) -> Result<u64, DomainError>;
    async fn revoke_all_for_user(
        &self,
        user_id: Uuid,
        except_session_id: Option<Uuid>,
        reason: &str,
    ) -> Result<u64, DomainError>;
    async fn invalidate(&self, token_hash: &str) -> Result<(), DomainError>;
    async fn consume_mfa_challenge(&self, token_hash: &str) -> Result<bool, DomainError>;
    async fn cleanup_expired(
        &self,
        before: chrono::DateTime<chrono::Utc>,
    ) -> Result<u64, DomainError>;
}

#[async_trait]
pub trait MfaFactorRepository: Send + Sync {
    async fn find_by_user(&self, user_id: Uuid) -> Result<Vec<MfaFactor>, DomainError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<MfaFactor>, DomainError>;
    async fn save(&self, factor: &MfaFactor) -> Result<(), DomainError>;
    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait MfaRecoveryCodeRepository: Send + Sync {
    async fn find_active_by_user(&self, user_id: Uuid)
    -> Result<Vec<MfaRecoveryCode>, DomainError>;
    async fn save_all(&self, codes: &[MfaRecoveryCode]) -> Result<(), DomainError>;
    async fn mark_used(&self, id: Uuid) -> Result<bool, DomainError>;
}

// =========================================================================
// Calendar
// =========================================================================

#[async_trait]
pub trait AcademicCalendarRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<AcademicCalendar>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<AcademicCalendar>, DomainError>;
    async fn find_current(&self, org_id: Uuid) -> Result<Option<AcademicCalendar>, DomainError>;
    async fn save(&self, ctx: &RequestContext, year: &AcademicCalendar) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait AcademicPeriodRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<AcademicPeriod>, DomainError>;
    async fn find_by_year(&self, year_id: Uuid) -> Result<Vec<AcademicPeriod>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<AcademicPeriod>, DomainError>;
    async fn find_current(&self, year_id: Uuid) -> Result<Option<AcademicPeriod>, DomainError>;
    async fn save(&self, ctx: &RequestContext, period: &AcademicPeriod) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait PeriodTypeRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<PeriodType>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<PeriodType>, DomainError>;
}

#[async_trait]
pub trait AcademicFrameworkRepository: Send + Sync {
    async fn list_calendars(
        &self,
        org_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::academic_calendar::AcademicCalendar>, DomainError>;
    async fn find_calendar(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<orbis_domain::entities::academic_calendar::AcademicCalendar>, DomainError>;
    async fn find_calendar_by_code(
        &self,
        org_id: Uuid,
        code: &str,
    ) -> Result<Option<orbis_domain::entities::academic_calendar::AcademicCalendar>, DomainError>;
    async fn save_calendar(
        &self,
        calendar: &orbis_domain::entities::academic_calendar::AcademicCalendar,
    ) -> Result<(), DomainError>;
    async fn list_period_types(
        &self,
        org_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::academic_calendar::PeriodType>, DomainError>;
    async fn find_period_type(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<orbis_domain::entities::academic_calendar::PeriodType>, DomainError>;
    async fn find_period_type_by_code(
        &self,
        org_id: Uuid,
        code: &str,
    ) -> Result<Option<orbis_domain::entities::academic_calendar::PeriodType>, DomainError>;
    async fn save_period_type(
        &self,
        period_type: &orbis_domain::entities::academic_calendar::PeriodType,
    ) -> Result<(), DomainError>;
    async fn list_calendar_periods(
        &self,
        org_id: Uuid,
        calendar_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::academic_calendar::AcademicPeriod>, DomainError>;
    async fn find_calendar_period(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<orbis_domain::entities::academic_calendar::AcademicPeriod>, DomainError>;
    async fn save_calendar_period(
        &self,
        period: &orbis_domain::entities::academic_calendar::AcademicPeriod,
    ) -> Result<(), DomainError>;
    async fn find_course(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<orbis_domain::entities::subject::Subject>, DomainError>;
    async fn list_courses(
        &self,
        org_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::subject::Subject>, DomainError>;
    async fn find_course_by_code(
        &self,
        org_id: Uuid,
        code: &str,
    ) -> Result<Option<orbis_domain::entities::subject::Subject>, DomainError>;
    async fn save_course(
        &self,
        course: &orbis_domain::entities::subject::Subject,
    ) -> Result<(), DomainError>;
    async fn find_section_subject(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<orbis_domain::entities::section_subject::SectionSubject>, DomainError>;
    async fn list_section_subjects(
        &self,
        org_id: Uuid,
        course_id: Option<Uuid>,
    ) -> Result<Vec<orbis_domain::entities::section_subject::SectionSubject>, DomainError>;
    async fn save_section_subject(
        &self,
        offering: &orbis_domain::entities::section_subject::SectionSubject,
    ) -> Result<(), DomainError>;
    async fn find_enrollment_attempt(
        &self,
        org_id: Uuid,
        offering_id: Uuid,
        student_id: Uuid,
        attempt_number: u32,
    ) -> Result<Option<orbis_domain::entities::enrollment::Enrollment>, DomainError>;
    async fn list_enrollments(
        &self,
        org_id: Uuid,
        offering_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::enrollment::Enrollment>, DomainError>;
    async fn save_enrollment(
        &self,
        enrollment: &orbis_domain::entities::enrollment::Enrollment,
    ) -> Result<(), DomainError>;
}

// =========================================================================
// Student & Enrollment
// =========================================================================

#[async_trait]
pub trait StudentRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Student>, DomainError>;
    async fn find_by_ids(&self, ids: &[Uuid]) -> Result<Vec<Student>, DomainError> {
        let mut students = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(student) = self.find_by_id(*id).await? {
                students.push(student);
            }
        }
        Ok(students)
    }
    async fn find_by_user_id(
        &self,
        org_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Student>, DomainError> {
        let _ = (org_id, user_id);
        Ok(None)
    }
    async fn find_detail_by_id(&self, id: Uuid) -> Result<Option<StudentDetail>, DomainError>;
    async fn find_details_by_ids(&self, ids: &[Uuid]) -> Result<Vec<StudentDetail>, DomainError> {
        let mut details = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(detail) = self.find_detail_by_id(*id).await? {
                details.push(detail);
            }
        }
        Ok(details)
    }
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Student>, DomainError>;
    async fn find_deleted_by_org(&self, _org_id: Uuid) -> Result<Vec<StudentDetail>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_active_details_by_org(
        &self,
        org_id: Uuid,
    ) -> Result<Vec<StudentDetail>, DomainError> {
        let students = self.find_by_org(org_id).await?;
        let mut details = Vec::with_capacity(students.len());
        for student in students {
            if let Some(detail) = self.find_detail_by_id(student.id).await? {
                details.push(detail);
            }
        }
        Ok(details)
    }
    async fn list(
        &self,
        org_id: Uuid,
        filter: StudentFilter,
    ) -> Result<PaginatedList<StudentDetail>, DomainError>;
    async fn find_by_student_number(
        &self,
        org_id: Uuid,
        number: &str,
    ) -> Result<Option<Student>, DomainError>;
    async fn find_by_student_numbers(
        &self,
        org_id: Uuid,
        numbers: &[String],
    ) -> Result<Vec<Student>, DomainError> {
        let mut students = Vec::new();
        for number in numbers {
            if let Some(student) = self.find_by_student_number(org_id, number).await? {
                students.push(student);
            }
        }
        Ok(students)
    }
    async fn find_by_national_id(
        &self,
        org_id: Uuid,
        national_id: &str,
    ) -> Result<Option<Student>, DomainError>;
    async fn find_by_person_id(&self, person_id: Uuid) -> Result<Option<Student>, DomainError> {
        let _ = person_id;
        Ok(None)
    }
    async fn save(&self, student: &Student) -> Result<(), DomainError>;
    async fn save_with_event(
        &self,
        student: &Student,
        ctx: &RequestContext,
        event: &DomainEvent,
    ) -> Result<(), DomainError>;
    async fn save_withdrawal_status_change(
        &self,
        student: &Student,
        ctx: &RequestContext,
        event: &DomainEvent,
    ) -> Result<(), DomainError>;
    async fn create_with_license_limit(
        &self,
        student: &Student,
        max_students: Option<u64>,
    ) -> Result<(), DomainError> {
        if let Some(max_students) = max_students {
            let current = self.find_by_org(student.org_id).await?.len() as u64;
            if current.saturating_add(1) > max_students {
                return Err(DomainError::LicenseRequired(format!(
                    "The student quota of {max_students} has been reached"
                )));
            }
        }
        self.save(student).await
    }
    async fn update_status(&self, id: Uuid, status: &str) -> Result<(), DomainError>;
    async fn update_status_batch(&self, ids: &[Uuid], status: &str) -> Result<usize, DomainError>;
    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait GradeImportRepository: Send + Sync {
    async fn create(
        &self,
        job: &orbis_domain::entities::grade_import::GradeImportJob,
        rows: &[orbis_domain::entities::grade_import::GradeImportRow],
    ) -> Result<(), DomainError>;
    async fn find_job(
        &self,
        org_id: Uuid,
        job_id: Uuid,
    ) -> Result<Option<orbis_domain::entities::grade_import::GradeImportJob>, DomainError>;
    async fn find_rows(
        &self,
        org_id: Uuid,
        job_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::grade_import::GradeImportRow>, DomainError>;
    async fn update_status(
        &self,
        org_id: Uuid,
        job_id: Uuid,
        expected_status: orbis_domain::entities::grade_import::GradeImportStatus,
        status: orbis_domain::entities::grade_import::GradeImportStatus,
        commit_error: Option<String>,
        committed_at: Option<chrono::DateTime<chrono::Utc>>,
        grade_ids: &[Uuid],
    ) -> Result<(), DomainError>;
    async fn approve_secret_job(
        &self,
        org_id: Uuid,
        job_id: Uuid,
        approver_id: Uuid,
    ) -> Result<(), DomainError>;
}

#[derive(serde::Serialize)]
pub struct EnrollmentBillingStatus {
    pub status: String,
    pub error: Option<String>,
}

#[async_trait]
pub trait EnrollmentRepository: Send + Sync {
    async fn billing_job_status(
        &self,
        _org_id: Uuid,
        _enrollment_id: Uuid,
    ) -> Result<Option<EnrollmentBillingStatus>, DomainError> {
        Ok(None)
    }
    async fn retry_billing_job(
        &self,
        _org_id: Uuid,
        _enrollment_id: Uuid,
    ) -> Result<(), DomainError> {
        Ok(())
    }
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Enrollment>, DomainError>;
    async fn find_by_ids(&self, ids: &[Uuid]) -> Result<Vec<Enrollment>, DomainError> {
        let mut enrollments = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(enrollment) = self.find_by_id(*id).await? {
                enrollments.push(enrollment);
            }
        }
        Ok(enrollments)
    }
    async fn find_by_org_students_and_periods(
        &self,
        org_id: Uuid,
        student_ids: &[Uuid],
        period_ids: &[Uuid],
    ) -> Result<Vec<Enrollment>, DomainError> {
        if student_ids.is_empty() || period_ids.is_empty() {
            return Ok(Vec::new());
        }
        let periods = period_ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        let mut enrollments = Vec::new();
        for student_id in student_ids {
            enrollments.extend(self.find_by_student(*student_id).await?.into_iter().filter(
                |enrollment| enrollment.org_id == org_id && periods.contains(&enrollment.period_id),
            ));
        }
        Ok(enrollments)
    }
    async fn list(
        &self,
        org_id: Uuid,
        filter: EnrollmentFilter,
    ) -> Result<PaginatedList<Enrollment>, DomainError>;
    async fn find_by_student(&self, student_id: Uuid) -> Result<Vec<Enrollment>, DomainError>;
    async fn find_by_section(&self, section_id: Uuid) -> Result<Vec<Enrollment>, DomainError>;
    async fn find_by_period(&self, period_id: Uuid) -> Result<Vec<Enrollment>, DomainError>;
    async fn save(&self, enrollment: &Enrollment) -> Result<(), DomainError>;
    async fn save_with_event(
        &self,
        enrollment: &Enrollment,
        ctx: &RequestContext,
        event: &DomainEvent,
        org_unit_id: Option<Uuid>,
    ) -> Result<(), DomainError>;

    async fn save_with_capacity(
        &self,
        enrollment: &mut Enrollment,
        default_capacity: i32,
        allow_waitlist: bool,
        capacity_override: Option<AcademicOverrideRequest>,
        admission_override: Option<AcademicOverrideRequest>,
    ) -> Result<EnrollmentSaveResult, DomainError> {
        self.save_with_capacity_impl(
            enrollment,
            default_capacity,
            allow_waitlist,
            capacity_override,
            admission_override,
            None,
            None,
            None,
            None,
        )
        .await
    }
    async fn save_with_capacity_with_event(
        &self,
        enrollment: &mut Enrollment,
        default_capacity: i32,
        allow_waitlist: bool,
        capacity_override: Option<AcademicOverrideRequest>,
        admission_override: Option<AcademicOverrideRequest>,
        ctx: &RequestContext,
        event: &DomainEvent,
        org_unit_id: Option<Uuid>,
    ) -> Result<EnrollmentSaveResult, DomainError>;
    async fn create_student_registration(
        &self,
        student: &Student,
        new_person: Option<&Person>,
        max_students: Option<u64>,
        initial_enrollment: Option<(
            &mut Enrollment,
            i32,
            bool,
            Option<AcademicOverrideRequest>,
            Option<AcademicOverrideRequest>,
            &DomainEvent,
        )>,
        ctx: &RequestContext,
    ) -> Result<Option<EnrollmentSaveResult>, DomainError>;
    #[doc(hidden)]
    async fn save_with_capacity_impl(
        &self,
        enrollment: &mut Enrollment,
        default_capacity: i32,
        allow_waitlist: bool,
        capacity_override: Option<AcademicOverrideRequest>,
        admission_override: Option<AcademicOverrideRequest>,
        ctx: Option<&RequestContext>,
        event: Option<&DomainEvent>,
        org_unit_id: Option<Uuid>,
        registration: Option<(&Student, Option<&Person>, Option<u64>)>,
    ) -> Result<EnrollmentSaveResult, DomainError>;
    async fn save_batch(&self, enrollments: &[Enrollment]) -> Result<(), DomainError>;
    async fn update_status_batch(
        &self,
        enrollment_ids: &[Uuid],
        status: EnrollmentStatus,
    ) -> Result<(), DomainError>;
}

pub struct EnrollmentSaveResult {
    pub capacity_breach: Option<(i32, i32)>,
    pub override_request: Option<AcademicOverrideRequest>,
    pub override_requests: Vec<AcademicOverrideRequest>,
}

#[async_trait]
pub trait AuditEventRepository: Send + Sync {
    async fn save(&self, event: &AuditEvent) -> Result<(), DomainError>;
    async fn list(
        &self,
        org_id: Uuid,
        filter: AuditEventFilter,
    ) -> Result<Vec<AuditEvent>, DomainError>;
}

#[async_trait]
pub trait StudentGuardianRepository: Send + Sync {
    async fn find_by_student(&self, student_id: Uuid) -> Result<Vec<StudentGuardian>, DomainError>;
    async fn find_by_guardian(
        &self,
        guardian_id: Uuid,
    ) -> Result<Vec<StudentGuardian>, DomainError>;
    async fn save(&self, guardian: &StudentGuardian) -> Result<(), DomainError>;
    async fn delete(&self, student_id: Uuid, guardian_id: Uuid) -> Result<(), DomainError>;
}

pub use StudentGuardianRepository as GuardianRepository;

#[async_trait]
pub trait GpaRecordRepository: Send + Sync {
    async fn find_by_student_in_org(
        &self,
        org_id: Uuid,
        student_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::gpa_record::CumulativeGpaRecord>, DomainError>;
    async fn find_by_student(
        &self,
        student_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::gpa_record::CumulativeGpaRecord>, DomainError>;
    async fn find_by_student_and_period(
        &self,
        student_id: Uuid,
        period_id: Uuid,
    ) -> Result<Option<orbis_domain::entities::gpa_record::CumulativeGpaRecord>, DomainError>;
    async fn save(
        &self,
        record: &orbis_domain::entities::gpa_record::CumulativeGpaRecord,
    ) -> Result<(), DomainError>;
}

// =========================================================================
// Academic
// =========================================================================

#[async_trait]
pub trait SubjectRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Subject>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Subject>, DomainError>;
    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::SubjectFilter,
    ) -> Result<PaginatedList<Subject>, DomainError>;
    async fn save(&self, subject: &Subject) -> Result<(), DomainError>;
}

#[derive(Debug, Clone)]
pub struct SectionSummaryItem {
    pub section: Section,
    pub active_students: u64,
    pub subject_count: u64,
}

#[derive(Debug, Clone, Default)]
pub struct SectionsSummary {
    pub period_id: Option<Uuid>,
    pub total_enrolled_students: u64,
    pub total_capacity: u64,
    pub branch_capacity: u64,
    pub effective_capacity: u64,
    pub occupancy_rate: f64,
    pub total_subjects: u64,
    pub total_rooms: u64,
    pub rooms_capacity: u64,
    pub items: Vec<SectionSummaryItem>,
}

#[async_trait]
pub trait SectionRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Section>, DomainError>;
    async fn find_by_period(&self, period_id: Uuid) -> Result<Vec<Section>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Section>, DomainError>;
    async fn find_deleted_by_org(&self, _org_id: Uuid) -> Result<Vec<Section>, DomainError> {
        Ok(Vec::new())
    }
    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::SectionFilter,
    ) -> Result<PaginatedList<Section>, DomainError>;
    async fn get_summary(
        &self,
        org_id: Uuid,
        period_id: Option<Uuid>,
    ) -> Result<SectionsSummary, DomainError>;
    async fn save(&self, section: &Section) -> Result<(), DomainError>;
}

#[async_trait]
pub trait SectionSubjectRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<SectionSubject>, DomainError>;
    async fn find_by_section_subject_period(
        &self,
        section_id: Uuid,
        subject_id: Uuid,
        period_id: Uuid,
    ) -> Result<Option<SectionSubject>, DomainError>;
    async fn find_by_section(&self, section_id: Uuid) -> Result<Vec<SectionSubject>, DomainError>;
    async fn find_by_section_and_period(
        &self,
        section_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<SectionSubject>, DomainError>;
    async fn find_by_period(&self, period_id: Uuid) -> Result<Vec<SectionSubject>, DomainError>;
    async fn find_by_teacher(
        &self,
        teacher_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<SectionSubject>, DomainError>;
    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::SectionSubjectFilter,
    ) -> Result<PaginatedList<SectionSubject>, DomainError>;
    async fn has_dependencies(&self, id: Uuid) -> Result<bool, DomainError>;
    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;
    async fn save(&self, section_subject: &SectionSubject) -> Result<(), DomainError>;
}

#[async_trait]
pub trait PrerequisiteRepository: Send + Sync {
    async fn find_by_subject(&self, subject_id: Uuid) -> Result<Vec<Prerequisite>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Prerequisite>, DomainError>;
    async fn save(&self, prereq: &Prerequisite) -> Result<(), DomainError>;
    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;
}

// =========================================================================
// Assessment
// =========================================================================

#[async_trait]
pub trait AssessmentSchemeRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<AssessmentScheme>, DomainError>;
    async fn find_by_ids(
        &self,
        org_id: Uuid,
        ids: &[Uuid],
    ) -> Result<Vec<AssessmentScheme>, DomainError> {
        let mut schemes = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(scheme) = self.find_by_org_and_id(org_id, *id).await? {
                schemes.push(scheme);
            }
        }
        Ok(schemes)
    }
    async fn find_by_org_and_id(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<AssessmentScheme>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<AssessmentScheme>, DomainError>;
    async fn save(
        &self,
        ctx: &RequestContext,
        scheme: &AssessmentScheme,
    ) -> Result<(), DomainError>;
    async fn delete(
        &self,
        ctx: &RequestContext,
        scheme: &AssessmentScheme,
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait GradeRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Grade>, DomainError>;
    async fn find_by_student(&self, student_id: Uuid) -> Result<Vec<Grade>, DomainError>;
    async fn find_by_student_and_period(
        &self,
        student_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<Grade>, DomainError>;
    async fn find_by_org_student_and_period(
        &self,
        org_id: Uuid,
        student_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<Grade>, DomainError>;
    async fn find_by_org_student_and_periods(
        &self,
        org_id: Uuid,
        student_id: Uuid,
        period_ids: &[Uuid],
    ) -> Result<Vec<Grade>, DomainError> {
        let mut grades = Vec::new();
        for period_id in period_ids {
            grades.extend(
                self.find_by_org_student_and_period(org_id, student_id, *period_id)
                    .await?,
            );
        }
        Ok(grades)
    }
    async fn find_by_student_and_subject(
        &self,
        student_id: Uuid,
        section_subject_id: Uuid,
    ) -> Result<Vec<Grade>, DomainError>;
    async fn find_by_org_student_and_subject(
        &self,
        org_id: Uuid,
        student_id: Uuid,
        section_subject_id: Uuid,
    ) -> Result<Vec<Grade>, DomainError>;
    async fn find_by_org_and_student(
        &self,
        org_id: Uuid,
        student_id: Uuid,
    ) -> Result<Vec<Grade>, DomainError>;
    async fn find_by_enrollment(&self, enrollment_id: Uuid) -> Result<Vec<Grade>, DomainError>;
    async fn find_by_section_subject(
        &self,
        section_subject_id: Uuid,
    ) -> Result<Vec<Grade>, DomainError>;
    async fn find_by_org_and_section_subject(
        &self,
        org_id: Uuid,
        section_subject_id: Uuid,
    ) -> Result<Vec<Grade>, DomainError>;
    async fn has_grades_for_section_subject(
        &self,
        org_id: Uuid,
        section_subject_id: Uuid,
    ) -> Result<bool, DomainError> {
        Ok(!self
            .find_by_org_and_section_subject(org_id, section_subject_id)
            .await?
            .is_empty())
    }
    async fn has_grades_for_period(
        &self,
        _org_id: Uuid,
        _period_id: Uuid,
    ) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn find_by_org_section_subject_and_students(
        &self,
        org_id: Uuid,
        section_subject_id: Uuid,
        student_ids: &[Uuid],
        period_ids: &[Uuid],
    ) -> Result<Vec<Grade>, DomainError> {
        if student_ids.is_empty() || period_ids.is_empty() {
            return Ok(Vec::new());
        }
        let student_ids = student_ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        let period_ids = period_ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        Ok(self
            .find_by_org_and_section_subject(org_id, section_subject_id)
            .await?
            .into_iter()
            .filter(|grade| {
                student_ids.contains(&grade.student_id) && period_ids.contains(&grade.period_id)
            })
            .collect())
    }
    async fn find_by_natural_key(
        &self,
        org_id: Uuid,
        student_id: Uuid,
        period_id: Uuid,
        section_subject_id: Uuid,
        component_code: Option<&str>,
        component_id: Option<Uuid>,
    ) -> Result<Option<Grade>, DomainError> {
        let code = component_code
            .map(str::trim)
            .filter(|value| !value.is_empty());
        Ok(self
            .find_by_org_and_section_subject(org_id, section_subject_id)
            .await?
            .into_iter()
            .find(|grade| {
                if grade.student_id != student_id || grade.period_id != period_id {
                    return false;
                }
                match code {
                    Some(code) => {
                        grade
                            .component_code
                            .as_deref()
                            .is_some_and(|existing| existing.trim().eq_ignore_ascii_case(code))
                            || (grade.component_code.is_none()
                                && component_id.is_some()
                                && grade.component_id == component_id)
                    }
                    None => grade.component_id == component_id && grade.component_code.is_none(),
                }
            }))
    }
    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::GradeFilter,
    ) -> Result<PaginatedList<Grade>, DomainError>;
    async fn save(&self, grade: &Grade, ctx: &RequestContext) -> Result<Grade, DomainError>;
    async fn save_batch(
        &self,
        grades: &[Grade],
        ctx: &RequestContext,
    ) -> Result<Vec<Grade>, DomainError>;
    async fn delete(&self, id: Uuid, actor_id: Option<Uuid>) -> Result<(), DomainError>;
}

#[async_trait]
pub trait AttendanceRepository: Send + Sync {
    async fn find_by_id(&self, org_id: Uuid, id: Uuid) -> Result<Option<Attendance>, DomainError>;
    async fn find_by_section_and_date(
        &self,
        org_id: Uuid,
        section_id: Uuid,
        date: NaiveDate,
    ) -> Result<Vec<Attendance>, DomainError>;
    async fn find_by_student(&self, student_id: Uuid) -> Result<Vec<Attendance>, DomainError>;
    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::AttendanceFilter,
    ) -> Result<PaginatedList<Attendance>, DomainError>;
    async fn save(&self, attendance: &Attendance, ctx: &RequestContext) -> Result<(), DomainError>;
    async fn save_batch(
        &self,
        attendances: &[Attendance],
        ctx: &RequestContext,
    ) -> Result<(), DomainError>;
    async fn delete(&self, id: Uuid, ctx: &RequestContext) -> Result<(), DomainError>;
    async fn find_by_exam_schedule(
        &self,
        _org_id: Uuid,
        _schedule_id: Uuid,
    ) -> Result<Vec<Attendance>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_by_exam_session(
        &self,
        _org_id: Uuid,
        _session_id: Uuid,
    ) -> Result<Vec<Attendance>, DomainError> {
        Ok(Vec::new())
    }
}

#[async_trait]
pub trait BehaviorRecordRepository: Send + Sync {
    async fn find_by_id(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<BehaviorRecord>, DomainError>;
    async fn find_by_student(
        &self,
        org_id: Uuid,
        student_id: Uuid,
    ) -> Result<Vec<BehaviorRecord>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<BehaviorRecord>, DomainError>;
    async fn save(&self, record: &BehaviorRecord, ctx: &RequestContext) -> Result<(), DomainError>;
    async fn delete(&self, id: Uuid, ctx: &RequestContext) -> Result<(), DomainError>;
    async fn find_by_exam_schedule(
        &self,
        _org_id: Uuid,
        _schedule_id: Uuid,
    ) -> Result<Vec<Attendance>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_by_exam_session(
        &self,
        _org_id: Uuid,
        _session_id: Uuid,
    ) -> Result<Vec<Attendance>, DomainError> {
        Ok(Vec::new())
    }
}

// =========================================================================
// Scheduling & Exam
// =========================================================================

#[async_trait]
pub trait RoomRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Room>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Room>, DomainError>;
    async fn save(&self, ctx: &RequestContext, room: &Room) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, room: &Room) -> Result<(), DomainError>;
}

#[async_trait]
pub trait TimeSlotRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<TimeSlot>, DomainError>;
    async fn find_by_period(&self, period_id: Uuid) -> Result<Vec<TimeSlot>, DomainError>;
    async fn save(&self, ctx: &RequestContext, slot: &TimeSlot) -> Result<(), DomainError>;
    async fn save_bulk(&self, ctx: &RequestContext, slots: &[TimeSlot]) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, slot: &TimeSlot) -> Result<(), DomainError>;
}

#[async_trait]
pub trait ScheduledLessonRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ScheduledLesson>, DomainError>;
    async fn find_by_section(&self, section_id: Uuid) -> Result<Vec<ScheduledLesson>, DomainError>;
    async fn find_by_teacher(&self, teacher_id: Uuid) -> Result<Vec<ScheduledLesson>, DomainError>;
    async fn find_by_section_subject(
        &self,
        section_subject_id: Uuid,
    ) -> Result<Vec<ScheduledLesson>, DomainError>;
    async fn find_by_period(&self, period_id: Uuid) -> Result<Vec<ScheduledLesson>, DomainError>;
    async fn save(&self, ctx: &RequestContext, lesson: &ScheduledLesson)
    -> Result<(), DomainError>;
    async fn save_bulk(
        &self,
        ctx: &RequestContext,
        lessons: &[ScheduledLesson],
    ) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait ExamSessionRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ExamSession>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<ExamSession>, DomainError>;
    async fn find_by_period(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<ExamSession>, DomainError>;
    async fn save(&self, ctx: &RequestContext, session: &ExamSession) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, session: &ExamSession) -> Result<(), DomainError>;
}

#[async_trait]
pub trait ExamScheduleRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ExamSchedule>, DomainError>;
    async fn find_by_session(&self, session_id: Uuid) -> Result<Vec<ExamSchedule>, DomainError>;
    async fn save(&self, ctx: &RequestContext, schedule: &ExamSchedule) -> Result<(), DomainError>;
    async fn save_bulk(
        &self,
        ctx: &RequestContext,
        schedules: &[ExamSchedule],
    ) -> Result<(), DomainError>;
    async fn delete(
        &self,
        ctx: &RequestContext,
        schedule: &ExamSchedule,
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait SeatingNumberRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<SeatingNumber>, DomainError>;
    async fn find_by_session(&self, session_id: Uuid) -> Result<Vec<SeatingNumber>, DomainError>;
    async fn find_by_session_and_student(
        &self,
        session_id: Uuid,
        student_id: Uuid,
    ) -> Result<Option<SeatingNumber>, DomainError>;
    async fn save(&self, ctx: &RequestContext, seating: &SeatingNumber) -> Result<(), DomainError>;
    async fn insert_bulk(
        &self,
        ctx: &RequestContext,
        seatings: &[SeatingNumber],
    ) -> Result<(), DomainError>;
    async fn delete(
        &self,
        ctx: &RequestContext,
        seating: &SeatingNumber,
    ) -> Result<(), DomainError>;
    async fn delete_by_session(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<u64, DomainError>;
}

#[async_trait]
pub trait SecretNumberRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<SecretNumber>, DomainError>;
    async fn find_by_session(&self, session_id: Uuid) -> Result<Vec<SecretNumber>, DomainError>;
    async fn find_by_schedule(&self, schedule_id: Uuid) -> Result<Vec<SecretNumber>, DomainError>;
    async fn find_by_schedule_and_student(
        &self,
        schedule_id: Uuid,
        student_id: Uuid,
    ) -> Result<Option<SecretNumber>, DomainError>;
    async fn find_by_session_and_student(
        &self,
        session_id: Uuid,
        student_id: Uuid,
    ) -> Result<Option<SecretNumber>, DomainError>;
    async fn find_by_schedule_and_secret_number(
        &self,
        schedule_id: Uuid,
        secret_number: &str,
    ) -> Result<Option<SecretNumber>, DomainError>;
    async fn find_by_session_and_secret_number(
        &self,
        session_id: Uuid,
        secret_number: &str,
    ) -> Result<Option<SecretNumber>, DomainError>;
    async fn find_by_schedule_and_secret_numbers(
        &self,
        schedule_id: Uuid,
        secret_numbers: &[String],
    ) -> Result<Vec<SecretNumber>, DomainError>;
    async fn find_by_session_and_secret_numbers(
        &self,
        session_id: Uuid,
        secret_numbers: &[String],
    ) -> Result<Vec<SecretNumber>, DomainError>;
    async fn save(&self, ctx: &RequestContext, secret: &SecretNumber) -> Result<(), DomainError>;
    async fn insert_bulk(
        &self,
        ctx: &RequestContext,
        secrets: &[SecretNumber],
    ) -> Result<(), DomainError>;
    async fn mark_delivered_bulk(
        &self,
        ctx: &RequestContext,
        ids: &[Uuid],
        delivered_by: Uuid,
    ) -> Result<u64, DomainError>;
    async fn delete(&self, ctx: &RequestContext, secret: &SecretNumber) -> Result<(), DomainError>;
    async fn delete_by_schedule(
        &self,
        ctx: &RequestContext,
        schedule_id: Uuid,
    ) -> Result<u64, DomainError>;
    async fn delete_by_session(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
    ) -> Result<u64, DomainError>;
}

#[async_trait]
pub trait ExamCommitteeRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ExamCommittee>, DomainError>;
    async fn find_by_session(&self, session_id: Uuid) -> Result<Vec<ExamCommittee>, DomainError>;
    async fn save(
        &self,
        ctx: &RequestContext,
        committee: &ExamCommittee,
    ) -> Result<(), DomainError>;
    async fn delete(
        &self,
        ctx: &RequestContext,
        committee: &ExamCommittee,
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait ExamCommitteeAssignmentRepository: Send + Sync {
    async fn find_by_session(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<ExamCommitteeAssignment>, DomainError>;
    async fn find_by_committee(
        &self,
        committee_id: Uuid,
    ) -> Result<Vec<ExamCommitteeAssignment>, DomainError>;
    async fn replace_session_assignments(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        schedule_id: Option<Uuid>,
        assignments: &[ExamCommitteeAssignment],
    ) -> Result<(), DomainError>;
    async fn save(
        &self,
        ctx: &RequestContext,
        assignment: &ExamCommitteeAssignment,
    ) -> Result<(), DomainError>;
    async fn delete_by_id(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait ExamCustodyLogRepository: Send + Sync {
    async fn find_by_session(&self, session_id: Uuid) -> Result<Vec<ExamCustodyLog>, DomainError>;
    async fn find_by_schedule(&self, schedule_id: Uuid)
    -> Result<Vec<ExamCustodyLog>, DomainError>;
    async fn save(&self, ctx: &RequestContext, log: &ExamCustodyLog) -> Result<(), DomainError>;
}

#[async_trait]
pub trait ExamProctorRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<ExamProctor>, DomainError>;
    async fn find_by_schedule(&self, schedule_id: Uuid) -> Result<Vec<ExamProctor>, DomainError>;
    async fn save(&self, ctx: &RequestContext, proctor: &ExamProctor) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, proctor: &ExamProctor) -> Result<(), DomainError>;
}

// =========================================================================
// Finance
// =========================================================================

#[async_trait]
pub trait AccountRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Account>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Account>, DomainError>;
    async fn find_by_code(&self, org_id: Uuid, code: &str) -> Result<Option<Account>, DomainError>;
    async fn save(&self, ctx: &RequestContext, account: &Account) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, account: &Account) -> Result<(), DomainError>;
}

#[async_trait]
pub trait CostCenterRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<CostCenter>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<CostCenter>, DomainError>;
    async fn find_by_code(
        &self,
        org_id: Uuid,
        code: &str,
    ) -> Result<Option<CostCenter>, DomainError>;
    async fn save(&self, ctx: &RequestContext, cost_center: &CostCenter)
    -> Result<(), DomainError>;
    async fn delete(
        &self,
        ctx: &RequestContext,
        cost_center: &CostCenter,
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait AccountBalanceRepository: Send + Sync {
    async fn find_by_org(
        &self,
        org_id: Uuid,
        calendar_id: Option<Uuid>,
        org_unit_id: Option<Uuid>,
        cost_center_id: Option<Uuid>,
        currency_code: Option<&str>,
    ) -> Result<Vec<AccountBalance>, DomainError>;
    async fn find_by_account(
        &self,
        org_id: Uuid,
        account_id: Uuid,
        calendar_id: Option<Uuid>,
    ) -> Result<Vec<AccountBalance>, DomainError>;
    async fn upsert_opening_balance(&self, balance: &AccountBalance) -> Result<(), DomainError>;
}

pub type LedgerAccountBalances =
    std::collections::HashMap<Uuid, std::collections::BTreeMap<String, Decimal>>;

#[async_trait]
pub trait JournalEntryRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<JournalEntry>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<JournalEntry>, DomainError>;
    async fn find_for_account_statement(
        &self,
        org_id: Uuid,
        account_id: Uuid,
        end_date: Option<chrono::NaiveDate>,
    ) -> Result<Vec<JournalEntry>, DomainError>;
    async fn find_by_source(
        &self,
        org_id: Uuid,
        source_type: &str,
        source_id: Uuid,
    ) -> Result<Vec<JournalEntry>, DomainError>;
    async fn account_balances_at(
        &self,
        org_id: Uuid,
        date: chrono::NaiveDate,
    ) -> Result<LedgerAccountBalances, DomainError>;
    async fn save(&self, ctx: &RequestContext, entry: &JournalEntry) -> Result<(), DomainError>;
    async fn save_reversal(
        &self,
        ctx: &RequestContext,
        entry: &JournalEntry,
        original_id: Uuid,
        reason: &str,
        receipt: Option<(Uuid, Option<(&StudentFee, &StudentFee)>)>,
    ) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, entry: &JournalEntry) -> Result<(), DomainError>;
}

#[async_trait]
pub trait FeeTemplateRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<FeeTemplate>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<FeeTemplate>, DomainError>;
    async fn save(&self, ctx: &RequestContext, template: &FeeTemplate) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, template: &FeeTemplate)
    -> Result<(), DomainError>;
}

#[async_trait]
pub trait DiscountTemplateRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DiscountTemplate>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DiscountTemplate>, DomainError>;
    async fn save(
        &self,
        ctx: &RequestContext,
        template: &DiscountTemplate,
    ) -> Result<(), DomainError>;
    async fn delete(
        &self,
        ctx: &RequestContext,
        template: &DiscountTemplate,
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait StudentFeeRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<StudentFee>, DomainError>;
    async fn find_by_student(&self, student_id: Uuid) -> Result<Vec<StudentFee>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<StudentFee>, DomainError>;
    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::StudentFeeFilter,
    ) -> Result<PaginatedList<StudentFee>, DomainError>;
    async fn summarize_by_currency(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::StudentFeeFilter,
    ) -> Result<Vec<StudentFeeCurrencySummary>, DomainError>;
    async fn finance_overview(
        &self,
        org_id: Uuid,
        today: chrono::NaiveDate,
        filter: orbis_domain::queries::filters::StudentFeeFilter,
    ) -> Result<FinanceOverviewSummary, DomainError>;
    async fn delete_fee_posting(
        &self,
        ctx: &RequestContext,
        fee: &StudentFee,
    ) -> Result<(), DomainError>;
    async fn save_fee_installments(
        &self,
        ctx: &RequestContext,
        original: &StudentFee,
        installments: &[StudentFee],
    ) -> Result<(), DomainError>;
    async fn save_fee_refund(
        &self,
        ctx: &RequestContext,
        previous: &StudentFee,
        updated: &StudentFee,
        entry: &JournalEntry,
    ) -> Result<(), DomainError>;
    async fn save_fee_invoice(
        &self,
        ctx: &RequestContext,
        fee: &StudentFee,
        entry: &JournalEntry,
    ) -> Result<StudentFee, DomainError>;
    async fn save_fee_cancellation(
        &self,
        ctx: &RequestContext,
        previous: &StudentFee,
        updated: &StudentFee,
        reversal_entry: &JournalEntry,
        original_journal_id: Option<Uuid>,
        reason: &str,
    ) -> Result<(), DomainError>;
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct GatewayPaymentPlan {
    pub payment: Payment,
    pub journal: JournalEntry,
    pub request_fingerprint: String,
    pub gateway_account_scope: String,
}

#[async_trait]
pub trait PaymentRepository: Send + Sync {
    async fn gateway_payment_status(
        &self,
        _org_id: Uuid,
        _actor_id: Uuid,
        _id: Uuid,
    ) -> Result<Option<String>, DomainError> {
        Ok(None)
    }

    async fn reserve_gateway_payment(
        &self,
        _plan: &GatewayPaymentPlan,
    ) -> Result<GatewayPaymentPlan, DomainError> {
        Err(DomainError::Internal(
            "Gateway payment persistence is unavailable".into(),
        ))
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Payment>, DomainError>;
    async fn find_by_student(&self, student_id: Uuid) -> Result<Vec<Payment>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Payment>, DomainError>;
    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::PaymentFilter,
    ) -> Result<PaginatedList<Payment>, DomainError>;
    async fn update_payment_reference(
        &self,
        ctx: &RequestContext,
        payment: &Payment,
        reference: Option<String>,
        reason: &str,
    ) -> Result<(), DomainError>;
    async fn delete_payment_posting(
        &self,
        ctx: &RequestContext,
        payment: &Payment,
        fee_updates: &[(StudentFee, StudentFee)],
    ) -> Result<(), DomainError>;
    async fn save_payment_posting(
        &self,
        ctx: &RequestContext,
        payment: &Payment,
        journal_entry: &JournalEntry,
        fee_updates: &[(StudentFee, StudentFee)],
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait CurrencyRepository: Send + Sync {
    async fn find_by_code(&self, org_id: Uuid, code: &str)
    -> Result<Option<Currency>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Currency>, DomainError>;
    async fn save(&self, currency: &Currency) -> Result<(), DomainError>;
    async fn save_base_currency(
        &self,
        ctx: &RequestContext,
        currency: &Currency,
    ) -> Result<(), DomainError>;
    async fn save_currency_with_rate(
        &self,
        ctx: &RequestContext,
        currency: &Currency,
        rate: &ExchangeRate,
    ) -> Result<(), DomainError>;
    async fn get_rate(
        &self,
        from_id: Uuid,
        to_id: Uuid,
    ) -> Result<Option<ExchangeRate>, DomainError>;
    async fn get_exchange_rate(
        &self,
        org_id: Uuid,
        from: &str,
        to: &str,
    ) -> Result<Option<ExchangeRate>, DomainError>;
    async fn get_exchange_rate_on(
        &self,
        org_id: Uuid,
        from: &str,
        to: &str,
        date: chrono::NaiveDate,
    ) -> Result<Option<ExchangeRate>, DomainError>;
}

// =========================================================================
// Progression & Overrides
// =========================================================================

#[async_trait]
pub trait PromotionRepository: Send + Sync {
    async fn find_job_by_id(&self, job_id: Uuid) -> Result<Option<ProgressionJob>, DomainError>;
    async fn find_jobs_by_org(&self, org_id: Uuid) -> Result<Vec<ProgressionJob>, DomainError>;
    async fn find_details_by_job(
        &self,
        job_id: Uuid,
    ) -> Result<Vec<ProgressionDetail>, DomainError>;
    async fn commit_promotion(
        &self,
        job: &ProgressionJob,
        details: &[ProgressionDetail],
        new_enrollments: &[Enrollment],
    ) -> Result<(), DomainError>;
    async fn rollback_promotion(
        &self,
        job_id: Uuid,
        org_id: Uuid,
        updated_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<ProgressionJob, DomainError>;
    async fn save_job(&self, job: &ProgressionJob) -> Result<(), DomainError>;
    async fn save_detail(&self, detail: &ProgressionDetail) -> Result<(), DomainError>;
    async fn save_details(&self, details: &[ProgressionDetail]) -> Result<(), DomainError>;
}

#[async_trait]
pub trait OverrideRequestRepository: Send + Sync {
    /// Resolve current ownership from persisted resources. Each entry represents
    /// one affected resource, with None requiring an organization-wide grant.
    async fn target_units(
        &self,
        org_id: Uuid,
        entity_type: &str,
        entity_id: Uuid,
        linked_section_id: Option<Uuid>,
        period_id: Option<Uuid>,
    ) -> Result<Vec<Option<Uuid>>, DomainError>;

    /// Compare and set a pending decision so concurrent requests cannot advance it twice.
    async fn save_decision(
        &self,
        ctx: &RequestContext,
        request: &AcademicOverrideRequest,
        expected_updated_at: chrono::DateTime<chrono::Utc>,
        event: &DomainEvent,
        recovery_password_hash: Option<String>,
    ) -> Result<(), DomainError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<AcademicOverrideRequest>, DomainError>;
    async fn find_by_org(
        &self,
        org_id: Uuid,
        status: Option<&str>,
    ) -> Result<Vec<AcademicOverrideRequest>, DomainError>;
    async fn list(
        &self,
        org_id: Uuid,
        filter: OverrideRequestFilter,
    ) -> Result<PaginatedList<AcademicOverrideRequest>, DomainError>;
    async fn find_active_override(
        &self,
        org_id: Uuid,
        override_type: &str,
        entity_type: &str,
        entity_id: Uuid,
    ) -> Result<Option<AcademicOverrideRequest>, DomainError>;
    async fn submit(
        &self,
        ctx: &RequestContext,
        req: &AcademicOverrideRequest,
        event: &DomainEvent,
    ) -> Result<(), DomainError>;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OverrideRequestFilter {
    pub status: Option<String>,
    pub search: Option<String>,
    pub requested_by: Option<Uuid>,
    pub pagination: Option<PaginationParams>,
}

// =========================================================================
// Workflows, Documents & Integrations
// =========================================================================

#[async_trait]
pub trait WorkflowRepository: Send + Sync {
    async fn find_rules_by_trigger(
        &self,
        org_id: Uuid,
        trigger_event: &str,
    ) -> Result<Vec<WorkflowRule>, DomainError>;
    async fn find_actions_by_rule(&self, rule_id: Uuid)
    -> Result<Vec<WorkflowAction>, DomainError>;
    async fn save_execution(&self, execution: &WorkflowExecution) -> Result<(), DomainError>;
}

#[async_trait]
pub trait DocumentRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Document>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Document>, DomainError>;
    async fn find_by_entity(
        &self,
        org_id: Uuid,
        entity_type: &str,
        entity_id: Uuid,
    ) -> Result<Vec<Document>, DomainError>;
    async fn find_by_folder(
        &self,
        org_id: Uuid,
        folder_id: Uuid,
    ) -> Result<Vec<Document>, DomainError>;
    async fn find_by_curriculum(
        &self,
        org_id: Uuid,
        calendar_id: Option<Uuid>,
        term_id: Option<Uuid>,
    ) -> Result<Vec<Document>, DomainError>;
    async fn find_archived(&self, org_id: Uuid) -> Result<Vec<Document>, DomainError>;
    async fn find_trash(&self, org_id: Uuid) -> Result<Vec<Document>, DomainError>;
    async fn save(&self, ctx: &RequestContext, document: &Document) -> Result<(), DomainError>;
    async fn soft_delete(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        deleted_by: Option<Uuid>,
    ) -> Result<(), DomainError>;
    async fn restore(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError>;
    async fn purge(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait FolderRepository: Send + Sync {
    async fn find_by_id(&self, org_id: Uuid, id: Uuid) -> Result<Option<Folder>, DomainError>;
    async fn find_by_path(&self, org_id: Uuid, path: &str) -> Result<Option<Folder>, DomainError>;
    async fn find_by_entity(
        &self,
        org_id: Uuid,
        entity_type: &str,
        entity_id: Uuid,
    ) -> Result<Option<Folder>, DomainError>;
    async fn list_children(
        &self,
        org_id: Uuid,
        parent_id: Option<Uuid>,
    ) -> Result<Vec<Folder>, DomainError>;
    async fn list_by_type(
        &self,
        org_id: Uuid,
        folder_type: &str,
    ) -> Result<Vec<Folder>, DomainError>;
    async fn list_all(&self, org_id: Uuid) -> Result<Vec<Folder>, DomainError>;
    async fn save(&self, folder: &Folder) -> Result<(), DomainError>;
    async fn delete(&self, org_id: Uuid, id: Uuid) -> Result<(), DomainError>;
}

#[async_trait]
pub trait IntegrationRepository: Send + Sync {
    async fn find_configs_by_org(
        &self,
        org_id: Uuid,
    ) -> Result<Vec<IntegrationConfig>, DomainError>;
    async fn get_secrets_by_config(
        &self,
        config_id: Uuid,
    ) -> Result<Vec<IntegrationSecret>, DomainError>;
    async fn save_config(&self, config: &IntegrationConfig) -> Result<(), DomainError>;
    async fn save_secret(&self, secret: &IntegrationSecret) -> Result<(), DomainError>;
    async fn find_config_by_provider(
        &self,
        org_id: Uuid,
        provider_name: &str,
    ) -> Result<Option<IntegrationConfig>, DomainError>;
    async fn find_configs_by_provider(
        &self,
        provider_name: &str,
    ) -> Result<Vec<IntegrationConfig>, DomainError> {
        let _ = provider_name;
        Err(DomainError::Internal(
            "Global integration lookup is not supported by this repository".to_owned(),
        ))
    }
    async fn delete_config(&self, config_id: Uuid) -> Result<(), DomainError>;
    async fn delete_by_provider(
        &self,
        org_id: Uuid,
        provider_name: &str,
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait SettingsRepository: Send + Sync {
    async fn get_settings(&self, org_id: Uuid) -> Result<OrganizationSettings, DomainError>;
    async fn save_settings(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        settings: &OrganizationSettings,
    ) -> Result<(), DomainError>;
}

#[async_trait]
pub trait PolicyRepository: Send + Sync {
    async fn get_settings(&self, org_id: Uuid) -> Result<OrganizationSettings, DomainError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardCounts {
    pub total_students: u64,
    pub enrolled_students: u64,
    pub enrollment_rate: f64,
    pub total_employees: u64,
    pub active_sections: u64,
    pub total_teachers: u64,
    pub total_classes: u64,
    pub total_enrollments: u64,
    pub total_subjects: u64,
    pub active_academic_calendar: Option<String>,
    pub total_payments_amount: f64,
    pub pending_fees_amount: f64,
}

#[async_trait]
pub trait DashboardRepository: Send + Sync {
    async fn get_counts(
        &self,
        org_id: Uuid,
        units: Option<&[Uuid]>,
        include_finance: bool,
    ) -> Result<DashboardCounts, DomainError>;

    async fn get_counts_in_period(
        &self,
        org_id: Uuid,
        units: Option<&[Uuid]>,
        include_finance: bool,
        _period_id: Option<Uuid>,
    ) -> Result<DashboardCounts, DomainError> {
        self.get_counts(org_id, units, include_finance).await
    }
}

// =========================================================================
// System (Health / Readiness / Bootstrap Status)
// =========================================================================

/// System-level queries for health checks, bootstrap status, and readiness.
pub trait BootstrapLockGuard: Send {}

#[async_trait]
pub trait SystemRepository: Send + Sync {
    /// Acquire a cross-process lock for the first-time bootstrap operation.
    async fn acquire_bootstrap_lock(&self) -> Result<Box<dyn BootstrapLockGuard>, DomainError>;

    /// Check if any organization exists in the database.
    async fn has_organization(&self) -> Result<bool, DomainError>;

    /// Check if any admin user exists (user with super_admin or admin role).
    async fn has_admin(&self) -> Result<bool, DomainError>;

    /// Check if any academic year exists for the given organization.
    async fn has_academic_calendar(&self, org_id: Uuid) -> Result<bool, DomainError>;

    /// Check if any classes exist for the given organization.
    async fn has_classes(&self, org_id: Uuid) -> Result<bool, DomainError>;

    /// Check if any subjects exist for the given organization.
    async fn has_subjects(&self, org_id: Uuid) -> Result<bool, DomainError>;

    /// Get the name of the first organization (for display in diagnostics).
    async fn get_org_name(&self) -> Result<Option<String>, DomainError>;

    /// Get the first organization's ID (for readiness checks).
    async fn get_first_org_id(&self) -> Result<Option<Uuid>, DomainError>;
}

// =========================================================================
// Autopilot Task Repository Port
// =========================================================================

#[async_trait]
pub trait AutopilotTaskRepository: Send + Sync {
    /// Retrieve all pending tasks due for execution across all orgs (or for a specific org)
    async fn find_pending_tasks(
        &self,
        org_id: Option<Uuid>,
    ) -> Result<Vec<AutopilotTask>, DomainError>;

    /// Find a specific task by its ID
    async fn find_by_id(&self, id: Uuid) -> Result<Option<AutopilotTask>, DomainError>;
    async fn claim_task(
        &self,
        id: Uuid,
        org_id: Uuid,
        expected_status: TaskStatus,
        expected_attempts: i32,
    ) -> Result<bool, DomainError>;

    async fn count_by_status(&self, org_id: Uuid) -> Result<Vec<(TaskStatus, u64)>, DomainError>;

    /// Find tasks by org with status/task_type filters and pagination
    async fn find_by_org(
        &self,
        org_id: Uuid,
        status: Option<&str>,
        task_type: Option<&str>,
        limit: u64,
        offset: u64,
    ) -> Result<(Vec<AutopilotTask>, u64), DomainError>;

    /// Create a scheduled occurrence once, returning its existing row on conflict.
    async fn schedule_task(&self, task: &AutopilotTask) -> Result<AutopilotTask, DomainError>;

    /// Persist an execution outcome or dismissal only from the expected state.
    async fn update_task_state(
        &self,
        task: &AutopilotTask,
        expected_status: TaskStatus,
    ) -> Result<(), DomainError>;

    /// Delete a task by ID
    async fn delete_task(&self, id: Uuid) -> Result<(), DomainError>;

    /// Find stuck tasks in Executing status exceeding threshold seconds
    async fn find_stuck_tasks(
        &self,
        org_id: Uuid,
        threshold_seconds: i64,
    ) -> Result<Vec<AutopilotTask>, DomainError>;

    /// Find overdue tasks in Pending status where scheduled_at < now
    async fn find_overdue_tasks(&self, org_id: Uuid) -> Result<Vec<AutopilotTask>, DomainError>;
}

// =========================================================================
// Employee Repository Port
// =========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EmployeeFilter {
    pub search: Option<String>,
    pub employee_type: Option<String>,
    pub department: Option<String>,
    pub org_unit_id: Option<Uuid>,
    pub status: Option<String>,
    pub limit: Option<u64>,
    pub offset: Option<u64>,
}

#[async_trait]
pub trait EmployeeRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Employee>, DomainError>;
    async fn find_by_person_id(
        &self,
        org_id: Uuid,
        person_id: Uuid,
    ) -> Result<Option<Employee>, DomainError>;
    async fn find_by_user_id(
        &self,
        org_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Employee>, DomainError>;
    async fn find_by_employee_number(
        &self,
        org_id: Uuid,
        employee_number: &str,
    ) -> Result<Option<Employee>, DomainError>;
    async fn find_detail_by_id(&self, id: Uuid) -> Result<Option<EmployeeDetail>, DomainError>;
    async fn list(
        &self,
        org_id: Uuid,
        filter: EmployeeFilter,
    ) -> Result<PaginatedList<EmployeeDetail>, DomainError>;
    async fn find_deleted_by_org(&self, _org_id: Uuid) -> Result<Vec<EmployeeDetail>, DomainError> {
        Ok(Vec::new())
    }
    async fn list_by_type(
        &self,
        org_id: Uuid,
        employee_type: &str,
    ) -> Result<Vec<Employee>, DomainError>;
    async fn count_by_status(
        &self,
        org_id: Uuid,
    ) -> Result<std::collections::HashMap<String, i64>, DomainError>;
    async fn save(&self, employee: &Employee) -> Result<(), DomainError>;
    async fn create_with_license_limit(
        &self,
        employee: &Employee,
        max_staff: Option<u64>,
    ) -> Result<(), DomainError> {
        if let Some(max_staff) = max_staff {
            let counts = self.count_by_status(employee.org_id).await?;
            let ended = counts.get("terminated").copied().unwrap_or(0)
                + counts.get("resigned").copied().unwrap_or(0);
            let current = counts
                .get("all")
                .copied()
                .unwrap_or(0)
                .saturating_sub(ended);
            if (current as u64).saturating_add(1) > max_staff {
                return Err(DomainError::LicenseRequired(format!(
                    "The staff quota of {max_staff} has been reached"
                )));
            }
        }
        self.save(employee).await
    }
    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;
}

// =========================================================================
// Group Repository Port
// =========================================================================

#[async_trait]
pub trait GroupRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Group>, DomainError>;
    async fn find_by_name(&self, org_id: Uuid, name: &str) -> Result<Option<Group>, DomainError>;
    async fn find_detail_by_id(&self, id: Uuid) -> Result<Option<GroupDetail>, DomainError>;
    async fn list_by_org(&self, org_id: Uuid) -> Result<Vec<GroupDetail>, DomainError>;
    async fn save_with_permissions(
        &self,
        ctx: &RequestContext,
        group: &Group,
        permissions: Option<&[String]>,
    ) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError>;

    // Membership
    async fn get_members(&self, group_id: Uuid) -> Result<Vec<GroupMemberInfo>, DomainError>;
    async fn get_user_groups(&self, user_id: Uuid) -> Result<Vec<Group>, DomainError>;
    async fn add_member(
        &self,
        ctx: &RequestContext,
        membership: &UserGroupMembership,
    ) -> Result<(), DomainError>;
    async fn remove_member(
        &self,
        ctx: &RequestContext,
        user_id: Uuid,
        group_id: Uuid,
    ) -> Result<(), DomainError>;
    async fn bulk_add_members(
        &self,
        ctx: &RequestContext,
        memberships: &[UserGroupMembership],
    ) -> Result<u64, DomainError>;
    async fn is_member(&self, user_id: Uuid, group_id: Uuid) -> Result<bool, DomainError>;

    // Permissions
    async fn get_group_permissions(&self, group_id: Uuid) -> Result<Vec<String>, DomainError>;
    async fn set_group_permissions(
        &self,
        ctx: &RequestContext,
        group_id: Uuid,
        permissions: &[String],
    ) -> Result<(), DomainError>;
    async fn get_user_group_permissions(&self, user_id: Uuid) -> Result<Vec<String>, DomainError>;
}

// =========================================================================
// Document Requirement Repository Port
// =========================================================================

#[async_trait]
pub trait DocumentRequirementRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DocumentRequirement>, DomainError>;
    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DocumentRequirement>, DomainError>;
    async fn find_by_target(
        &self,
        org_id: Uuid,
        target_type: &str,
        target_id: Option<Uuid>,
    ) -> Result<Vec<DocumentRequirement>, DomainError>;
    async fn save(
        &self,
        ctx: &RequestContext,
        req: &DocumentRequirement,
    ) -> Result<(), DomainError>;
    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError>;
}

// =========================================================================
// Sequence Counter Repository Port
// =========================================================================

#[async_trait]
pub trait SequenceCounterRepository: Send + Sync {
    async fn next_sequence(
        &self,
        org_id: Uuid,
        sequence_type: &str,
        academic_calendar: i32,
    ) -> Result<u64, DomainError>;
}

// =========================================================================
// Role & Permission Repository Port
// =========================================================================

#[async_trait]
pub trait RoleRepository: Send + Sync {
    async fn find_by_id(&self, org_id: Uuid, role_id: &str) -> Result<Option<Role>, DomainError>;
    async fn list_by_org(&self, org_id: Uuid) -> Result<Vec<Role>, DomainError>;
    async fn count_by_org(&self, org_id: Uuid) -> Result<u64, DomainError>;
    async fn save_role(&self, role: &Role) -> Result<(), DomainError>;
    async fn save_role_permissions(
        &self,
        org_id: Uuid,
        role_id: &str,
        permissions: &[RolePermission],
    ) -> Result<(), DomainError>;
    async fn assign_role(&self, assignment: &UserRoleAssignment) -> Result<(), DomainError>;
    async fn find_assignment(
        &self,
        org_id: Uuid,
        user_id: Uuid,
        role_id: &str,
    ) -> Result<Option<UserRoleAssignment>, DomainError>;
}

// =========================================================================
// Notification Repository Port
// =========================================================================

use orbis_domain::entities::notification::Notification;
use orbis_domain::entities::notification_preference::UserNotificationPreference;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationFilter {
    pub category: Option<String>,
    pub is_read: Option<bool>,
    pub is_dismissed: bool,
    pub limit: i64,
    pub offset: i64,
}

impl Default for NotificationFilter {
    fn default() -> Self {
        Self {
            category: None,
            is_read: None,
            is_dismissed: false,
            limit: 50,
            offset: 0,
        }
    }
}

#[async_trait]
pub trait NotificationRepository: Send + Sync {
    async fn save(&self, notification: &Notification) -> Result<(), DomainError>;

    async fn find_by_id(
        &self,
        org_id: Uuid,
        notification_id: Uuid,
    ) -> Result<Option<Notification>, DomainError>;

    async fn find_by_correlation_id(
        &self,
        correlation_id: &str,
    ) -> Result<Option<Notification>, DomainError>;

    async fn list_for_user(
        &self,
        org_id: Uuid,
        user_id: Uuid,
        filter: &NotificationFilter,
    ) -> Result<Vec<Notification>, DomainError>;

    async fn count_unread(&self, org_id: Uuid, user_id: Uuid) -> Result<i64, DomainError>;

    async fn mark_read(&self, org_id: Uuid, notification_id: Uuid) -> Result<(), DomainError>;

    async fn mark_all_read(&self, org_id: Uuid, user_id: Uuid) -> Result<u64, DomainError>;

    async fn dismiss(&self, org_id: Uuid, notification_id: Uuid) -> Result<(), DomainError>;

    async fn dismiss_all(&self, org_id: Uuid, user_id: Uuid) -> Result<u64, DomainError>;

    async fn delete_expired(&self) -> Result<u64, DomainError>;
}

// =========================================================================
// Notification Preference Repository Port
// =========================================================================

#[async_trait]
pub trait NotificationPreferenceRepository: Send + Sync {
    async fn find_for_user(
        &self,
        org_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<UserNotificationPreference>, DomainError>;

    async fn save(&self, preference: &UserNotificationPreference) -> Result<(), DomainError>;

    async fn save_all(
        &self,
        org_id: Uuid,
        user_id: Uuid,
        preferences: &[UserNotificationPreference],
    ) -> Result<(), DomainError>;
}

// =========================================================================
// Result Snapshot Repository Port
// =========================================================================

#[async_trait]
pub trait ResultSnapshotRepository: Send + Sync {
    async fn save(
        &self,
        snapshot: &orbis_domain::entities::academic_policy::ResultSnapshot,
    ) -> Result<(), DomainError>;

    async fn save_batch(
        &self,
        snapshots: &[orbis_domain::entities::academic_policy::ResultSnapshot],
    ) -> Result<(), DomainError>;

    async fn find_latest_for_scope(
        &self,
        org_id: Uuid,
        period_id: Option<Uuid>,
        calendar_id: Option<Uuid>,
        result_type: &str,
    ) -> Result<Vec<orbis_domain::entities::academic_policy::ResultSnapshot>, DomainError>;

    async fn find_history_for_scope(
        &self,
        org_id: Uuid,
        period_id: Option<Uuid>,
        calendar_id: Option<Uuid>,
        result_type: &str,
    ) -> Result<Vec<orbis_domain::entities::academic_policy::ResultSnapshot>, DomainError>;

    async fn find_latest_for_learner_key(
        &self,
        org_id: Uuid,
        learner_id: Uuid,
        result_key: &str,
    ) -> Result<Option<orbis_domain::entities::academic_policy::ResultSnapshot>, DomainError>;

    async fn has_locked_snapshot_for_period(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<bool, DomainError>;

    async fn has_locked_snapshot_for_period_and_learners(
        &self,
        org_id: Uuid,
        period_id: Uuid,
        learner_ids: &[Uuid],
    ) -> Result<bool, DomainError> {
        if learner_ids.is_empty() {
            return Ok(false);
        }
        self.has_locked_snapshot_for_period(org_id, period_id).await
    }
}

#[async_trait]
pub trait LessonSubstitutionRepository: Send + Sync {
    async fn save(
        &self,
        sub: &orbis_domain::entities::lesson_substitution::LessonSubstitution,
    ) -> Result<(), DomainError>;

    async fn find_by_id(
        &self,
        id: Uuid,
    ) -> Result<Option<orbis_domain::entities::lesson_substitution::LessonSubstitution>, DomainError>;

    async fn list_by_period_and_date(
        &self,
        org_id: Uuid,
        period_id: Uuid,
        substitute_date: Option<chrono::NaiveDate>,
    ) -> Result<Vec<orbis_domain::entities::lesson_substitution::LessonSubstitution>, DomainError>;

    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;
}
