use crate::context::RequestContext;
use crate::ports::event_bus::EventBus;
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::repositories::{
    AcademicPeriodRepository, AttendanceRepository, EnrollmentRepository, GpaRecordRepository,
    GradeRepository, OrganizationRepository, PolicyRepository, PromotionRepository,
    SectionRepository, StudentFeeRepository, StudentRepository,
};
use crate::services::assessment_service::AssessmentService;
use crate::services::finance_service::FinanceService;
use chrono::Utc;
use orbis_domain::entities::academic_period::AcademicPeriod;
use orbis_domain::entities::academic_policy::AcademicStatus;
use orbis_domain::entities::country_profile::{CountryProfile, EducationLevel};
use orbis_domain::entities::enrollment::{Enrollment, EnrollmentStatus};
use orbis_domain::entities::organization::InstitutionType;
use orbis_domain::entities::progression::{
    ProgressionDetail, ProgressionJob, ProgressionJobStatus, PromotionDecision,
};
use orbis_domain::entities::section::Section;
use orbis_domain::entities::settings::{FinancialClearanceMode, OrganizationSettings};
use orbis_domain::entities::student::{AcademicStanding, Student, StudentStatus};
use orbis_domain::entities::student_fee::FeeStatus;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use orbis_domain::iam::permission::Permission;
use orbis_domain::queries::filters::{AttendanceFilter, PaginationParams};
use rust_decimal::Decimal;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

pub struct ProgressionService {
    pub progression_repo: Arc<dyn PromotionRepository>,
    pub enrollment_repo: Arc<dyn EnrollmentRepository>,
    pub student_repo: Arc<dyn StudentRepository>,
    pub event_bus: Arc<dyn EventBus>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
    pub org_repo: Option<Arc<dyn OrganizationRepository>>,
    pub period_repo: Option<Arc<dyn AcademicPeriodRepository>>,
    pub section_repo: Option<Arc<dyn SectionRepository>>,
    pub policy_repo: Option<Arc<dyn PolicyRepository>>,
    pub grade_repo: Option<Arc<dyn GradeRepository>>,
    pub attendance_repo: Option<Arc<dyn AttendanceRepository>>,
    pub gpa_repo: Option<Arc<dyn GpaRecordRepository>>,
    pub fee_repo: Option<Arc<dyn StudentFeeRepository>>,
    pub finance_service: Option<Arc<FinanceService>>,
    pub assessment_service: Option<Arc<AssessmentService>>,
}

#[derive(Debug, Clone)]
pub struct StudentProgressionItem {
    pub student_id: Uuid,
    pub student_number: Option<String>,
    pub student_name: Option<String>,
    pub student_name_ar: Option<String>,
    pub enrollment_id: Uuid,
    pub source_section_id: Option<Uuid>,
    pub target_section_id: Option<Uuid>,
    pub decision: PromotionDecision,
    pub reason: String,
    pub final_gpa: Option<Decimal>,
    pub overall_percentage: Option<Decimal>,
    pub attendance_rate: Option<Decimal>,
    pub failed_subjects_count: u32,
    pub academic_status: Option<String>,
    pub failed_subjects: Vec<String>,
    pub financial_balance_due: Decimal,
    pub has_financial_hold: bool,
    pub already_enrolled_in_target: bool,
    pub manual_override: bool,
    pub override_reason: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ProgressionFeeAssessmentSummary {
    pub promotion_job_id: Uuid,
    pub enrollment_count: u32,
    pub invoices_created: u32,
}

#[derive(Debug, Clone)]
struct OfficialStudentOutcome {
    overall_percentage: Option<Decimal>,
    gpa: Option<Decimal>,
    status: AcademicStatus,
    failed_subjects_count: u32,
    failed_subjects: Vec<String>,
}

struct EvaluatedMetrics {
    final_gpa: Option<Decimal>,
    overall_percentage: Option<Decimal>,
    attendance_rate: Option<Decimal>,
    failed_subjects_count: u32,
    academic_status: Option<String>,
    failed_subjects: Vec<String>,
    financial_balance_due: Decimal,
    has_financial_hold: bool,
}

impl ProgressionService {
    pub fn new(
        progression_repo: Arc<dyn PromotionRepository>,
        enrollment_repo: Arc<dyn EnrollmentRepository>,
        student_repo: Arc<dyn StudentRepository>,
        event_bus: Arc<dyn EventBus>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            progression_repo,
            enrollment_repo,
            student_repo,
            event_bus,
            permission_checker,
            org_repo: None,
            period_repo: None,
            section_repo: None,
            policy_repo: None,
            grade_repo: None,
            attendance_repo: None,
            gpa_repo: None,
            fee_repo: None,
            finance_service: None,
            assessment_service: None,
        }
    }

    pub fn with_assessment_service(mut self, assessment_service: Arc<AssessmentService>) -> Self {
        self.assessment_service = Some(assessment_service);
        self
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_erp_dependencies(
        mut self,
        org_repo: Arc<dyn OrganizationRepository>,
        period_repo: Arc<dyn AcademicPeriodRepository>,
        section_repo: Arc<dyn SectionRepository>,
        policy_repo: Arc<dyn PolicyRepository>,
        grade_repo: Arc<dyn GradeRepository>,
        attendance_repo: Arc<dyn AttendanceRepository>,
        gpa_repo: Arc<dyn GpaRecordRepository>,
        fee_repo: Arc<dyn StudentFeeRepository>,
        finance_service: Arc<FinanceService>,
    ) -> Self {
        self.org_repo = Some(org_repo);
        self.period_repo = Some(period_repo);
        self.section_repo = Some(section_repo);
        self.policy_repo = Some(policy_repo);
        self.grade_repo = Some(grade_repo);
        self.attendance_repo = Some(attendance_repo);
        self.gpa_repo = Some(gpa_repo);
        self.fee_repo = Some(fee_repo);
        self.finance_service = Some(finance_service);
        self
    }

    /// Execute atomic bulk cohort promotion from source period to target period.
    pub async fn promote_cohort(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        source_period_id: Uuid,
        target_period_id: Uuid,
        job_name: String,
        items: Vec<StudentProgressionItem>,
    ) -> Result<ProgressionJob, DomainError> {
        self.promote_cohort_with_options(
            ctx,
            org_id,
            source_period_id,
            target_period_id,
            job_name,
            items,
            None,
        )
        .await
    }

    /// Execute atomic bulk cohort promotion with explicit ERP options (such as fee assessment).
    #[allow(clippy::too_many_arguments)]
    pub async fn promote_cohort_with_options(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        source_period_id: Uuid,
        target_period_id: Uuid,
        job_name: String,
        items: Vec<StudentProgressionItem>,
        auto_assess_fees_override: Option<bool>,
    ) -> Result<ProgressionJob, DomainError> {
        self.permission_checker
            .check(ctx, Permission::StudentUpdate)
            .await?;

        if org_id != ctx.tenant_id || source_period_id == target_period_id {
            return Err(DomainError::Validation(
                "Invalid promotion scope or target period".into(),
            ));
        }
        if job_name.trim().is_empty() {
            return Err(DomainError::Validation(
                "Promotion job name is required".into(),
            ));
        }
        if items.is_empty() {
            return Err(DomainError::Validation(
                "At least one student progression item is required".into(),
            ));
        }

        let settings = self.load_settings(org_id).await?;
        let auto_assess_fees =
            auto_assess_fees_override.unwrap_or(settings.promotion.auto_assess_target_fees);

        // Batch-load source enrollments to avoid N+1 queries during commit preparation.
        let source_enrollments: HashMap<Uuid, Enrollment> = self
            .enrollment_repo
            .find_by_period(source_period_id)
            .await?
            .into_iter()
            .filter(|e| e.org_id == org_id)
            .map(|e| (e.id, e))
            .collect();

        let now = Utc::now();
        let job_id = Uuid::new_v4();

        let mut promoted_count = 0;
        let mut retained_count = 0;
        let mut graduated_count = 0;
        let mut excluded_count = 0;

        let mut seen_students = HashSet::new();
        let mut new_enrollments = Vec::new();
        let mut details = Vec::new();

        for item in items {
            if !seen_students.insert(item.student_id) {
                return Err(DomainError::Validation(
                    "Duplicate student in promotion payload".into(),
                ));
            }
            let enrollment = source_enrollments
                .get(&item.enrollment_id)
                .filter(|enrollment| {
                    enrollment.org_id == org_id
                        && enrollment.period_id == source_period_id
                        && enrollment.student_id == item.student_id
                        && enrollment.section_id == item.source_section_id
                })
                .ok_or_else(|| DomainError::NotFound("Source enrollment not found".into()))?
                .clone();

            let mut target_enrollment_id = None;
            let resolved_target_section = match item.decision {
                PromotionDecision::Promote => {
                    promoted_count += 1;
                    let mut next_enrollment = Enrollment::new(
                        org_id,
                        target_period_id,
                        enrollment.student_id,
                        item.target_section_id,
                        enrollment.student_number.clone(),
                        enrollment.study_mode,
                    );
                    next_enrollment.attempt_number = 1;
                    next_enrollment.enrollment_type = Some("promotion".to_string());
                    next_enrollment.created_by = ctx.user_id();
                    next_enrollment.updated_by = ctx.user_id();
                    target_enrollment_id = Some(next_enrollment.id);
                    new_enrollments.push(next_enrollment);
                    item.target_section_id
                }
                PromotionDecision::Retain => {
                    retained_count += 1;
                    let target_section = item.target_section_id.or(enrollment.section_id);
                    let mut next_enrollment = Enrollment::new(
                        org_id,
                        target_period_id,
                        enrollment.student_id,
                        target_section,
                        enrollment.student_number.clone(),
                        enrollment.study_mode,
                    );
                    next_enrollment.attempt_number = enrollment.attempt_number.saturating_add(1);
                    next_enrollment.enrollment_type = Some("repeat".to_string());
                    next_enrollment.created_by = ctx.user_id();
                    next_enrollment.updated_by = ctx.user_id();
                    target_enrollment_id = Some(next_enrollment.id);
                    new_enrollments.push(next_enrollment);
                    target_section
                }
                PromotionDecision::ResitPending => {
                    return Err(DomainError::BusinessRule(
                        "Cannot commit promotion while students are pending resit exams (resit_pending)".into(),
                    ));
                }
                PromotionDecision::Graduate => {
                    graduated_count += 1;
                    None
                }
                PromotionDecision::Exclude => {
                    excluded_count += 1;
                    None
                }
            };

            details.push(ProgressionDetail {
                id: Uuid::new_v4(),
                job_id,
                student_id: item.student_id,
                enrollment_id: item.enrollment_id,
                target_enrollment_id,
                source_section_id: item.source_section_id,
                target_section_id: resolved_target_section,
                decision: item.decision,
                reason: item.reason,
                manual_override: item.manual_override,
                override_by: item.manual_override.then(|| ctx.user_id()).flatten(),
                override_reason: item.override_reason.filter(|s| !s.trim().is_empty()),
                final_gpa: item.final_gpa,
                attendance_rate: item.attendance_rate,
                created_at: now,
            });
        }

        let total_students = details.len() as u32;
        let job = ProgressionJob {
            id: job_id,
            org_id,
            source_period_id,
            target_period_id: Some(target_period_id),
            name: job_name.trim().to_string(),
            status: ProgressionJobStatus::Completed,
            total_students,
            promoted_count,
            retained_count,
            graduated_count,
            excluded_count,
            executed_by: ctx.user_id(),
            executed_at: Some(now),
            created_at: now,
            updated_at: now,
        };

        // Pre-flight validation for automatic target fee assessment BEFORE committing promotion.
        let fee_context = if auto_assess_fees && !new_enrollments.is_empty() {
            let finance_service = self.finance_service.as_ref().ok_or_else(|| {
                DomainError::Internal(
                    "Automatic fee assessment is enabled, but FinanceService is unavailable".into(),
                )
            })?;
            let sections = self
                .section_repo
                .as_ref()
                .ok_or_else(|| {
                    DomainError::Internal(
                        "Automatic fee assessment requires the section repository".into(),
                    )
                })?
                .find_by_org(org_id)
                .await
                .map_err(|error| {
                    DomainError::Internal(format!(
                        "Sections could not be loaded for fee assessment: {error}"
                    ))
                })?;
            let sections_map: HashMap<Uuid, Section> = sections
                .into_iter()
                .map(|section| (section.id, section))
                .collect();
            for new_enr in &new_enrollments {
                if new_enr
                    .section_id
                    .is_some_and(|section_id| !sections_map.contains_key(&section_id))
                {
                    return Err(DomainError::NotFound(format!(
                        "Target section for enrollment {} could not be found for fee assessment",
                        new_enr.id
                    )));
                }
            }
            Some((finance_service, sections_map))
        } else {
            None
        };

        self.progression_repo
            .commit_promotion(&job, &details, &new_enrollments)
            .await?;

        let _ = self
            .event_bus
            .publish(
                ctx,
                &DomainEvent::CohortPromoted {
                    job_id,
                    org_id,
                    promoted_count,
                    timestamp: now,
                },
            )
            .await;

        // Post-commit ERP hook: assess mandatory target period fees via FinanceService
        // with compensating rollback if fee assessment fails before completion.
        if let Some((finance_service, sections_map)) = fee_context {
            for new_enr in &new_enrollments {
                let section = new_enr.section_id.and_then(|id| sections_map.get(&id));
                if let Err(error) = finance_service
                    .assess_enrollment_fees(
                        ctx,
                        org_id,
                        target_period_id,
                        new_enr.student_id,
                        new_enr.id,
                        section.and_then(|section| section.level.as_deref()),
                        new_enr.study_mode,
                        section.and_then(|section| section.org_unit_id),
                    )
                    .await
                {
                    let rollback_note = match self
                        .progression_repo
                        .rollback_promotion(job_id, org_id, Utc::now())
                        .await
                    {
                        Ok(_) => "Promotion was automatically rolled back".to_string(),
                        Err(rb_err) => format!(
                            "Automatic rollback failed ({rb_err}); use retry_target_fee_assessment"
                        ),
                    };
                    return Err(DomainError::Internal(format!(
                        "Promotion {job_id} fee assessment failed for enrollment {}: {error}. {rollback_note}",
                        new_enr.id
                    )));
                }
            }
        }

        Ok(job)
    }

    pub async fn list_jobs(
        &self,
        ctx: &RequestContext,
    ) -> Result<Vec<ProgressionJob>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::StudentRead)
            .await?;
        self.progression_repo.find_jobs_by_org(ctx.tenant_id).await
    }

    pub async fn get_job(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<ProgressionJob, DomainError> {
        self.permission_checker
            .check(ctx, Permission::StudentRead)
            .await?;
        self.progression_repo
            .find_job_by_id(id)
            .await?
            .filter(|job| job.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Promotion job not found".into()))
    }

    pub async fn get_job_details(
        &self,
        ctx: &RequestContext,
        job_id: Uuid,
    ) -> Result<Vec<ProgressionDetail>, DomainError> {
        let _job = self.get_job(ctx, job_id).await?;
        self.progression_repo.find_details_by_job(job_id).await
    }

    /// Retry idempotent target-period fee assessment for a completed promotion.
    pub async fn retry_target_fee_assessment(
        &self,
        ctx: &RequestContext,
        job_id: Uuid,
    ) -> Result<ProgressionFeeAssessmentSummary, DomainError> {
        self.permission_checker
            .check(ctx, Permission::StudentUpdate)
            .await?;
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        let job = self
            .progression_repo
            .find_job_by_id(job_id)
            .await?
            .filter(|job| job.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Promotion job not found".into()))?;
        if job.status != ProgressionJobStatus::Completed {
            return Err(DomainError::Conflict(
                "Fees can only be assessed for a completed promotion".into(),
            ));
        }
        let target_period_id = job
            .target_period_id
            .ok_or_else(|| DomainError::Validation("Promotion has no target period".into()))?;
        let details = self.progression_repo.find_details_by_job(job.id).await?;
        let target_enrollment_ids = details
            .iter()
            .filter(|detail| {
                matches!(
                    detail.decision,
                    PromotionDecision::Promote | PromotionDecision::Retain
                )
            })
            .map(|detail| {
                detail.target_enrollment_id.ok_or_else(|| {
                    DomainError::BusinessRule(format!(
                        "Promotion {} predates target enrollment tracking; its fees cannot be retried safely",
                        job.id
                    ))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if target_enrollment_ids.is_empty() {
            return Ok(ProgressionFeeAssessmentSummary {
                promotion_job_id: job.id,
                enrollment_count: 0,
                invoices_created: 0,
            });
        }

        let enrollments = self
            .enrollment_repo
            .find_by_ids(&target_enrollment_ids)
            .await?
            .into_iter()
            .filter(|enrollment| {
                enrollment.org_id == ctx.tenant_id
                    && enrollment.period_id == target_period_id
                    && target_enrollment_ids.contains(&enrollment.id)
            })
            .collect::<Vec<_>>();
        if enrollments.len() != target_enrollment_ids.len() {
            return Err(DomainError::Conflict(format!(
                "Promotion {} has missing target enrollments; fee retry was stopped",
                job.id
            )));
        }
        let section_ids = enrollments
            .iter()
            .filter_map(|enrollment| enrollment.section_id)
            .collect::<HashSet<_>>();
        let sections_map: HashMap<Uuid, Section> = if section_ids.is_empty() {
            HashMap::new()
        } else {
            let sections = self
                .section_repo
                .as_ref()
                .ok_or_else(|| {
                    DomainError::Internal(
                        "Section repository is required to retry promotion fees".into(),
                    )
                })?
                .find_by_org(ctx.tenant_id)
                .await?;
            let sections = sections
                .into_iter()
                .filter(|section| section_ids.contains(&section.id))
                .map(|section| (section.id, section))
                .collect::<HashMap<_, _>>();
            if sections.len() != section_ids.len() {
                return Err(DomainError::NotFound(
                    "One or more target sections are unavailable for fee assessment".into(),
                ));
            }
            sections
        };
        let finance_service = self.finance_service.as_ref().ok_or_else(|| {
            DomainError::Internal("FinanceService is unavailable for fee assessment".into())
        })?;
        let mut invoices_created = 0u32;
        for enrollment in &enrollments {
            let section = enrollment.section_id.and_then(|id| sections_map.get(&id));
            let invoices = finance_service
                .assess_enrollment_fees(
                    ctx,
                    ctx.tenant_id,
                    target_period_id,
                    enrollment.student_id,
                    enrollment.id,
                    section.and_then(|section| section.level.as_deref()),
                    enrollment.study_mode,
                    section.and_then(|section| section.org_unit_id),
                )
                .await
                .map_err(|error| {
                    DomainError::Internal(format!(
                        "Promotion {} fee retry failed for enrollment {}: {error}",
                        job.id, enrollment.id
                    ))
                })?;
            invoices_created += invoices.len() as u32;
        }
        Ok(ProgressionFeeAssessmentSummary {
            promotion_job_id: job.id,
            enrollment_count: enrollments.len() as u32,
            invoices_created,
        })
    }

    pub async fn rollback_job(
        &self,
        ctx: &RequestContext,
        job_id: Uuid,
    ) -> Result<ProgressionJob, DomainError> {
        self.permission_checker
            .check(ctx, Permission::StudentUpdate)
            .await?;
        let now = Utc::now();
        let rolled_back = self
            .progression_repo
            .rollback_promotion(job_id, ctx.tenant_id, now)
            .await?;
        let _ = self
            .event_bus
            .publish(
                ctx,
                &DomainEvent::CohortPromotionRolledBack {
                    job_id,
                    org_id: ctx.tenant_id,
                    timestamp: now,
                },
            )
            .await;
        Ok(rolled_back)
    }

    /// Evaluate cohort progression eligibility (Dry-run preview without target period).
    pub async fn evaluate_cohort_progression(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        source_period_id: Uuid,
    ) -> Result<Vec<StudentProgressionItem>, DomainError> {
        self.evaluate_cohort_with_target(ctx, org_id, source_period_id, None)
            .await
    }

    /// Evaluate cohort progression eligibility with full academic, attendance, financial,
    /// institution-type, level-ordering, and target-section resolution.
    pub async fn evaluate_cohort_with_target(
        &self,
        ctx: &RequestContext,
        _org_id: Uuid,
        source_period_id: Uuid,
        target_period_id: Option<Uuid>,
    ) -> Result<Vec<StudentProgressionItem>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::StudentRead)
            .await?;

        let org_id = ctx.tenant_id;
        let settings = self.load_settings(org_id).await?;
        let institution_type = self.load_institution_type(org_id).await?;
        let source_period = self.load_period(org_id, source_period_id).await?;
        if self.period_repo.is_some() && source_period.is_none() {
            return Err(DomainError::NotFound(
                "Source academic period not found".into(),
            ));
        }

        // Batch-load all required cohort datasets in O(1) queries per entity type.
        let enrollments = self
            .enrollment_repo
            .find_by_period(source_period_id)
            .await?;

        let target_enrolled_students: HashSet<Uuid> = if let Some(target_id) = target_period_id {
            self.enrollment_repo
                .find_by_period(target_id)
                .await?
                .into_iter()
                .filter(|e| {
                    e.org_id == org_id
                        && matches!(
                            e.status,
                            EnrollmentStatus::Active | EnrollmentStatus::PendingApproval
                        )
                })
                .map(|e| e.student_id)
                .collect()
        } else {
            HashSet::new()
        };

        let student_details_by_id = self.load_student_details_map(org_id).await?;
        let sections_by_id = self.load_sections_map(org_id).await?;
        let scoped_period_ids = self
            .resolve_scoped_period_ids(source_period.as_ref(), source_period_id)
            .await?;
        let section_ids: Vec<Uuid> = enrollments
            .iter()
            .filter(|e| e.org_id == org_id)
            .filter_map(|e| e.section_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let outcomes_by_student = self
            .load_official_outcomes_by_student(
                ctx,
                org_id,
                source_period.as_ref(),
                source_period_id,
                &section_ids,
            )
            .await?;
        let attendance_by_student = self
            .load_attendance_by_student(org_id, source_period.as_ref())
            .await?;
        let unpaid_balance_by_student = self
            .load_unpaid_balances_by_student(org_id, &scoped_period_ids)
            .await?;

        let level_graph = resolve_level_graph(&settings, &institution_type);
        let mut items = Vec::new();

        for enr in enrollments.into_iter().filter(|e| e.org_id == org_id) {
            let detail_opt = student_details_by_id.get(&enr.student_id);
            let student_opt = detail_opt.map(|d| &d.student);
            let person_opt = detail_opt.map(|d| &d.person);
            let student_number = student_opt
                .map(|s| s.student_number.clone())
                .or_else(|| Some(enr.student_number.clone()));
            let student_name = person_opt.map(|p| p.full_name());
            let student_name_ar = person_opt.and_then(|p| p.full_name_ar());

            let source_section = enr.section_id.and_then(|id| sections_by_id.get(&id));
            let already_enrolled_in_target = target_enrolled_students.contains(&enr.student_id);

            let (metrics, decision, reason) = self
                .evaluate_single_student(
                    org_id,
                    institution_type.clone(),
                    &settings,
                    &level_graph,
                    &enr,
                    student_opt,
                    source_section,
                    outcomes_by_student.get(&enr.student_id),
                    attendance_by_student.get(&enr.student_id),
                    unpaid_balance_by_student
                        .get(&enr.student_id)
                        .copied()
                        .unwrap_or(Decimal::ZERO),
                    already_enrolled_in_target,
                )
                .await;

            let target_section_id = match decision {
                PromotionDecision::Promote => {
                    suggest_target_section(source_section, &level_graph, sections_by_id.values())
                }
                PromotionDecision::Retain => enr.section_id,
                PromotionDecision::ResitPending
                | PromotionDecision::Graduate
                | PromotionDecision::Exclude => None,
            };

            items.push(StudentProgressionItem {
                student_id: enr.student_id,
                student_number,
                student_name,
                student_name_ar,
                enrollment_id: enr.id,
                source_section_id: enr.section_id,
                target_section_id,
                decision,
                reason,
                final_gpa: metrics.final_gpa,
                overall_percentage: metrics.overall_percentage,
                attendance_rate: metrics.attendance_rate,
                failed_subjects_count: metrics.failed_subjects_count,
                academic_status: metrics.academic_status,
                failed_subjects: metrics.failed_subjects,
                financial_balance_due: metrics.financial_balance_due,
                has_financial_hold: metrics.has_financial_hold,
                already_enrolled_in_target,
                manual_override: false,
                override_reason: None,
            });
        }

        items.sort_by(|a, b| {
            let a_detail = student_details_by_id.get(&a.student_id);
            let b_detail = student_details_by_id.get(&b.student_id);
            let a_section = a
                .source_section_id
                .and_then(|id| sections_by_id.get(&id))
                .map(|s| s.name_ar.as_deref().unwrap_or(&s.name));
            let b_section = b
                .source_section_id
                .and_then(|id| sections_by_id.get(&id))
                .map(|s| s.name_ar.as_deref().unwrap_or(&s.name));
            orbis_domain::arabic::compare_student_details(
                a.student_id,
                a.student_number.as_deref(),
                a_detail,
                a_section,
                b.student_id,
                b.student_number.as_deref(),
                b_detail,
                b_section,
                &settings.student_sort,
            )
        });

        Ok(items)
    }

    #[allow(clippy::too_many_arguments)]
    async fn evaluate_single_student(
        &self,
        org_id: Uuid,
        institution_type: InstitutionType,
        settings: &OrganizationSettings,
        level_graph: &LevelGraph,
        enrollment: &Enrollment,
        student_opt: Option<&Student>,
        source_section: Option<&Section>,
        outcome_opt: Option<&OfficialStudentOutcome>,
        attendance_opt: Option<&Vec<orbis_domain::entities::attendance::Attendance>>,
        financial_balance_due: Decimal,
        already_enrolled_in_target: bool,
    ) -> (EvaluatedMetrics, PromotionDecision, String) {
        let attendance_rate = if enrollment.is_attendance_exempt
            || enrollment.study_mode.default_attendance_exempt()
        {
            None
        } else {
            compute_attendance_rate(attendance_opt)
        };

        let (
            overall_percentage,
            failed_subjects_count,
            academic_status,
            failed_subjects,
            outcome_gpa,
        ) = if enrollment.is_grade_exempt || enrollment.study_mode.default_grade_exempt() {
            (None, 0, Some("exempt".to_string()), Vec::new(), None)
        } else if let Some(outcome) = outcome_opt {
            (
                outcome.overall_percentage,
                outcome.failed_subjects_count,
                Some(outcome.status.to_string()),
                outcome.failed_subjects.clone(),
                outcome.gpa,
            )
        } else {
            (None, 0, None, Vec::new(), None)
        };

        let final_gpa = match outcome_gpa {
            Some(gpa) => Some(gpa),
            None => {
                self.resolve_student_gpa(org_id, enrollment.student_id, enrollment.period_id)
                    .await
            }
        };

        let has_financial_hold = financial_balance_due > Decimal::ZERO
            && settings.promotion.financial_clearance_mode != FinancialClearanceMode::Ignore;

        let metrics = EvaluatedMetrics {
            final_gpa,
            overall_percentage,
            attendance_rate,
            failed_subjects_count,
            academic_status,
            failed_subjects,
            financial_balance_due,
            has_financial_hold,
        };

        if already_enrolled_in_target {
            return (
                metrics,
                PromotionDecision::Exclude,
                "Student already has an active enrollment in target period".into(),
            );
        }

        if matches!(
            enrollment.status,
            EnrollmentStatus::Withdrawn
                | EnrollmentStatus::Transferred
                | EnrollmentStatus::Graduated
        ) {
            return (
                metrics,
                PromotionDecision::Exclude,
                format!("Enrollment is finalized ({})", enrollment.status),
            );
        }

        if matches!(
            enrollment.status,
            EnrollmentStatus::Suspended
                | EnrollmentStatus::OnHold
                | EnrollmentStatus::PendingApproval
        ) {
            return (
                metrics,
                PromotionDecision::Retain,
                format!("Enrollment status '{}' requires review", enrollment.status),
            );
        }

        if let Some(student) = student_opt {
            match student.status {
                StudentStatus::Active => {}
                StudentStatus::Graduated => {
                    return (
                        metrics,
                        PromotionDecision::Exclude,
                        "Student has already graduated".into(),
                    );
                }
                StudentStatus::Inactive => {
                    return (
                        metrics,
                        PromotionDecision::Exclude,
                        "Student registration is incomplete".into(),
                    );
                }
                StudentStatus::Withdrawn
                | StudentStatus::Expelled
                | StudentStatus::TransferredOut => {
                    return (
                        metrics,
                        PromotionDecision::Exclude,
                        format!("Student is inactive ({})", student.status),
                    );
                }
                StudentStatus::Suspended | StudentStatus::OnLeave => {
                    return (
                        metrics,
                        PromotionDecision::Retain,
                        format!(
                            "Student status '{}' requires review before progression",
                            student.status
                        ),
                    );
                }
            }

            if matches!(student.standing, AcademicStanding::Dismissed) {
                return (
                    metrics,
                    PromotionDecision::Exclude,
                    "Student dismissed for academic reasons".into(),
                );
            }
        }

        // Financial clearance check
        if financial_balance_due > Decimal::ZERO
            && settings.promotion.financial_clearance_mode == FinancialClearanceMode::Block
        {
            return (
                metrics,
                PromotionDecision::Retain,
                format!(
                    "Financial clearance hold: unpaid balance of {}",
                    financial_balance_due
                ),
            );
        }

        // Attendance threshold check
        if settings.promotion.check_attendance {
            if let Some(rate) = attendance_rate {
                if rate < settings.academic.min_attendance_rate {
                    return (
                        metrics,
                        PromotionDecision::Retain,
                        format!(
                            "Attendance rate ({}%) is below minimum ({}%)",
                            rate, settings.academic.min_attendance_rate
                        ),
                    );
                }
            }
        }

        // Institution-aware academic decision using official AssessmentService outcomes
        let (academic_outcome, pass_reason) =
            evaluate_academic_rule(institution_type, student_opt, outcome_opt, final_gpa);

        match academic_outcome {
            AcademicEvaluationOutcome::Retain => {
                return (metrics, PromotionDecision::Retain, pass_reason);
            }
            AcademicEvaluationOutcome::ResitPending => {
                return (metrics, PromotionDecision::ResitPending, pass_reason);
            }
            AcademicEvaluationOutcome::EligibleForPromotion => {}
        }

        // Check final-level graduation when enabled
        if settings.academic.auto_graduate_final_level
            && is_final_level(source_section, level_graph)
        {
            return (
                metrics,
                PromotionDecision::Graduate,
                "Completed final level and eligible for graduation".into(),
            );
        }

        let mut final_reason = pass_reason;
        if has_financial_hold {
            final_reason = format!(
                "{} (Warning: unpaid balance {})",
                final_reason, financial_balance_due
            );
        }

        (metrics, PromotionDecision::Promote, final_reason)
    }

    async fn load_settings(&self, org_id: Uuid) -> Result<OrganizationSettings, DomainError> {
        if let Some(repo) = &self.policy_repo {
            repo.get_settings(org_id).await
        } else {
            Ok(OrganizationSettings::default())
        }
    }

    async fn load_institution_type(&self, org_id: Uuid) -> Result<InstitutionType, DomainError> {
        if let Some(repo) = &self.org_repo {
            let org = repo
                .find_by_id(org_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
            return Ok(InstitutionType::from_str_loose(
                org.metadata
                    .as_ref()
                    .and_then(|metadata| metadata.get("institution_type"))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or(&org.institution_type),
            ));
        }
        Ok(InstitutionType::General)
    }

    async fn load_period(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<Option<AcademicPeriod>, DomainError> {
        let Some(repo) = &self.period_repo else {
            return Ok(None);
        };
        let period = repo.find_by_id(period_id).await?;
        if let Some(ref p) = period {
            if p.org_id != org_id {
                return Err(DomainError::Unauthorized(
                    "Academic period belongs to another organization".into(),
                ));
            }
        }
        Ok(period)
    }

    async fn load_student_details_map(
        &self,
        org_id: Uuid,
    ) -> Result<HashMap<Uuid, orbis_domain::entities::student::StudentDetail>, DomainError> {
        let details = self.student_repo.find_active_details_by_org(org_id).await?;
        Ok(details.into_iter().map(|d| (d.student.id, d)).collect())
    }

    async fn load_sections_map(&self, org_id: Uuid) -> Result<HashMap<Uuid, Section>, DomainError> {
        let Some(repo) = &self.section_repo else {
            return Ok(HashMap::new());
        };
        let sections = repo.find_by_org(org_id).await?;
        Ok(sections
            .into_iter()
            .filter(|s| !s.is_deleted)
            .map(|s| (s.id, s))
            .collect())
    }

    async fn resolve_scoped_period_ids(
        &self,
        source_period: Option<&AcademicPeriod>,
        source_period_id: Uuid,
    ) -> Result<HashSet<Uuid>, DomainError> {
        let mut period_ids = HashSet::from([source_period_id]);
        if let (Some(period), Some(period_repo)) = (source_period, &self.period_repo) {
            let year_periods = period_repo.find_by_year(period.year_id).await?;
            if period.period_type.is_annual() {
                for yp in year_periods {
                    period_ids.insert(yp.id);
                }
            } else {
                // Include direct and nested child sub-periods of the source period
                let mut frontier = vec![source_period_id];
                while let Some(parent_id) = frontier.pop() {
                    for yp in &year_periods {
                        if yp.parent_id == Some(parent_id) && period_ids.insert(yp.id) {
                            frontier.push(yp.id);
                        }
                    }
                }
            }
        }
        Ok(period_ids)
    }

    async fn load_official_outcomes_by_student(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        source_period: Option<&AcademicPeriod>,
        source_period_id: Uuid,
        section_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, OfficialStudentOutcome>, DomainError> {
        let Some(assessment_service) = &self.assessment_service else {
            return Ok(HashMap::new());
        };
        let Some(period) = source_period else {
            return Ok(HashMap::new());
        };

        let mut outcomes: HashMap<Uuid, OfficialStudentOutcome> = HashMap::new();
        for &section_id in section_ids {
            if period.period_type.is_annual() {
                let cards = assessment_service
                    .calculate_class_annual_report_cards(
                        ctx,
                        org_id,
                        section_id,
                        period.year_id,
                        None,
                    )
                    .await?;
                for card in cards {
                    let failed_subjects: Vec<String> = card
                        .subjects
                        .iter()
                        .filter(|s| {
                            s.counts_in_total
                                && matches!(
                                    s.status,
                                    AcademicStatus::Failed
                                        | AcademicStatus::ResitEligible
                                        | AcademicStatus::Deprived
                                        | AcademicStatus::Absent
                                )
                        })
                        .map(|s| {
                            s.subject_name_ar
                                .clone()
                                .unwrap_or_else(|| s.subject_name.clone())
                        })
                        .collect();
                    outcomes.insert(
                        card.student_id,
                        OfficialStudentOutcome {
                            overall_percentage: Some(card.overall_percentage),
                            gpa: card.cumulative_gpa,
                            status: card.status,
                            failed_subjects_count: card.failed_subjects_count as u32,
                            failed_subjects,
                        },
                    );
                }
            } else if period.period_type.is_term() {
                let cards = assessment_service
                    .calculate_class_term_report_cards(
                        ctx,
                        org_id,
                        section_id,
                        source_period_id,
                        None,
                    )
                    .await?;
                for card in cards {
                    let failed_subjects: Vec<String> = card
                        .subjects
                        .iter()
                        .filter(|s| {
                            s.counts_in_total
                                && matches!(
                                    s.status,
                                    AcademicStatus::Failed
                                        | AcademicStatus::ResitEligible
                                        | AcademicStatus::Deprived
                                        | AcademicStatus::Absent
                                )
                        })
                        .map(|s| {
                            s.subject_name_ar
                                .clone()
                                .unwrap_or_else(|| s.subject_name.clone())
                        })
                        .collect();
                    outcomes.insert(
                        card.student_id,
                        OfficialStudentOutcome {
                            overall_percentage: Some(card.overall_percentage),
                            gpa: card.gpa,
                            status: card.status,
                            failed_subjects_count: card.failed_subjects_count as u32,
                            failed_subjects,
                        },
                    );
                }
            } else {
                let cards = assessment_service
                    .calculate_class_period_report_cards(
                        ctx,
                        org_id,
                        section_id,
                        source_period_id,
                        None,
                    )
                    .await?;
                for card in cards {
                    let failed_subjects: Vec<String> = card
                        .subjects
                        .iter()
                        .filter(|s| {
                            s.counts_in_total
                                && matches!(
                                    s.status,
                                    AcademicStatus::Failed
                                        | AcademicStatus::ResitEligible
                                        | AcademicStatus::Deprived
                                        | AcademicStatus::Absent
                                )
                        })
                        .map(|s| {
                            s.subject_name_ar
                                .clone()
                                .unwrap_or_else(|| s.subject_name.clone())
                        })
                        .collect();
                    outcomes.insert(
                        card.student_id,
                        OfficialStudentOutcome {
                            overall_percentage: Some(card.overall_percentage),
                            gpa: None,
                            status: card.status,
                            failed_subjects_count: failed_subjects.len() as u32,
                            failed_subjects,
                        },
                    );
                }
            }
        }
        Ok(outcomes)
    }

    async fn load_attendance_by_student(
        &self,
        org_id: Uuid,
        source_period: Option<&AcademicPeriod>,
    ) -> Result<HashMap<Uuid, Vec<orbis_domain::entities::attendance::Attendance>>, DomainError>
    {
        let Some(repo) = &self.attendance_repo else {
            return Ok(HashMap::new());
        };
        let mut grouped: HashMap<Uuid, Vec<orbis_domain::entities::attendance::Attendance>> =
            HashMap::new();
        let mut page = 1u64;
        loop {
            let list = repo
                .list(
                    org_id,
                    AttendanceFilter {
                        pagination: Some(PaginationParams {
                            page: Some(page),
                            page_size: Some(PaginationParams::MAX_PAGE_SIZE),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                )
                .await?;
            let count = list.items.len();
            for att in list.items {
                if let Some(period) = source_period {
                    let start = period.start_date.date_naive();
                    let end = period.end_date.date_naive();
                    if att.attendance_date < start || att.attendance_date > end {
                        continue;
                    }
                }
                grouped.entry(att.student_id).or_default().push(att);
            }
            if (count as u64) < PaginationParams::MAX_PAGE_SIZE {
                break;
            }
            page += 1;
        }
        Ok(grouped)
    }

    async fn load_unpaid_balances_by_student(
        &self,
        org_id: Uuid,
        scoped_period_ids: &HashSet<Uuid>,
    ) -> Result<HashMap<Uuid, Decimal>, DomainError> {
        let Some(repo) = &self.fee_repo else {
            return Ok(HashMap::new());
        };
        let fees = repo.find_by_org(org_id).await?;
        let mut balances: HashMap<Uuid, Decimal> = HashMap::new();
        for fee in fees {
            if scoped_period_ids.contains(&fee.period_id)
                && !matches!(
                    fee.status,
                    FeeStatus::Cancelled | FeeStatus::Refunded | FeeStatus::Paid
                )
                && fee.balance_due > Decimal::ZERO
            {
                *balances.entry(fee.student_id).or_default() += fee.balance_due;
            }
        }
        Ok(balances)
    }

    async fn resolve_student_gpa(
        &self,
        org_id: Uuid,
        student_id: Uuid,
        period_id: Uuid,
    ) -> Option<Decimal> {
        let repo = self.gpa_repo.as_ref()?;
        let records = repo.find_by_student_in_org(org_id, student_id).await.ok()?;
        records
            .iter()
            .find(|r| r.period_id == period_id)
            .or_else(|| records.last())
            .map(|r| r.cumulative_gpa)
    }
}

fn compute_attendance_rate(
    records: Option<&Vec<orbis_domain::entities::attendance::Attendance>>,
) -> Option<Decimal> {
    let records = records?;
    if records.is_empty() {
        return None;
    }
    let mut total = 0u32;
    let mut present = 0u32;
    for rec in records {
        total += 1;
        let status = rec.status.trim().to_ascii_lowercase();
        if matches!(status.as_str(), "present" | "late" | "excused") {
            present += 1;
        }
    }
    if total == 0 {
        return None;
    }
    let pct = (Decimal::from(present) / Decimal::from(total)) * Decimal::from(100);
    Some(pct.round_dp(2))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AcademicEvaluationOutcome {
    EligibleForPromotion,
    ResitPending,
    Retain,
}

fn evaluate_academic_rule(
    institution_type: InstitutionType,
    student_opt: Option<&Student>,
    outcome_opt: Option<&OfficialStudentOutcome>,
    final_gpa: Option<Decimal>,
) -> (AcademicEvaluationOutcome, String) {
    if let Some(student) = student_opt {
        if matches!(
            student.standing,
            AcademicStanding::AcademicWarning3 | AcademicStanding::Probation
        ) {
            return (
                AcademicEvaluationOutcome::Retain,
                format!(
                    "Academic standing requires retention or review ({})",
                    student.standing
                ),
            );
        }
    }

    if matches!(institution_type, InstitutionType::General) {
        return (
            AcademicEvaluationOutcome::Retain,
            "Academic progression is not configured for a general ERP organization".into(),
        );
    }

    let Some(outcome) = outcome_opt else {
        if matches!(institution_type, InstitutionType::University) {
            if let Some(gpa) = final_gpa {
                if gpa > Decimal::ZERO {
                    return (
                        AcademicEvaluationOutcome::EligibleForPromotion,
                        "Eligible for university level/term progression".into(),
                    );
                }
            }
        }
        return (
            AcademicEvaluationOutcome::Retain,
            "No evaluated grades found for this period — cannot promote".into(),
        );
    };

    match outcome.status {
        AcademicStatus::Passed | AcademicStatus::PassedWithHonors | AcademicStatus::Promoted => (
            AcademicEvaluationOutcome::EligibleForPromotion,
            "Eligible for advancement to next level".into(),
        ),
        AcademicStatus::ConditionalPass => (
            AcademicEvaluationOutcome::EligibleForPromotion,
            format!(
                "Eligible for conditional promotion ({} failed subject(s))",
                outcome.failed_subjects_count
            ),
        ),
        AcademicStatus::ResitEligible => (
            AcademicEvaluationOutcome::ResitPending,
            if outcome.failed_subjects.is_empty() {
                format!(
                    "Pending resit / second-round exam ({} failed subject(s))",
                    outcome.failed_subjects_count
                )
            } else {
                format!(
                    "Pending resit / second-round exam: {}",
                    outcome.failed_subjects.join(", ")
                )
            },
        ),
        AcademicStatus::Deprived => (
            AcademicEvaluationOutcome::Retain,
            "Deprived due to attendance or eligibility policy".into(),
        ),
        AcademicStatus::Absent => (
            AcademicEvaluationOutcome::Retain,
            "Absent from required examinations".into(),
        ),
        AcademicStatus::Incomplete => (
            AcademicEvaluationOutcome::Retain,
            "Incomplete academic grades — cannot promote".into(),
        ),
        AcademicStatus::Failed
        | AcademicStatus::Probation
        | AcademicStatus::Withdrawn
        | AcademicStatus::Repeated => (
            AcademicEvaluationOutcome::Retain,
            if outcome.failed_subjects.is_empty() {
                format!("Academic status '{}' requires retention", outcome.status)
            } else {
                format!(
                    "Failed {} subject(s): {}",
                    outcome.failed_subjects_count,
                    outcome.failed_subjects.join(", ")
                )
            },
        ),
    }
}

#[derive(Debug, Clone)]
struct LevelNode {
    code: String,
    stage_idx: usize,
    order: u32,
    track: Option<String>,
}

#[derive(Debug, Clone)]
struct LevelGraph {
    nodes: Vec<LevelNode>,
    is_custom: bool,
}

fn resolve_level_graph(
    settings: &OrganizationSettings,
    institution_type: &InstitutionType,
) -> LevelGraph {
    if !settings.promotion.level_progression_order.is_empty() {
        let nodes = settings
            .promotion
            .level_progression_order
            .iter()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .enumerate()
            .map(|(idx, code)| LevelNode {
                code,
                stage_idx: 0,
                order: (idx as u32) + 1,
                track: None,
            })
            .collect();
        return LevelGraph {
            nodes,
            is_custom: true,
        };
    }

    let profile = CountryProfile::yemen();
    let allowed_stages: &[&str] = match institution_type {
        InstitutionType::School => &["BASIC", "SECONDARY"],
        InstitutionType::University => &["HIGHER_ED"],
        InstitutionType::Institute => &["VOCATIONAL"],
        InstitutionType::General => &[],
    };

    let mut nodes = Vec::new();
    let mut seen = HashSet::new();
    let mut stage_idx = 0usize;
    for stage in profile.stages {
        if !allowed_stages.is_empty()
            && !allowed_stages
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&stage.code))
        {
            continue;
        }
        for lvl in stage.levels {
            let EducationLevel {
                code, order, track, ..
            } = lvl;
            if seen.insert(code.to_ascii_lowercase()) {
                nodes.push(LevelNode {
                    code,
                    stage_idx,
                    order,
                    track,
                });
            }
        }
        stage_idx += 1;
    }

    LevelGraph {
        nodes,
        is_custom: false,
    }
}

fn find_next_level_candidates<'a>(
    source_level: &str,
    source_track: Option<&str>,
    graph: &'a LevelGraph,
) -> Vec<&'a LevelNode> {
    let normalized = source_level.trim().to_ascii_lowercase();
    let Some(current) = graph
        .nodes
        .iter()
        .find(|n| n.code.to_ascii_lowercase() == normalized)
    else {
        return Vec::new();
    };

    if graph.is_custom {
        return graph
            .nodes
            .iter()
            .filter(|n| n.order == current.order + 1)
            .collect();
    }

    let same_stage_higher: Vec<&LevelNode> = graph
        .nodes
        .iter()
        .filter(|n| n.stage_idx == current.stage_idx && n.order > current.order)
        .collect();

    if !same_stage_higher.is_empty() {
        let effective_track = source_track.or(current.track.as_deref());
        if let Some(track) = effective_track {
            let mut track_matched: Vec<&LevelNode> = same_stage_higher
                .iter()
                .copied()
                .filter(|n| {
                    n.track
                        .as_deref()
                        .is_some_and(|t| t.eq_ignore_ascii_case(track))
                })
                .collect();
            track_matched.sort_by_key(|n| n.order);
            if let Some(first_order) = track_matched.first().map(|n| n.order) {
                return track_matched
                    .into_iter()
                    .filter(|n| n.order == first_order)
                    .collect();
            }
            // A tracked level (e.g. G12_SCI) with no higher level in the same track is final.
            if current
                .track
                .as_deref()
                .is_some_and(|t| !t.eq_ignore_ascii_case("general"))
            {
                return Vec::new();
            }
        }

        if let Some(min_order) = same_stage_higher.iter().map(|n| n.order).min() {
            return same_stage_higher
                .into_iter()
                .filter(|n| n.order == min_order)
                .collect();
        }
    }

    // Transition from the last order of one stage (e.g. BASIC G09) to the entry order of the next stage (SECONDARY G10)
    let max_stage_order = graph
        .nodes
        .iter()
        .filter(|n| n.stage_idx == current.stage_idx)
        .map(|n| n.order)
        .max()
        .unwrap_or(current.order);
    if current.order == max_stage_order {
        if let Some(next_entry_order) = graph
            .nodes
            .iter()
            .filter(|n| n.stage_idx == current.stage_idx + 1)
            .map(|n| n.order)
            .min()
        {
            return graph
                .nodes
                .iter()
                .filter(|n| n.stage_idx == current.stage_idx + 1 && n.order == next_entry_order)
                .collect();
        }
    }

    Vec::new()
}

fn is_final_level(source_section: Option<&Section>, graph: &LevelGraph) -> bool {
    let Some(section) = source_section else {
        return false;
    };
    let Some(level) = section.level.as_deref() else {
        return false;
    };
    let normalized = level.trim().to_ascii_lowercase();
    if !graph
        .nodes
        .iter()
        .any(|n| n.code.to_ascii_lowercase() == normalized)
    {
        return false;
    }
    find_next_level_candidates(level, section.track.as_deref(), graph).is_empty()
}

fn suggest_target_section<'a>(
    source_section: Option<&Section>,
    graph: &LevelGraph,
    all_sections: impl Iterator<Item = &'a Section>,
) -> Option<Uuid> {
    let source = source_section?;
    let source_level = source.level.as_deref()?;
    let next_levels = find_next_level_candidates(source_level, source.track.as_deref(), graph);
    if next_levels.is_empty() {
        return None;
    }

    let next_codes: HashSet<String> = next_levels
        .iter()
        .map(|n| n.code.to_ascii_lowercase())
        .collect();

    let candidates: Vec<&Section> = all_sections
        .filter(|s| {
            s.is_active
                && !s.is_deleted
                && s.level
                    .as_deref()
                    .is_some_and(|l| next_codes.contains(&l.trim().to_ascii_lowercase()))
        })
        .collect();

    // Prefer same org_unit_id + same track, then same track, then any active section in next level.
    candidates
        .iter()
        .find(|s| s.org_unit_id == source.org_unit_id && s.track == source.track)
        .or_else(|| candidates.iter().find(|s| s.track == source.track))
        .or_else(|| candidates.first())
        .map(|s| s.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_section(code: &str, level: &str, track: Option<&str>) -> Section {
        let now = Utc::now();
        Section {
            id: Uuid::new_v4(),
            org_id: Uuid::new_v4(),
            org_unit_id: None,
            section_type: "class".into(),
            code: code.into(),
            name: code.into(),
            name_ar: None,
            level: Some(level.into()),
            track: track.map(str::to_string),
            capacity: Some(40),
            color: None,
            assessment_scheme_id: None,
            is_active: true,
            is_deleted: false,
            deleted_at: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn school_level_graph_preserves_scientific_and_literary_tracks() {
        let settings = OrganizationSettings::default();
        let graph = resolve_level_graph(&settings, &InstitutionType::School);

        let g09 = make_section("9A", "G09", None);
        let g10 = make_section("10A", "G10", None);
        let g11_sci = make_section("11S", "G11_SCI", Some("scientific"));
        let g11_lit = make_section("11L", "G11_LIT", Some("literary"));
        let g12_sci = make_section("12S", "G12_SCI", Some("scientific"));
        let g12_lit = make_section("12L", "G12_LIT", Some("literary"));
        let all = [&g09, &g10, &g11_sci, &g11_lit, &g12_sci, &g12_lit];

        // G09 -> G10
        assert_eq!(
            suggest_target_section(Some(&g09), &graph, all.iter().copied()),
            Some(g10.id)
        );
        // G11_SCI -> G12_SCI (never G11_LIT)
        assert_eq!(
            suggest_target_section(Some(&g11_sci), &graph, all.iter().copied()),
            Some(g12_sci.id)
        );
        // G11_LIT -> G12_LIT
        assert_eq!(
            suggest_target_section(Some(&g11_lit), &graph, all.iter().copied()),
            Some(g12_lit.id)
        );
        // Both G12_SCI and G12_LIT are final graduating levels
        assert!(!is_final_level(Some(&g09), &graph));
        assert!(!is_final_level(Some(&g11_sci), &graph));
        assert!(is_final_level(Some(&g12_sci), &graph));
        assert!(is_final_level(Some(&g12_lit), &graph));
    }

    #[test]
    fn evaluate_academic_rule_handles_resit_and_missing_grades() {
        // Missing grades -> Retain (never Promote)
        let (outcome_none, _) = evaluate_academic_rule(InstitutionType::School, None, None, None);
        assert_eq!(outcome_none, AcademicEvaluationOutcome::Retain);

        // ResitEligible -> ResitPending
        let resit = OfficialStudentOutcome {
            overall_percentage: Some(Decimal::from(65)),
            gpa: None,
            status: AcademicStatus::ResitEligible,
            failed_subjects_count: 2,
            failed_subjects: vec!["الرياضيات".into(), "الفيزياء".into()],
        };
        let (outcome_resit, reason) =
            evaluate_academic_rule(InstitutionType::School, None, Some(&resit), None);
        assert_eq!(outcome_resit, AcademicEvaluationOutcome::ResitPending);
        assert!(reason.contains("الرياضيات"));

        // Passed -> EligibleForPromotion
        let passed = OfficialStudentOutcome {
            overall_percentage: Some(Decimal::from(82)),
            gpa: None,
            status: AcademicStatus::Passed,
            failed_subjects_count: 0,
            failed_subjects: vec![],
        };
        let (outcome_pass, _) =
            evaluate_academic_rule(InstitutionType::School, None, Some(&passed), None);
        assert_eq!(
            outcome_pass,
            AcademicEvaluationOutcome::EligibleForPromotion
        );
    }
}
