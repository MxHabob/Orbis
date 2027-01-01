use crate::context::RequestContext;
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::repositories::{
    AcademicCalendarRepository, AcademicPeriodRepository, AssessmentSchemeRepository,
    AttendanceRepository, BehaviorRecordRepository, EmployeeRepository, EnrollmentRepository,
    ExamScheduleRepository, ExamSessionRepository, GpaRecordRepository, GradeImportRepository,
    GradeRepository, LessonSubstitutionRepository, OrganizationRepository,
    OverrideRequestRepository, ResultSnapshotRepository, ScheduledLessonRepository,
    SecretNumberRepository, SectionRepository, SectionSubjectRepository, SettingsRepository,
    StudentRepository, SubjectRepository,
};
use crate::services::calculation_engine::{
    AcademicCalculationEngine, AstNode, CalcEngine, apply_rounding,
};
use chrono::{NaiveDate, Utc};
use orbis_domain::entities::academic_calculation::{CalculationPlan, CalculationUnit};
use orbis_domain::entities::academic_period::{AcademicPeriod, AcademicPeriodState};
use orbis_domain::entities::academic_policy::{
    AcademicPolicy, AcademicStatus, ComponentScore, PeriodAssessmentResult, PeriodComponentScores,
    ResultLifecycleState, ResultSnapshot, StudentAnnualReportCard, StudentCertificateReportCard,
    StudentPeriodReportCard, StudentTermReportCard, SubjectPeriodScoreRow, SubjectTermResult,
};
use orbis_domain::entities::assessment_scheme::{
    AssessmentComponent, AssessmentComponentKind, AssessmentLevel, AssessmentScheme,
    InstitutionScope,
};
use orbis_domain::entities::attendance::Attendance;
use orbis_domain::entities::behavior_record::BehaviorRecord;
use orbis_domain::entities::enrollment::{Enrollment, EnrollmentStatus};
use orbis_domain::entities::exam_schedule::ExamSchedule;
use orbis_domain::entities::exam_session::ExamSession;
use orbis_domain::entities::gpa_record::CumulativeGpaRecord;
use orbis_domain::entities::grade::Grade;
use orbis_domain::entities::grade_import::{GradeImportJob, GradeImportRow, GradeImportStatus};
use orbis_domain::entities::section_subject::SectionSubject;
use orbis_domain::entities::settings::StudentSortSettings;
use orbis_domain::entities::student::{AcademicStanding, Student, StudentDetail};
use orbis_domain::errors::{DomainError, PeriodOverrideTarget};
use orbis_domain::iam::permission::Permission;
use orbis_domain::queries::filters::{AttendanceFilter, GradeFilter, PaginatedList};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

fn missing_required_component<'s, 'g, I>(
    scheme: &'s AssessmentScheme,
    grades: I,
) -> Option<&'s AssessmentComponent>
where
    I: Iterator<Item = &'g Grade> + Clone,
{
    scheme
        .components
        .iter()
        .filter(|component| component.is_required)
        .find(|component| {
            !grades.clone().any(|grade| {
                grade
                    .component_code
                    .as_deref()
                    .is_some_and(|code| code.eq_ignore_ascii_case(&component.code))
                    || grade
                        .component_id
                        .is_some_and(|id| id.to_string().eq_ignore_ascii_case(&component.code))
            })
        })
}

fn weighted_gpa<I>(results: I, policy: &AcademicPolicy, fallback: Decimal) -> Decimal
where
    I: IntoIterator<Item = (Decimal, Decimal)>,
{
    let (weighted_points, credits) = results.into_iter().fold(
        (Decimal::ZERO, Decimal::ZERO),
        |(points, credits), (percentage, credit_hours)| {
            (
                points + policy.evaluate_percentage(percentage).grade_points * credit_hours,
                credits + credit_hours,
            )
        },
    );
    if credits > Decimal::ZERO {
        apply_rounding(
            weighted_points / credits,
            policy.rounding_mode,
            policy.decimal_places,
        )
    } else {
        fallback
    }
}

fn validate_grade_period(
    periods: &HashMap<Uuid, AcademicPeriod>,
    org_id: Uuid,
    grade_period_id: Uuid,
    offering: &SectionSubject,
) -> Result<(), DomainError> {
    let invalid_context = || {
        DomainError::Unauthorized(
            "Section subject is not valid for this organization and period".into(),
        )
    };
    if offering.org_id != org_id {
        return Err(invalid_context());
    }
    let Some(grade_period) = periods.get(&grade_period_id) else {
        return if periods.is_empty() && offering.period_id == grade_period_id {
            Ok(())
        } else {
            Err(invalid_context())
        };
    };
    if grade_period.org_id != org_id {
        return Err(invalid_context());
    }
    let mut current = grade_period;
    let mut archived = current.state == AcademicPeriodState::Archived;
    let mut locked = current.is_locked;
    while current.id != offering.period_id {
        current = current
            .parent_id
            .and_then(|id| periods.get(&id))
            .filter(|period| period.org_id == org_id && period.year_id == grade_period.year_id)
            .ok_or_else(invalid_context)?;
        archived |= current.state == AcademicPeriodState::Archived;
        locked |= current.is_locked;
    }
    if archived {
        return Err(DomainError::BusinessRule(
            "Grades in archived periods cannot be edited".into(),
        ));
    }
    if !grade_period.period_kind.has_grade_entry() {
        return Err(DomainError::BusinessRule(
            "Grades are unavailable for this type of academic period".into(),
        ));
    }
    if locked || !grade_period.can_enter_grades() {
        return Err(DomainError::PeriodOverrideRequired(vec![
            PeriodOverrideTarget::grade(grade_period_id, offering.id),
        ]));
    }
    Ok(())
}

fn scheme_matches_period_level(scheme: &AssessmentScheme, period: &AcademicPeriod) -> bool {
    use orbis_domain::entities::academic_period::PeriodType;
    if period.period_type.is_sub_period() {
        matches!(
            scheme.level,
            AssessmentLevel::MonthlyPeriod | AssessmentLevel::Coursework
        )
    } else if period.period_type.is_term() {
        matches!(
            scheme.level,
            AssessmentLevel::Term | AssessmentLevel::Final | AssessmentLevel::Certificate
        )
    } else if period.period_type == PeriodType::Annual {
        matches!(
            scheme.level,
            AssessmentLevel::Annual | AssessmentLevel::Certificate
        )
    } else {
        true
    }
}

/// Resolves the authoritative `AssessmentScheme` for a given `grade_period` and context.
/// Priority (most specific -> most general, only when compatible with the period's level):
/// 1. Explicit `offering_scheme_id` (section_subject -> section -> subject default).
/// 2. Explicit `grade_period.assessment_scheme_id()` binding.
/// 3. Organization default scheme matching the period's structural level, then any `is_default` scheme.
pub(crate) fn resolve_scheme_for_period<'a>(
    grade_period: Option<&AcademicPeriod>,
    offering_scheme_id: Option<Uuid>,
    schemes: &'a [AssessmentScheme],
) -> Option<&'a AssessmentScheme> {
    use orbis_domain::entities::academic_period::PeriodType;

    if let Some(oid) = offering_scheme_id
        && let Some(found) = schemes.iter().find(|s| s.id == oid)
        && grade_period.is_none_or(|p| scheme_matches_period_level(found, p))
    {
        return Some(found);
    }

    if let Some(period) = grade_period
        && let Some(bound_id) = period.assessment_scheme_id()
        && let Some(found) = schemes.iter().find(|s| s.id == bound_id)
    {
        return Some(found);
    }

    if let Some(period) = grade_period {
        if period.period_type.is_sub_period() {
            if let Some(sub_default) = schemes.iter().find(|s| {
                s.is_default
                    && matches!(
                        s.level,
                        AssessmentLevel::MonthlyPeriod | AssessmentLevel::Coursework
                    )
            }) {
                return Some(sub_default);
            }
        } else if period.period_type.is_term() {
            if let Some(term_default) = schemes.iter().find(|s| {
                s.is_default && matches!(s.level, AssessmentLevel::Term | AssessmentLevel::Final)
            }) {
                return Some(term_default);
            }
        } else if period.period_type == PeriodType::Annual
            && let Some(annual_default) = schemes
                .iter()
                .find(|s| s.is_default && s.level == AssessmentLevel::Annual)
        {
            return Some(annual_default);
        }
    }

    schemes
        .iter()
        .find(|s| s.is_default)
        .or_else(|| schemes.first())
}

fn resolve_enrollment_for_offering<'a>(
    enrollments: impl IntoIterator<Item = &'a Enrollment>,
    offering: &SectionSubject,
) -> Result<&'a Enrollment, DomainError> {
    let mut matches = enrollments.into_iter().filter(|enrollment| {
        enrollment.period_id == offering.period_id
            && enrollment.section_id == Some(offering.section_id)
    });
    let Some(enrollment) = matches.next() else {
        return Err(DomainError::NotFound(
            "Enrollment not found for this period and section".into(),
        ));
    };
    if matches.next().is_some() {
        return Err(DomainError::Validation(
            "Enrollment is ambiguous; specify enrollment_id".into(),
        ));
    }
    Ok(enrollment)
}

fn resolve_grade_component(
    org_id: Uuid,
    scheme: Option<&AssessmentScheme>,
    assigned_scheme: bool,
    component_code: Option<&str>,
    component_id: Option<Uuid>,
) -> Result<
    (
        Option<String>,
        Option<Decimal>,
        Option<AssessmentComponentKind>,
    ),
    DomainError,
> {
    let code = component_code
        .map(str::trim)
        .filter(|code| !code.is_empty());
    let Some(scheme) = scheme else {
        let canonical_code = code
            .map(str::to_owned)
            .or_else(|| component_id.map(|id| id.to_string()));
        return Ok((canonical_code, None, None));
    };
    if scheme.org_id != org_id {
        return Err(DomainError::Unauthorized(
            "Assessment scheme belongs to another organization".into(),
        ));
    }
    if component_code.is_none() && component_id.is_none() {
        return Ok((None, None, None));
    }
    let legacy_id = component_id.map(|id| id.to_string());
    let component = scheme.components.iter().find(|component| {
        let candidate = component.code.trim();
        code.is_some_and(|code| candidate.eq_ignore_ascii_case(code))
            || legacy_id
                .as_deref()
                .is_some_and(|id| candidate.eq_ignore_ascii_case(id))
    });
    let Some(component) = component else {
        if !assigned_scheme {
            return Ok((code.map(str::to_owned), None, None));
        }
        return Err(DomainError::Validation(
            "The assessment component is not defined by the section subject's assessment scheme"
                .into(),
        ));
    };
    let candidate = component.code.trim();
    if component_code.is_some_and(|code| !candidate.eq_ignore_ascii_case(code.trim()))
        || legacy_id
            .as_deref()
            .is_some_and(|id| !candidate.eq_ignore_ascii_case(id))
    {
        return Err(DomainError::Validation(
            "Assessment component code and legacy ID do not match".into(),
        ));
    }
    Ok((
        Some(component.code.clone()),
        Some(component.max_score),
        component.component_type,
    ))
}

fn compare_student_details(
    a_id: Uuid,
    a_fallback_number: Option<&str>,
    a_detail: Option<&StudentDetail>,
    b_id: Uuid,
    b_fallback_number: Option<&str>,
    b_detail: Option<&StudentDetail>,
    settings: &StudentSortSettings,
) -> std::cmp::Ordering {
    orbis_domain::arabic::compare_student_details(
        a_id,
        a_fallback_number,
        a_detail,
        None,
        b_id,
        b_fallback_number,
        b_detail,
        None,
        settings,
    )
}

fn collect_descendant_periods(
    all_periods: &[AcademicPeriod],
    org_id: Uuid,
    root_period_id: Uuid,
) -> Vec<AcademicPeriod> {
    let mut descendants = Vec::new();
    let mut queue = std::collections::VecDeque::from([root_period_id]);
    let mut seen = HashSet::from([root_period_id]);
    while let Some(parent_id) = queue.pop_front() {
        for candidate in all_periods {
            if candidate.org_id == org_id
                && candidate.parent_id == Some(parent_id)
                && seen.insert(candidate.id)
            {
                descendants.push(candidate.clone());
                queue.push_back(candidate.id);
            }
        }
    }
    descendants.sort_by_key(|period| period.sort_order.unwrap_or(i32::MAX));
    descendants
}

fn validate_assessment_components(
    scheme_max_score: Decimal,
    components: &[AssessmentComponent],
) -> Result<(), DomainError> {
    if components.is_empty() {
        return Ok(());
    }

    let mut codes = std::collections::HashSet::new();
    let mut sort_orders = std::collections::HashSet::new();
    let mut total_weight = Decimal::ZERO;
    let mut total_max_score = Decimal::ZERO;

    for component in components {
        if component.code.trim().is_empty() {
            return Err(DomainError::Validation(
                "Assessment component code is required".into(),
            ));
        }
        if component.name.trim().is_empty() {
            return Err(DomainError::Validation(
                "Assessment component name is required".into(),
            ));
        }
        if !codes.insert(component.code.trim().to_lowercase()) {
            return Err(DomainError::Validation(
                "Assessment component codes must be unique".into(),
            ));
        }
        if component.sort_order <= 0 {
            return Err(DomainError::Validation(
                "Assessment component sort order must be positive".into(),
            ));
        }
        if !sort_orders.insert(component.sort_order) {
            return Err(DomainError::Validation(
                "Assessment component sort orders must be unique".into(),
            ));
        }
        if component.max_score <= Decimal::ZERO {
            return Err(DomainError::Validation(
                "Assessment component maximum score must be positive".into(),
            ));
        }
        if component.weight < Decimal::ZERO {
            return Err(DomainError::Validation(
                "Assessment component weight cannot be negative".into(),
            ));
        }
        if let Some(min_score) = component.min_score {
            if min_score < Decimal::ZERO || min_score > component.max_score {
                return Err(DomainError::Validation(
                    "Assessment component passing score must be within the component score range"
                        .into(),
                ));
            }
        }
        total_weight += component.weight;
        total_max_score += component.max_score;
    }

    let tolerance = Decimal::new(1, 3);
    let weighted_sum_within_limit = total_weight <= Decimal::ONE + tolerance;
    let raw_score_sum_within_limit = total_max_score <= scheme_max_score + tolerance;

    if !weighted_sum_within_limit && !raw_score_sum_within_limit {
        return Err(DomainError::Validation(
            "Assessment component weights or maximum scores cannot exceed the scheme total".into(),
        ));
    }
    Ok(())
}

pub struct BatchGradeItem {
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub enrollment_id: Option<Uuid>,
    pub section_subject_id: Uuid,
    pub component_code: Option<String>,
    pub component_id: Option<Uuid>,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    pub is_excused: bool,
    pub is_exempt: bool,
    pub is_absent: bool,
    pub is_deprived: bool,
    pub is_final: bool,
    pub change_reason: Option<String>,
    pub notes: Option<String>,
}

pub struct GradeImportInputRow {
    pub student_number: String,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    pub is_absent: bool,
    pub is_excused: bool,
    pub is_exempt: bool,
    pub is_deprived: bool,
    pub notes: Option<String>,
    pub input_errors: Vec<String>,
}

struct ValidatedGradeContext {
    enrollment_id: Uuid,
    component_code: Option<String>,
    component_max_score: Option<Decimal>,
    component_type: Option<AssessmentComponentKind>,
}

fn is_final_exam_grade(grade: &Grade) -> bool {
    grade
        .component_type
        .map(|kind| kind == AssessmentComponentKind::FinalExam)
        .unwrap_or(grade.is_final)
}

fn is_resit_component_grade(grade: &Grade) -> bool {
    grade.component_code.as_deref().is_some_and(|code| {
        matches!(
            code.trim().to_ascii_lowercase().as_str(),
            "resit" | "resit_exam" | "october_resit" | "supplementary_exam"
        )
    })
}

fn resolve_resit_grade<'a>(
    student_grades: &'a [Grade],
    period_id: Uuid,
    child_periods: &[orbis_domain::entities::academic_period::AcademicPeriod],
) -> Option<&'a Grade> {
    let resit_period_ids: std::collections::HashSet<Uuid> = child_periods
        .iter()
        .filter(|cp| cp.is_resit_exam())
        .map(|cp| cp.id)
        .collect();
    student_grades.iter().find(|g| {
        !g.is_exempt
            && !g.is_excused
            && (resit_period_ids.contains(&g.period_id)
                || (g.period_id == period_id && is_resit_component_grade(g)))
    })
}

fn collect_direct_term_coursework(
    grades: &[&Grade],
    period_id: Uuid,
    period_name: &str,
    period_name_ar: Option<&str>,
    scheme_max: Option<Decimal>,
) -> Option<PeriodAssessmentResult> {
    let direct_components: Vec<ComponentScore> = grades
        .iter()
        .copied()
        .filter(|g| !is_final_exam_grade(g) && !is_resit_component_grade(g))
        .map(|g| ComponentScore {
            code: g
                .component_code
                .clone()
                .or_else(|| g.component_id.map(|cid| cid.to_string()))
                .unwrap_or_else(|| "TOTAL".into()),
            name: g.notes.clone().unwrap_or_else(|| "Score".into()),
            name_ar: None,
            score: if g.is_absent || g.is_deprived {
                Decimal::ZERO
            } else {
                g.score
            },
            max_score: g.max_score,
        })
        .collect();
    if direct_components.is_empty() {
        return None;
    }
    let computed_max: Decimal = direct_components.iter().map(|c| c.max_score).sum();
    let mut breakdown = PeriodComponentScores {
        components: direct_components,
        total: Decimal::ZERO,
        total_max: if computed_max > Decimal::ZERO {
            computed_max
        } else {
            scheme_max.unwrap_or_else(|| Decimal::from(100))
        },
    };
    breakdown.compute_total();
    Some(PeriodAssessmentResult {
        period_id,
        period_code: "TERM".into(),
        period_name: period_name.to_string(),
        period_name_ar: period_name_ar.map(str::to_string),
        breakdown,
    })
}

fn resolve_term_subject_inputs(
    student_grades: &[Grade],
    period_id: Uuid,
    period_name: &str,
    child_periods: &[orbis_domain::entities::academic_period::AcademicPeriod],
    scheme_max: Option<Decimal>,
    strategy: orbis_domain::entities::academic_policy::TermAggregationStrategy,
) -> Result<
    (
        Vec<PeriodAssessmentResult>,
        Option<Decimal>,
        Option<Decimal>,
        Option<orbis_domain::entities::grade::GradeEntryStatus>,
    ),
    DomainError,
> {
    use orbis_domain::entities::academic_policy::TermAggregationStrategy;

    let mut monthly_results = Vec::new();
    let mut term_final_exam = None;
    let mut term_final_exam_max = None;
    let mut exam_entry_status = None;

    if !child_periods.is_empty() {
        let mut direct_exam_period_grades: Vec<&Grade> = Vec::new();
        for cp in child_periods {
            let period_grades: Vec<&Grade> = student_grades
                .iter()
                .filter(|g| g.period_id == cp.id)
                .collect();

            if cp.is_resit_exam() {
                continue;
            }
            if cp.is_term_final_exam() {
                if let Some(exam_grade) = select_final_exam_grade(&period_grades)? {
                    if term_final_exam.is_some() {
                        return Err(DomainError::BusinessRule(
                            "Multiple final examination periods require an explicit aggregation rule"
                                .into(),
                        ));
                    }
                    term_final_exam = Some(exam_grade.score);
                    term_final_exam_max = Some(exam_grade.max_score);
                    exam_entry_status = Some(exam_grade.entry_status());
                }
                direct_exam_period_grades.extend(period_grades);
            } else if strategy != TermAggregationStrategy::DirectComponents
                && !period_grades.is_empty()
            {
                let components: Vec<ComponentScore> = period_grades
                    .iter()
                    .map(|g| ComponentScore {
                        code: g
                            .component_code
                            .clone()
                            .or_else(|| g.component_id.map(|cid| cid.to_string()))
                            .unwrap_or_else(|| "TOTAL".into()),
                        name: g.notes.clone().unwrap_or_else(|| "Score".into()),
                        name_ar: None,
                        score: if g.is_absent || g.is_deprived {
                            Decimal::ZERO
                        } else {
                            g.score
                        },
                        max_score: g.max_score,
                    })
                    .collect();
                let computed_max: Decimal = components.iter().map(|c| c.max_score).sum();
                let mut breakdown = PeriodComponentScores {
                    components,
                    total: Decimal::ZERO,
                    total_max: scheme_max.unwrap_or_else(|| {
                        if computed_max > Decimal::ZERO {
                            computed_max
                        } else {
                            Decimal::from(100)
                        }
                    }),
                };
                breakdown.compute_total();
                monthly_results.push(PeriodAssessmentResult {
                    period_id: cp.id,
                    period_code: cp.code.clone().unwrap_or_default(),
                    period_name: cp.name.clone(),
                    period_name_ar: cp.name_ar.clone(),
                    breakdown,
                });
            }
        }

        let term_level_grades: Vec<&Grade> = student_grades
            .iter()
            .filter(|g| g.period_id == period_id)
            .collect();
        if let Some(term_exam_grade) = select_marked_final_exam_grade(&term_level_grades)? {
            if term_final_exam.is_some() {
                return Err(DomainError::BusinessRule(
                    "Conflicting final examination grades exist on both the term period and its examination sub-period"
                        .into(),
                ));
            }
            term_final_exam = Some(term_exam_grade.score);
            term_final_exam_max = Some(term_exam_grade.max_score);
            exam_entry_status = Some(term_exam_grade.entry_status());
        }

        if strategy != TermAggregationStrategy::SubPeriodsAverage {
            let mut combined_direct = term_level_grades;
            combined_direct.extend(direct_exam_period_grades);
            let has_explicit_coursework_override = monthly_results.is_empty()
                || combined_direct.iter().any(|g| {
                    !is_final_exam_grade(g)
                        && !is_resit_component_grade(g)
                        && matches!(
                            g.component_type,
                            Some(AssessmentComponentKind::Coursework) | None
                        )
                });
            if has_explicit_coursework_override
                && let Some(direct_par) = collect_direct_term_coursework(
                    &combined_direct,
                    period_id,
                    period_name,
                    None,
                    scheme_max,
                )
            {
                // DirectComponents always uses direct term coursework; Hybrid uses an explicit
                // term-level coursework entry as an override/adjustment over monthly sub-periods.
                monthly_results = vec![direct_par];
            }
        }
    } else {
        let term_grades: Vec<&Grade> = student_grades
            .iter()
            .filter(|g| g.period_id == period_id)
            .collect();
        if let Some(exam_grade) = select_marked_final_exam_grade(&term_grades)? {
            term_final_exam = Some(exam_grade.score);
            term_final_exam_max = Some(exam_grade.max_score);
            exam_entry_status = Some(exam_grade.entry_status());
        }
        if let Some(direct_par) =
            collect_direct_term_coursework(&term_grades, period_id, period_name, None, scheme_max)
        {
            monthly_results.push(direct_par);
        }
    }

    Ok((
        monthly_results,
        term_final_exam,
        term_final_exam_max,
        exam_entry_status,
    ))
}

fn select_final_exam_grade<'a>(grades: &[&'a Grade]) -> Result<Option<&'a Grade>, DomainError> {
    select_final_exam_grade_inner(grades, true)
}

fn select_marked_final_exam_grade<'a>(
    grades: &[&'a Grade],
) -> Result<Option<&'a Grade>, DomainError> {
    select_final_exam_grade_inner(grades, false)
}

fn select_final_exam_grade_inner<'a>(
    grades: &[&'a Grade],
    allow_single_unmarked: bool,
) -> Result<Option<&'a Grade>, DomainError> {
    let non_resit: Vec<&'a Grade> = grades
        .iter()
        .copied()
        .filter(|grade| !is_resit_component_grade(grade))
        .collect();
    let final_grades = non_resit
        .iter()
        .copied()
        .filter(|grade| is_final_exam_grade(grade))
        .collect::<Vec<_>>();
    match final_grades.as_slice() {
        [grade] => Ok(Some(*grade)),
        [] if !allow_single_unmarked || non_resit.is_empty() => Ok(None),
        [] if non_resit.len() == 1 => Ok(Some(non_resit[0])),
        _ => Err(DomainError::BusinessRule(
            "Multiple examination grades require an explicit aggregation rule".into(),
        )),
    }
}

fn grade_entry_flag_error(
    score: Decimal,
    is_absent: bool,
    is_excused: bool,
    is_exempt: bool,
    is_deprived: bool,
) -> Option<&'static str> {
    let status_count = [is_absent, is_excused, is_exempt, is_deprived]
        .into_iter()
        .filter(|flag| *flag)
        .count();
    if status_count > 1 {
        Some("A grade cannot have more than one exceptional entry status")
    } else if (is_absent || is_deprived) && score != Decimal::ZERO {
        Some("Absent or deprived grades must have a score of zero")
    } else {
        None
    }
}

fn normalize_grade_component_key(
    component_code: Option<&str>,
    component_id: Option<Uuid>,
) -> Option<String> {
    component_code
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(|code| code.to_lowercase())
        .or_else(|| component_id.map(|id| id.to_string()))
}

fn resolve_grade_max_score(
    configured_max_score: Option<Decimal>,
    requested_max_score: Option<Decimal>,
) -> Result<Decimal, DomainError> {
    if let Some(configured_max_score) = configured_max_score {
        if requested_max_score.is_some_and(|requested| requested != configured_max_score) {
            return Err(DomainError::Validation(
                "Grade maximum score must match the assessment scheme component".into(),
            ));
        }
        return Ok(configured_max_score);
    }

    Ok(requested_max_score.unwrap_or_else(|| Decimal::from(100)))
}

pub struct BatchAttendanceItem {
    pub student_id: Uuid,
    pub status: String,
    pub notes: Option<String>,
    pub section_subject_id: Option<Uuid>,
    pub scheduled_lesson_id: Option<Uuid>,
}

fn teacher_is_assigned_to_lesson(
    employee_id: Uuid,
    lesson: &orbis_domain::entities::scheduled_lesson::ScheduledLesson,
    section_subject: &orbis_domain::entities::section_subject::SectionSubject,
) -> bool {
    if let Some(teacher_id) = lesson.teacher_id {
        return teacher_id == employee_id;
    }

    [
        section_subject.instructor_id,
        section_subject.assistant_instructor_id,
        section_subject.substitute_instructor_id,
    ]
    .contains(&Some(employee_id))
}

fn subject_sort_key(
    subject: Option<&orbis_domain::entities::subject::Subject>,
) -> (i32, String, String) {
    match subject {
        Some(s) => (
            s.sort_order.unwrap_or(i32::MAX),
            s.name.to_lowercase(),
            s.code.to_lowercase(),
        ),
        None => (i32::MAX, String::new(), String::new()),
    }
}

fn sort_section_subjects_by_catalog(
    section_subjects: &mut [orbis_domain::entities::section_subject::SectionSubject],
    subjects_by_id: &HashMap<Uuid, orbis_domain::entities::subject::Subject>,
) {
    section_subjects.sort_by(|left, right| {
        subject_sort_key(subjects_by_id.get(&left.subject_id))
            .cmp(&subject_sort_key(subjects_by_id.get(&right.subject_id)))
            .then_with(|| left.created_at.cmp(&right.created_at))
    });
}

fn select_period_offerings(
    mut offerings: Vec<SectionSubject>,
    org_id: Uuid,
    period_lineage: &[Uuid],
) -> Vec<SectionSubject> {
    offerings.retain(|offering| {
        offering.org_id == org_id && period_lineage.contains(&offering.period_id)
    });
    offerings.sort_by_key(|offering| {
        (
            period_lineage
                .iter()
                .position(|period_id| *period_id == offering.period_id)
                .unwrap_or(usize::MAX),
            offering.subject_id,
        )
    });
    let mut seen_subjects = HashSet::new();
    offerings.retain(|offering| seen_subjects.insert(offering.subject_id));
    offerings
}

async fn authorize_grade_access(
    permission_checker: &dyn PermissionCheckerPort,
    ctx: &RequestContext,
    org_id: Uuid,
    permission: Permission,
) -> Result<(), DomainError> {
    permission_checker.check(ctx, permission).await?;
    if ctx.tenant_id != org_id {
        return Err(DomainError::Unauthorized("Organization mismatch".into()));
    }
    Ok(())
}

pub struct AssessmentService {
    pub scheme_repo: Arc<dyn AssessmentSchemeRepository>,
    pub grade_repo: Arc<dyn GradeRepository>,
    pub attendance_repo: Arc<dyn AttendanceRepository>,
    pub behavior_repo: Arc<dyn BehaviorRecordRepository>,
    pub gpa_repo: Arc<dyn GpaRecordRepository>,
    pub section_subject_repo: Arc<dyn SectionSubjectRepository>,
    pub subject_repo: Arc<dyn SubjectRepository>,
    pub period_repo: Option<Arc<dyn AcademicPeriodRepository>>,
    pub section_repo: Option<Arc<dyn SectionRepository>>,
    pub employee_repo: Option<Arc<dyn EmployeeRepository>>,
    pub scheduled_lesson_repo: Option<Arc<dyn ScheduledLessonRepository>>,
    pub student_repo: Option<Arc<dyn StudentRepository>>,
    pub year_repo: Option<Arc<dyn AcademicCalendarRepository>>,
    pub enrollment_repo: Option<Arc<dyn EnrollmentRepository>>,
    pub settings_repo: Option<Arc<dyn SettingsRepository>>,
    pub org_repo: Option<Arc<dyn OrganizationRepository>>,
    pub override_repo: Option<Arc<dyn OverrideRequestRepository>>,
    pub result_snapshot_repo: Option<Arc<dyn ResultSnapshotRepository>>,
    pub grade_import_repo: Option<Arc<dyn GradeImportRepository>>,
    pub exam_schedule_repo: Option<Arc<dyn ExamScheduleRepository>>,
    pub exam_session_repo: Option<Arc<dyn ExamSessionRepository>>,
    pub secret_number_repo: Option<Arc<dyn SecretNumberRepository>>,
    pub lesson_substitution_repo: Option<Arc<dyn LessonSubstitutionRepository>>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
}

impl AssessmentService {
    async fn is_grade_edit_allowed_after_close(&self, org_id: Uuid) -> bool {
        let Some(sr) = &self.settings_repo else {
            return false;
        };
        sr.get_settings(org_id)
            .await
            .map(|s| s.academic.allow_grade_edit_after_close)
            .unwrap_or(false)
    }

    async fn resolve_student_sort(&self, org_id: Uuid) -> StudentSortSettings {
        let Some(sr) = &self.settings_repo else {
            return StudentSortSettings::default();
        };
        sr.get_settings(org_id)
            .await
            .map(|s| s.student_sort)
            .unwrap_or_default()
    }

    async fn has_active_grade_override(
        &self,
        org_id: Uuid,
        period_id: Uuid,
        section_subject_id: Uuid,
    ) -> Result<bool, DomainError> {
        let Some(repo) = &self.override_repo else {
            return Ok(false);
        };
        let Some(req) = repo
            .find_active_override(
                org_id,
                "grade_change",
                "section_subject",
                section_subject_id,
            )
            .await?
        else {
            return Ok(false);
        };
        if !req.is_active() {
            return Ok(false);
        }
        let matches_period = req
            .metadata
            .get("period_id")
            .and_then(|v| v.as_str())
            .map(|pid| pid == period_id.to_string())
            .unwrap_or(true);
        Ok(matches_period)
    }

    async fn section_student_ids(
        &self,
        org_id: Uuid,
        section_id: Uuid,
    ) -> Result<Option<HashSet<Uuid>>, DomainError> {
        let Some(enrollment_repo) = &self.enrollment_repo else {
            return Ok(None);
        };
        let enrollments = enrollment_repo.find_by_section(section_id).await?;
        let ids = enrollments
            .into_iter()
            .filter(|e| e.org_id == org_id)
            .map(|e| e.student_id)
            .collect();
        Ok(Some(ids))
    }

    async fn validate_grade_period_or_override(
        &self,
        periods: &HashMap<Uuid, AcademicPeriod>,
        org_id: Uuid,
        grade_period_id: Uuid,
        offering: &SectionSubject,
        allow_after_close: bool,
    ) -> Result<(), DomainError> {
        if let Some(snapshot_repo) = &self.result_snapshot_repo {
            let is_locked = match self
                .section_student_ids(org_id, offering.section_id)
                .await?
            {
                Some(learners) => {
                    let learner_vec: Vec<Uuid> = learners.into_iter().collect();
                    snapshot_repo
                        .has_locked_snapshot_for_period_and_learners(
                            org_id,
                            grade_period_id,
                            &learner_vec,
                        )
                        .await?
                }
                None => {
                    snapshot_repo
                        .has_locked_snapshot_for_period(org_id, grade_period_id)
                        .await?
                }
            };
            if is_locked
                && !self
                    .has_active_grade_override(org_id, grade_period_id, offering.id)
                    .await?
            {
                return Err(DomainError::PeriodOverrideRequired(vec![
                    PeriodOverrideTarget::grade(grade_period_id, offering.id),
                ]));
            }
        }
        match validate_grade_period(periods, org_id, grade_period_id, offering) {
            Ok(()) => Ok(()),
            Err(DomainError::PeriodOverrideRequired(targets)) => {
                if allow_after_close
                    || self
                        .has_active_grade_override(org_id, grade_period_id, offering.id)
                        .await?
                {
                    Ok(())
                } else {
                    Err(DomainError::PeriodOverrideRequired(targets))
                }
            }
            Err(other) => Err(other),
        }
    }
    async fn grade_period_error(
        &self,
        ctx: &RequestContext,
        error: DomainError,
    ) -> Result<DomainError, DomainError> {
        if let Some(targets) = error.period_override_targets() {
            let allowed = if let Some(user) = ctx.user_id() {
                let has_workflow = self
                    .permission_checker
                    .has_permission(user, ctx.tenant_id, Permission::WorkflowWrite.as_str())
                    .await?;
                if has_workflow {
                    true
                } else if !targets.is_empty()
                    && targets
                        .iter()
                        .all(|target| target.override_type == "grade_change")
                {
                    self.permission_checker
                        .has_permission(user, ctx.tenant_id, Permission::GradeWrite.as_str())
                        .await?
                } else {
                    false
                }
            } else {
                false
            };
            if !allowed {
                return Ok(DomainError::BusinessRule(
                    "Grade entry is closed or locked for this academic period".into(),
                ));
            }
        }
        Ok(error)
    }
    pub fn new(
        scheme_repo: Arc<dyn AssessmentSchemeRepository>,
        grade_repo: Arc<dyn GradeRepository>,
        attendance_repo: Arc<dyn AttendanceRepository>,
        behavior_repo: Arc<dyn BehaviorRecordRepository>,
        gpa_repo: Arc<dyn GpaRecordRepository>,
        section_subject_repo: Arc<dyn SectionSubjectRepository>,
        subject_repo: Arc<dyn SubjectRepository>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            scheme_repo,
            grade_repo,
            attendance_repo,
            behavior_repo,
            gpa_repo,
            section_subject_repo,
            subject_repo,
            period_repo: None,
            section_repo: None,
            employee_repo: None,
            scheduled_lesson_repo: None,
            student_repo: None,
            year_repo: None,
            enrollment_repo: None,
            settings_repo: None,
            org_repo: None,
            override_repo: None,
            result_snapshot_repo: None,
            grade_import_repo: None,
            exam_schedule_repo: None,
            exam_session_repo: None,
            secret_number_repo: None,
            lesson_substitution_repo: None,
            permission_checker,
        }
    }

    pub fn with_lesson_substitution_repo(
        mut self,
        lesson_substitution_repo: Arc<dyn LessonSubstitutionRepository>,
    ) -> Self {
        self.lesson_substitution_repo = Some(lesson_substitution_repo);
        self
    }

    pub fn with_override_repo(mut self, override_repo: Arc<dyn OverrideRequestRepository>) -> Self {
        self.override_repo = Some(override_repo);
        self
    }

    pub fn with_org_repo(mut self, org_repo: Arc<dyn OrganizationRepository>) -> Self {
        self.org_repo = Some(org_repo);
        self
    }

    pub fn with_result_snapshot_repo(
        mut self,
        result_snapshot_repo: Arc<dyn ResultSnapshotRepository>,
    ) -> Self {
        self.result_snapshot_repo = Some(result_snapshot_repo);
        self
    }

    pub fn with_grade_import_repo(
        mut self,
        grade_import_repo: Arc<dyn GradeImportRepository>,
    ) -> Self {
        self.grade_import_repo = Some(grade_import_repo);
        self
    }

    pub fn with_secret_grade_repositories(
        mut self,
        exam_schedule_repo: Arc<dyn ExamScheduleRepository>,
        exam_session_repo: Arc<dyn ExamSessionRepository>,
        secret_number_repo: Arc<dyn SecretNumberRepository>,
    ) -> Self {
        self.exam_schedule_repo = Some(exam_schedule_repo);
        self.exam_session_repo = Some(exam_session_repo);
        self.secret_number_repo = Some(secret_number_repo);
        self
    }

    async fn validate_secret_import_targets(
        &self,
        org_id: Uuid,
        job: &GradeImportJob,
        rows: &[GradeImportRow],
    ) -> Result<(), DomainError> {
        let schedule_id = job.secret_schedule_id.ok_or_else(|| {
            DomainError::Validation("Secret-grade import has no exam schedule".into())
        })?;
        let schedule_repo = self.exam_schedule_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Exam schedule validation is not configured".into())
        })?;
        let session_repo = self.exam_session_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Exam session validation is not configured".into())
        })?;
        let secret_repo = self.secret_number_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Secret-number validation is not configured".into())
        })?;
        let schedule: ExamSchedule =
            schedule_repo
                .find_by_id(schedule_id)
                .await?
                .ok_or_else(|| {
                    DomainError::Conflict("Exam schedule was removed after preview".into())
                })?;
        let session: ExamSession = session_repo
            .find_by_id(schedule.exam_session_id)
            .await?
            .filter(|session| session.org_id == org_id)
            .ok_or_else(|| {
                DomainError::Conflict("Exam session changed or is outside this organization".into())
            })?;
        if schedule.section_subject_id != Some(job.section_subject_id)
            || session.period_id != job.period_id
        {
            return Err(DomainError::Conflict(
                "Exam schedule context changed after secret grades were staged".into(),
            ));
        }

        let secret_numbers = rows
            .iter()
            .map(|row| row.student_number.clone())
            .collect::<Vec<_>>();
        let current_assignments = secret_repo
            .find_by_session_and_secret_numbers(schedule.exam_session_id, &secret_numbers)
            .await?;
        let mut current_students = HashMap::with_capacity(current_assignments.len());
        for assignment in current_assignments {
            if current_students
                .insert(
                    assignment.secret_number.trim().to_owned(),
                    assignment.student_id,
                )
                .is_some()
            {
                return Err(DomainError::Conflict(
                    "Secret-number assignments are ambiguous; resolve them before committing"
                        .into(),
                ));
            }
        }
        for row in rows {
            if current_students.get(row.student_number.trim()).copied() != row.student_id {
                return Err(DomainError::Conflict(format!(
                    "Secret-number assignment changed after preview (row {})",
                    row.row_number
                )));
            }
        }
        Ok(())
    }

    /// Builder method to supply additional repositories needed for calculated results & report cards
    pub fn with_academic_repos(
        mut self,
        period_repo: Option<Arc<dyn AcademicPeriodRepository>>,
        section_repo: Option<Arc<dyn SectionRepository>>,
        student_repo: Option<Arc<dyn StudentRepository>>,
        year_repo: Option<Arc<dyn AcademicCalendarRepository>>,
        enrollment_repo: Option<Arc<dyn EnrollmentRepository>>,
        settings_repo: Option<Arc<dyn SettingsRepository>>,
    ) -> Self {
        self.period_repo = period_repo;
        self.section_repo = section_repo;
        self.student_repo = student_repo;
        self.year_repo = year_repo;
        self.enrollment_repo = enrollment_repo;
        self.settings_repo = settings_repo;
        self
    }

    pub fn with_attendance_scope_repos(
        mut self,
        employee_repo: Arc<dyn EmployeeRepository>,
        scheduled_lesson_repo: Arc<dyn ScheduledLessonRepository>,
    ) -> Self {
        self.employee_repo = Some(employee_repo);
        self.scheduled_lesson_repo = Some(scheduled_lesson_repo);
        self
    }

    /// Helper to resolve the authoritative AcademicPolicy from the organization's Entity Profile.
    async fn resolve_institution_type(
        &self,
        org_id: Uuid,
        configured_profile: Option<&orbis_domain::entities::entity_profile::EntityProfile>,
    ) -> Result<String, DomainError> {
        if let Some(profile) = configured_profile {
            return Ok(profile.institution_type.clone());
        }
        let Some(org_repo) = &self.org_repo else {
            return Ok("general".to_owned());
        };
        let organization = org_repo
            .find_by_id(org_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        Ok(organization
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("institution_type"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or(&organization.institution_type)
            .to_owned())
    }

    async fn resolve_policy(
        &self,
        org_id: Uuid,
        policy: Option<AcademicPolicy>,
    ) -> Result<AcademicPolicy, DomainError> {
        if let Some(p) = policy {
            Ok(p)
        } else if let Some(sr) = &self.settings_repo {
            let settings = sr.get_settings(org_id).await?;
            let institution_type = self
                .resolve_institution_type(org_id, settings.entity_profile.as_ref())
                .await?;
            Ok(settings.resolved_academic_policy(org_id, &institution_type))
        } else {
            Err(DomainError::Validation(
                "Organization academic policy settings are unavailable".into(),
            ))
        }
    }

    async fn resolve_policy_for_section(
        &self,
        org_id: Uuid,
        policy: Option<AcademicPolicy>,
        section_id: Option<Uuid>,
    ) -> Result<AcademicPolicy, DomainError> {
        let policy = self.resolve_policy(org_id, policy).await?;
        self.scope_policy_to_section(org_id, policy, section_id)
            .await
    }

    async fn scope_policy_to_section(
        &self,
        org_id: Uuid,
        policy: AcademicPolicy,
        section_id: Option<Uuid>,
    ) -> Result<AcademicPolicy, DomainError> {
        if !policy.has_org_unit_overrides() {
            return Ok(policy);
        }
        let section_id = section_id.ok_or_else(|| {
            DomainError::Validation(
                "A section is required to resolve stage-scoped academic policy overrides".into(),
            )
        })?;
        let section_repo = self.section_repo.as_ref().ok_or_else(|| {
            DomainError::Internal(
                "Section repository is required to resolve stage-scoped academic policy".into(),
            )
        })?;
        let section = section_repo
            .find_by_id(section_id)
            .await?
            .filter(|section| section.org_id == org_id)
            .ok_or_else(|| DomainError::NotFound("Section not found".into()))?;

        Ok(policy.for_org_unit(section.org_unit_id))
    }

    async fn load_grade_period_chain(
        &self,
        period_id: Uuid,
        periods: &mut HashMap<Uuid, AcademicPeriod>,
    ) -> Result<(), DomainError> {
        let Some(repo) = &self.period_repo else {
            return Ok(());
        };
        let mut next = Some(period_id);
        let mut seen = HashSet::new();
        while let Some(id) = next {
            if !seen.insert(id) {
                return Err(DomainError::Validation(
                    "Invalid academic period hierarchy".into(),
                ));
            }
            if let Some(period) = periods.get(&id) {
                next = period.parent_id;
            } else {
                let period = repo
                    .find_by_id(id)
                    .await?
                    .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?;
                next = period.parent_id;
                periods.insert(id, period);
            }
        }
        Ok(())
    }

    /// Record or update a student grade
    async fn validate_grade_context(
        &self,
        org_id: Uuid,
        period_id: Uuid,
        student_id: Uuid,
        section_subject_id: Uuid,
        component_code: Option<&str>,
        component_id: Option<Uuid>,
        enrollment_id: Option<Uuid>,
    ) -> Result<ValidatedGradeContext, DomainError> {
        let mut periods = HashMap::new();
        self.load_grade_period_chain(period_id, &mut periods)
            .await?;

        if let Some(student_repo) = &self.student_repo {
            let student = student_repo
                .find_by_id(student_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
            if student.org_id != org_id {
                return Err(DomainError::Unauthorized(
                    "Student belongs to another organization".into(),
                ));
            }
        }

        let section_subject = self
            .section_subject_repo
            .find_by_id(section_subject_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Section subject not found".into()))?;
        let allow_after_close = self.is_grade_edit_allowed_after_close(org_id).await;
        self.validate_grade_period_or_override(
            &periods,
            org_id,
            period_id,
            &section_subject,
            allow_after_close,
        )
        .await?;

        let org_schemes = self.scheme_repo.find_by_org(org_id).await?;
        let section_scheme_id = if let Some(section_repo) = &self.section_repo {
            section_repo
                .find_by_id(section_subject.section_id)
                .await?
                .and_then(|s| s.assessment_scheme_id)
        } else {
            None
        };
        let subject_scheme_id = self
            .subject_repo
            .find_by_id(section_subject.subject_id)
            .await?
            .and_then(|s| s.default_scheme_id);
        let effective_offering_scheme_id = section_subject
            .scheme_id
            .or(section_scheme_id)
            .or(subject_scheme_id);
        let grade_period = periods.get(&period_id);
        let scheme =
            resolve_scheme_for_period(grade_period, effective_offering_scheme_id, &org_schemes)
                .cloned();
        let (resolved_component_code, component_max_score, component_type) =
            resolve_grade_component(
                org_id,
                scheme.as_ref(),
                effective_offering_scheme_id.is_some()
                    || grade_period
                        .and_then(|p| p.assessment_scheme_id())
                        .is_some(),
                component_code,
                component_id,
            )?;

        if let Some(enrollment_repo) = &self.enrollment_repo {
            let enrollment = if let Some(enrollment_id) = enrollment_id {
                enrollment_repo
                    .find_by_id(enrollment_id)
                    .await?
                    .ok_or_else(|| DomainError::NotFound("Enrollment not found".into()))?
            } else {
                let candidates = enrollment_repo
                    .find_by_org_students_and_periods(
                        org_id,
                        &[student_id],
                        &[section_subject.period_id],
                    )
                    .await?
                    .into_iter()
                    .collect::<Vec<_>>();
                resolve_enrollment_for_offering(candidates.iter(), &section_subject)?.clone()
            };

            if enrollment.org_id != org_id
                || enrollment.student_id != student_id
                || enrollment.period_id != section_subject.period_id
                || enrollment.section_id != Some(section_subject.section_id)
            {
                return Err(DomainError::Unauthorized(
                    "Enrollment does not match the student, period, and section".into(),
                ));
            }
            return Ok(ValidatedGradeContext {
                enrollment_id: enrollment.id,
                component_code: resolved_component_code,
                component_max_score,
                component_type,
            });
        }

        Ok(ValidatedGradeContext {
            enrollment_id: Uuid::nil(),
            component_code: resolved_component_code,
            component_max_score,
            component_type,
        })
    }

    pub async fn record_grade(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        period_id: Uuid,
        student_id: Uuid,
        enrollment_id: Option<Uuid>,
        section_subject_id: Uuid,
        component_code: Option<String>,
        component_id: Option<Uuid>,
        score: Decimal,
        max_score: Option<Decimal>,
        is_excused: bool,
        is_exempt: bool,
        is_absent: bool,
        is_deprived: bool,
        change_reason: Option<String>,
        notes: Option<String>,
        is_final: bool,
    ) -> Result<Grade, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeWrite,
        )
        .await?;

        let context = match self
            .validate_grade_context(
                org_id,
                period_id,
                student_id,
                section_subject_id,
                component_code.as_deref(),
                component_id,
                enrollment_id,
            )
            .await
        {
            Ok(context) => context,
            Err(error) => return Err(self.grade_period_error(ctx, error).await?),
        };
        let max_score = resolve_grade_max_score(context.component_max_score, max_score)?;
        if score < Decimal::ZERO || score > max_score {
            return Err(DomainError::Validation(format!(
                "Score {} is outside allowable range [0, {}]",
                score, max_score
            )));
        }
        if let Some(error) =
            grade_entry_flag_error(score, is_absent, is_excused, is_exempt, is_deprived)
        {
            return Err(DomainError::Validation(error.into()));
        }

        let now = Utc::now();
        let existing = self
            .grade_repo
            .find_by_natural_key(
                org_id,
                student_id,
                period_id,
                section_subject_id,
                context.component_code.as_deref(),
                component_id,
            )
            .await?;
        let grade_id = existing
            .as_ref()
            .map(|grade| grade.id)
            .unwrap_or_else(Uuid::new_v4);

        let grade = Grade {
            id: grade_id,
            org_id,
            period_id,
            student_id,
            enrollment_id: Some(enrollment_id.unwrap_or(context.enrollment_id))
                .filter(|id| *id != Uuid::nil()),
            section_subject_id,
            component_code: context.component_code,
            component_type: context.component_type,
            component_id,
            score,
            max_score,
            weight: None,
            letter_grade: None,
            is_final,
            is_excused,
            is_exempt,
            is_absent,
            is_deprived,
            change_reason,
            recorded_by: existing
                .as_ref()
                .and_then(|grade| grade.recorded_by)
                .or_else(|| ctx.user_id()),
            updated_by: existing.as_ref().and_then(|_| ctx.user_id()),
            notes,
            exam_session_id: existing.as_ref().and_then(|g| g.exam_session_id),
            exam_schedule_id: existing.as_ref().and_then(|g| g.exam_schedule_id),
            secret_number_id: existing.as_ref().and_then(|g| g.secret_number_id),
            created_at: existing
                .as_ref()
                .map(|grade| grade.created_at)
                .unwrap_or(now),
            updated_at: now,
        };

        let grade = self.grade_repo.save(&grade, ctx).await?;

        Ok(grade)
    }

    /// Batch record or update student grades
    pub async fn stage_grade_import(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        period_id: Uuid,
        section_subject_id: Uuid,
        component_code: Option<String>,
        component_id: Option<Uuid>,
        is_final: bool,
        input_rows: Vec<GradeImportInputRow>,
        source_file_name: Option<String>,
        source_file_sha256: Option<String>,
    ) -> Result<(GradeImportJob, Vec<GradeImportRow>), DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeWrite,
        )
        .await?;
        if input_rows.is_empty() || input_rows.len() > 5000 {
            return Err(DomainError::Validation(
                "Grade import must contain between 1 and 5000 data rows".into(),
            ));
        }
        let component_code = component_code
            .map(|code| code.trim().to_owned())
            .filter(|code| !code.is_empty());
        if component_code.is_none() && component_id.is_none() {
            return Err(DomainError::Validation(
                "A component code or component id is required".into(),
            ));
        }
        let student_repo = self.student_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Student repository is required for grade imports".into())
        })?;
        let import_repo = self.grade_import_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Grade import storage is not configured".into())
        })?;
        let offering = self
            .section_subject_repo
            .find_by_id(section_subject_id)
            .await?
            .filter(|offering| offering.org_id == org_id)
            .ok_or_else(|| DomainError::NotFound("Section subject not found".into()))?;

        let numbers: Vec<String> = input_rows
            .iter()
            .map(|row| row.student_number.trim().to_owned())
            .filter(|number| !number.is_empty())
            .collect();
        let students = student_repo
            .find_by_student_numbers(org_id, &numbers)
            .await?;
        let mut students_by_number: HashMap<String, Vec<Uuid>> = HashMap::new();
        for student in students {
            students_by_number
                .entry(student.student_number.trim().to_lowercase())
                .or_default()
                .push(student.id);
        }

        let mut counts: HashMap<String, usize> = HashMap::new();
        for row in &input_rows {
            let number = row.student_number.trim();
            if !number.is_empty() {
                *counts.entry(number.to_lowercase()).or_default() += 1;
            }
        }
        let mut rows = Vec::with_capacity(input_rows.len());
        for (index, input) in input_rows.into_iter().enumerate() {
            let student_number = input.student_number.trim().to_owned();
            let number_key = student_number.to_lowercase();
            let matches = students_by_number
                .get(&number_key)
                .cloned()
                .unwrap_or_default();
            let mut errors = input.input_errors.clone();
            if student_number.is_empty() {
                errors.push(
                    "Student number is required; names are not accepted as identifiers".into(),
                );
            } else if counts.get(&number_key).copied().unwrap_or_default() > 1 {
                errors.push("Student number occurs more than once in this import".into());
            }
            let student_id = match matches.as_slice() {
                [id] => Some(*id),
                [] if !student_number.is_empty() => {
                    errors.push("Student number was not found in this organization".into());
                    None
                }
                [] => None,
                _ => {
                    errors.push("Student number is ambiguous in this organization".into());
                    None
                }
            };
            if input.score < Decimal::ZERO {
                errors.push("Score cannot be negative".into());
            }
            if input.max_score.is_some_and(|max| max <= Decimal::ZERO) {
                errors.push("Maximum score must be greater than zero".into());
            }
            if input.max_score.is_some_and(|max| input.score > max) {
                errors.push("Score exceeds the supplied maximum score".into());
            }
            if let Some(error) = grade_entry_flag_error(
                input.score,
                input.is_absent,
                input.is_excused,
                input.is_exempt,
                input.is_deprived,
            ) {
                errors.push(error.into());
            }
            rows.push(GradeImportRow {
                id: Uuid::new_v4(),
                job_id: Uuid::nil(),
                row_number: (index + 1) as u32,
                student_number,
                student_id,
                enrollment_id: None,
                score: input.score,
                max_score: input.max_score,
                is_absent: input.is_absent,
                is_excused: input.is_excused,
                is_exempt: input.is_exempt,
                is_deprived: input.is_deprived,
                notes: input.notes,
                errors,
                grade_id: None,
            });
        }
        if let Some(enrollment_repo) = &self.enrollment_repo {
            let student_ids = rows
                .iter()
                .filter(|row| row.errors.is_empty())
                .filter_map(|row| row.student_id)
                .collect::<HashSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            let enrollments = enrollment_repo
                .find_by_org_students_and_periods(org_id, &student_ids, &[offering.period_id])
                .await?;
            let mut by_student = HashMap::<Uuid, Vec<Enrollment>>::new();
            for enrollment in enrollments {
                by_student
                    .entry(enrollment.student_id)
                    .or_default()
                    .push(enrollment);
            }
            for row in rows.iter_mut().filter(|row| row.errors.is_empty()) {
                let candidates = by_student
                    .get(&row.student_id.unwrap_or_default())
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                match resolve_enrollment_for_offering(candidates.iter(), &offering) {
                    Ok(enrollment) => row.enrollment_id = Some(enrollment.id),
                    Err(error) => row.errors.push(error.to_string()),
                }
            }
        }
        let valid_count = rows.iter().filter(|row| row.errors.is_empty()).count();
        let now = Utc::now();
        let job_id = Uuid::new_v4();
        for row in &mut rows {
            row.job_id = job_id;
        }
        let job = GradeImportJob {
            id: job_id,
            org_id,
            period_id,
            section_subject_id,
            component_code,
            component_id,
            is_final,
            is_secret_marking: false,
            secret_schedule_id: None,
            status: GradeImportStatus::Staged,
            row_count: rows.len(),
            valid_count,
            rejected_count: rows.len() - valid_count,
            commit_error: None,
            source_file_name,
            source_file_sha256,
            approved_by: None,
            approved_at: None,
            created_by: ctx.user_id(),
            created_at: now,
            committed_at: None,
        };
        import_repo.create(&job, &rows).await?;
        Ok((job, rows))
    }

    pub async fn stage_secret_grade_import(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        schedule_id: Uuid,
        period_id: Uuid,
        section_subject_id: Uuid,
        resolved_students: Vec<Result<Uuid, String>>,
        component_code: Option<String>,
        component_id: Option<Uuid>,
        input_rows: Vec<GradeImportInputRow>,
        source_file_name: Option<String>,
        source_file_sha256: Option<String>,
    ) -> Result<(GradeImportJob, Vec<GradeImportRow>), DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeWrite,
        )
        .await?;
        if input_rows.is_empty()
            || input_rows.len() > 5000
            || input_rows.len() != resolved_students.len()
        {
            return Err(DomainError::Validation(
                "Secret grade import must contain 1–5000 rows matched to the exam schedule".into(),
            ));
        }
        let component_code = component_code
            .map(|code| code.trim().to_owned())
            .filter(|code| !code.is_empty());
        if component_code.is_none() && component_id.is_none() {
            return Err(DomainError::Validation(
                "A component code or component id is required".into(),
            ));
        }
        let import_repo = self.grade_import_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Grade import storage is not configured".into())
        })?;
        let mut counts = HashMap::<String, usize>::new();
        let mut candidate_counts = HashMap::<Uuid, usize>::new();
        for student_id in resolved_students
            .iter()
            .filter_map(|target| target.as_ref().ok())
        {
            *candidate_counts.entry(*student_id).or_default() += 1;
        }
        for row in &input_rows {
            let identifier = row.student_number.trim().to_lowercase();
            if !identifier.is_empty() {
                *counts.entry(identifier).or_default() += 1;
            }
        }
        let mut rows = Vec::with_capacity(input_rows.len());
        for (index, (input, resolved_student)) in
            input_rows.into_iter().zip(resolved_students).enumerate()
        {
            let secret_number = input.student_number.trim().to_owned();
            let mut errors = input.input_errors.clone();
            let student_id = match resolved_student {
                Ok(student_id) => Some(student_id),
                Err(error) => {
                    errors.push(error);
                    None
                }
            };
            if student_id
                .is_some_and(|id| candidate_counts.get(&id).copied().unwrap_or_default() > 1)
            {
                errors.push("More than one secret number resolves to the same candidate".into());
            }
            if secret_number.is_empty() {
                errors.push("Secret number is required".into());
            } else if counts
                .get(&secret_number.to_lowercase())
                .copied()
                .unwrap_or_default()
                > 1
            {
                errors.push("Secret number occurs more than once in this import".into());
            }
            if input.score < Decimal::ZERO {
                errors.push("Score cannot be negative".into());
            }
            if input.max_score.is_some_and(|max| max <= Decimal::ZERO) {
                errors.push("Maximum score must be greater than zero".into());
            }
            if input.max_score.is_some_and(|max| input.score > max) {
                errors.push("Score exceeds the supplied maximum score".into());
            }
            if let Some(error) = grade_entry_flag_error(
                input.score,
                input.is_absent,
                input.is_excused,
                input.is_exempt,
                input.is_deprived,
            ) {
                errors.push(error.into());
            }
            rows.push(GradeImportRow {
                id: Uuid::new_v4(),
                job_id: Uuid::nil(),
                row_number: (index + 1) as u32,
                student_number: secret_number,
                student_id,
                enrollment_id: None,
                score: input.score,
                max_score: input.max_score,
                is_absent: input.is_absent,
                is_excused: input.is_excused,
                is_exempt: input.is_exempt,
                is_deprived: input.is_deprived,
                notes: input.notes,
                errors,
                grade_id: None,
            });
        }
        let valid_count = rows.iter().filter(|row| row.errors.is_empty()).count();
        let now = Utc::now();
        let job_id = Uuid::new_v4();
        for row in &mut rows {
            row.job_id = job_id;
        }
        let job = GradeImportJob {
            id: job_id,
            org_id,
            period_id,
            section_subject_id,
            component_code,
            component_id,
            is_final: true,
            is_secret_marking: true,
            secret_schedule_id: Some(schedule_id),
            status: GradeImportStatus::Staged,
            row_count: rows.len(),
            valid_count,
            rejected_count: rows.len() - valid_count,
            commit_error: None,
            source_file_name,
            source_file_sha256,
            approved_by: None,
            approved_at: None,
            created_by: ctx.user_id(),
            created_at: now,
            committed_at: None,
        };
        import_repo.create(&job, &rows).await?;
        Ok((job, rows))
    }

    pub async fn approve_secret_grade_import(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        job_id: Uuid,
    ) -> Result<(GradeImportJob, Vec<GradeImportRow>), DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeApprove,
        )
        .await?;
        let approver_id = ctx
            .user_id()
            .ok_or_else(|| DomainError::Unauthorized("Approval requires a user actor".into()))?;
        let repo = self.grade_import_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Grade import storage is not configured".into())
        })?;
        let job = repo
            .find_job(org_id, job_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Grade import job not found".into()))?;
        if !job.is_secret_marking {
            return Err(DomainError::Validation(
                "Only secret-marking imports require this approval step".into(),
            ));
        }
        if job.status != GradeImportStatus::Staged {
            return Err(DomainError::Conflict(
                "Secret-grade job is not awaiting approval".into(),
            ));
        }
        if job.created_by == Some(approver_id) {
            return Err(DomainError::Unauthorized(
                "The user who staged secret grades cannot approve the same job".into(),
            ));
        }
        let rows = repo.find_rows(org_id, job_id).await?;
        if job.rejected_count > 0
            || rows
                .iter()
                .any(|row| !row.errors.is_empty() || row.student_id.is_none())
        {
            return Err(DomainError::Validation(
                "Resolve every invalid secret-grade row before approval".into(),
            ));
        }
        repo.approve_secret_job(org_id, job_id, approver_id).await?;
        let approved_job = repo
            .find_job(org_id, job_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Grade import job not found".into()))?;
        Ok((approved_job, rows))
    }

    pub async fn get_grade_import(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        job_id: Uuid,
    ) -> Result<(GradeImportJob, Vec<GradeImportRow>), DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeWrite,
        )
        .await?;
        let repo = self.grade_import_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Grade import storage is not configured".into())
        })?;
        let job = repo
            .find_job(org_id, job_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Grade import job not found".into()))?;
        let rows = repo.find_rows(org_id, job_id).await?;
        Ok((job, rows))
    }

    pub async fn commit_grade_import(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        job_id: Uuid,
    ) -> Result<(GradeImportJob, Vec<GradeImportRow>), DomainError> {
        let (job, rows) = self.get_grade_import(ctx, org_id, job_id).await?;
        if job.status == GradeImportStatus::Committed {
            return Ok((job, rows));
        }
        let required_status = if job.is_secret_marking {
            GradeImportStatus::Approved
        } else {
            GradeImportStatus::Staged
        };
        if job.status != required_status {
            return Err(DomainError::Conflict(if job.is_secret_marking {
                "Secret-grade job must be approved by a different user before commit".into()
            } else {
                "Grade import job cannot be committed in its current state".into()
            }));
        }
        if job.rejected_count > 0
            || rows
                .iter()
                .any(|row| !row.errors.is_empty() || row.student_id.is_none())
        {
            return Err(DomainError::Validation(
                "Resolve every rejected import row before committing grades".into(),
            ));
        }
        if job.is_secret_marking {
            self.validate_secret_import_targets(org_id, &job, &rows)
                .await?;
        }
        let items = rows
            .iter()
            .map(|row| BatchGradeItem {
                period_id: job.period_id,
                student_id: row.student_id.unwrap_or_default(),
                enrollment_id: row.enrollment_id,
                section_subject_id: job.section_subject_id,
                component_code: job.component_code.clone(),
                component_id: job.component_id,
                score: row.score,
                max_score: row.max_score,
                is_excused: row.is_excused,
                is_exempt: row.is_exempt,
                is_absent: row.is_absent,
                is_deprived: row.is_deprived,
                is_final: job.is_final,
                change_reason: Some(if job.is_secret_marking {
                    format!("Secret grade import {} row {}", job.id, row.row_number)
                } else {
                    format!("Grade import {} row {}", job.id, row.row_number)
                }),
                notes: row.notes.clone(),
            })
            .collect();
        let grades = match self.batch_record_grades(ctx, org_id, items).await {
            Ok(grades) => grades,
            Err(error) => {
                if let Some(repo) = &self.grade_import_repo {
                    let _ = repo
                        .update_status(
                            org_id,
                            job_id,
                            job.status,
                            job.status,
                            Some(error.to_string()),
                            None,
                            &[],
                        )
                        .await;
                }
                return Err(error);
            }
        };
        let grade_ids: Vec<Uuid> = grades.iter().map(|grade| grade.id).collect();
        let repo = self.grade_import_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Grade import storage is not configured".into())
        })?;
        if let Err(error) = repo
            .update_status(
                org_id,
                job_id,
                job.status,
                GradeImportStatus::Committed,
                None,
                Some(Utc::now()),
                &grade_ids,
            )
            .await
        {
            let (current_job, current_rows) = self.get_grade_import(ctx, org_id, job_id).await?;
            if current_job.status == GradeImportStatus::Committed {
                return Ok((current_job, current_rows));
            }
            return Err(error);
        }
        self.get_grade_import(ctx, org_id, job_id).await
    }

    pub async fn batch_record_grades(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        items: Vec<BatchGradeItem>,
    ) -> Result<Vec<Grade>, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeWrite,
        )
        .await?;
        if items.is_empty() || items.len() > 50_000 {
            return Err(DomainError::Validation(
                "Grade batch must contain between 1 and 50000 rows".into(),
            ));
        }
        let now = Utc::now();

        // Preload all unique context entities once to avoid N+1 validation queries.
        let mut period_ids: HashSet<Uuid> = HashSet::new();
        let mut student_ids: HashSet<Uuid> = HashSet::new();
        let mut section_subject_ids: HashSet<Uuid> = HashSet::new();
        let mut enrollment_ids: HashSet<Uuid> = HashSet::new();
        for item in &items {
            period_ids.insert(item.period_id);
            student_ids.insert(item.student_id);
            section_subject_ids.insert(item.section_subject_id);
            if let Some(enrollment_id) = item.enrollment_id {
                enrollment_ids.insert(enrollment_id);
            }
        }

        let mut periods: HashMap<Uuid, AcademicPeriod> = HashMap::new();
        for period_id in period_ids {
            self.load_grade_period_chain(period_id, &mut periods)
                .await?;
        }

        let mut students: HashMap<Uuid, Student> = HashMap::new();
        if let Some(student_repo) = &self.student_repo {
            let requested_ids = student_ids.iter().copied().collect::<Vec<_>>();
            for student in student_repo.find_by_ids(&requested_ids).await? {
                students.insert(student.id, student);
            }
            if requested_ids
                .iter()
                .any(|student_id| !students.contains_key(student_id))
            {
                return Err(DomainError::NotFound("Student not found".into()));
            }
        }

        let mut section_subjects: HashMap<Uuid, SectionSubject> = HashMap::new();
        let mut scheme_ids: HashSet<Uuid> = HashSet::new();
        for section_subject_id in &section_subject_ids {
            let section_subject = self
                .section_subject_repo
                .find_by_id(*section_subject_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Section subject not found".into()))?;
            if let Some(scheme_id) = section_subject.scheme_id {
                scheme_ids.insert(scheme_id);
            }
            section_subjects.insert(*section_subject_id, section_subject);
        }

        let org_schemes = self.scheme_repo.find_by_org(org_id).await?;
        let schemes: HashMap<Uuid, AssessmentScheme> =
            org_schemes.iter().map(|s| (s.id, s.clone())).collect();
        for scheme_id in &scheme_ids {
            if !schemes.contains_key(scheme_id) {
                return Err(DomainError::NotFound("Assessment scheme not found".into()));
            }
        }

        let mut enrollments_by_id: HashMap<Uuid, Enrollment> = HashMap::new();
        let mut enrollments_by_student: HashMap<Uuid, Vec<Enrollment>> = HashMap::new();
        if let Some(enrollment_repo) = &self.enrollment_repo {
            let requested_enrollment_ids = enrollment_ids.iter().copied().collect::<Vec<_>>();
            for enrollment in enrollment_repo
                .find_by_ids(&requested_enrollment_ids)
                .await?
            {
                enrollments_by_id.insert(enrollment.id, enrollment);
            }
            if requested_enrollment_ids
                .iter()
                .any(|id| !enrollments_by_id.contains_key(id))
            {
                return Err(DomainError::NotFound("Enrollment not found".into()));
            }
            let requested_students = student_ids.iter().copied().collect::<Vec<_>>();
            let requested_periods = section_subjects
                .iter()
                .map(|(_, section_subject)| section_subject.period_id)
                .collect::<HashSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            for enrollment in enrollment_repo
                .find_by_org_students_and_periods(org_id, &requested_students, &requested_periods)
                .await?
            {
                enrollments_by_student
                    .entry(enrollment.student_id)
                    .or_default()
                    .push(enrollment);
            }
        }

        let mut grades = Vec::with_capacity(items.len());
        let mut existing_by_key = HashMap::<(Uuid, Uuid, Uuid, Option<String>), Grade>::new();
        let mut students_by_section_subject = HashMap::<Uuid, HashSet<Uuid>>::new();
        let mut requested_period_ids = HashSet::new();
        for item in &items {
            students_by_section_subject
                .entry(item.section_subject_id)
                .or_default()
                .insert(item.student_id);
            requested_period_ids.insert(item.period_id);
        }
        for section_subject_id in &section_subject_ids {
            let requested_students = students_by_section_subject
                .get(section_subject_id)
                .map(|ids| ids.iter().copied().collect::<Vec<_>>())
                .unwrap_or_default();
            let requested_periods = requested_period_ids.iter().copied().collect::<Vec<_>>();
            for existing in self
                .grade_repo
                .find_by_org_section_subject_and_students(
                    org_id,
                    *section_subject_id,
                    &requested_students,
                    &requested_periods,
                )
                .await?
            {
                existing_by_key.insert(
                    (
                        existing.student_id,
                        existing.period_id,
                        existing.section_subject_id,
                        normalize_grade_component_key(
                            existing.component_code.as_deref(),
                            existing.component_id,
                        ),
                    ),
                    existing,
                );
            }
        }
        let mut submitted_keys = HashSet::with_capacity(items.len());
        let mut override_targets = BTreeSet::new();
        let allow_after_close = self.is_grade_edit_allowed_after_close(org_id).await;
        let mut verified_period_subjects: HashMap<
            (Uuid, Uuid),
            Result<(), Vec<PeriodOverrideTarget>>,
        > = HashMap::new();

        for item in items {
            if let Some(student) = students.get(&item.student_id) {
                if student.org_id != org_id {
                    return Err(DomainError::Unauthorized(
                        "Student belongs to another organization".into(),
                    ));
                }
            }

            let section_subject = section_subjects
                .get(&item.section_subject_id)
                .ok_or_else(|| DomainError::NotFound("Section subject not found".into()))?;
            let pair_key = (item.period_id, item.section_subject_id);
            let check = if let Some(cached) = verified_period_subjects.get(&pair_key) {
                cached.clone()
            } else {
                let res = match self
                    .validate_grade_period_or_override(
                        &periods,
                        org_id,
                        item.period_id,
                        section_subject,
                        allow_after_close,
                    )
                    .await
                {
                    Ok(()) => Ok(()),
                    Err(DomainError::PeriodOverrideRequired(targets)) => Err(targets),
                    Err(error) => return Err(error),
                };
                verified_period_subjects.insert(pair_key, res.clone());
                res
            };
            if let Err(targets) = check {
                override_targets.extend(targets);
                continue;
            }

            let section_scheme_id = if let Some(section_repo) = &self.section_repo {
                section_repo
                    .find_by_id(section_subject.section_id)
                    .await?
                    .and_then(|s| s.assessment_scheme_id)
            } else {
                None
            };
            let subject_scheme_id = self
                .subject_repo
                .find_by_id(section_subject.subject_id)
                .await?
                .and_then(|s| s.default_scheme_id);
            let effective_offering_scheme_id = section_subject
                .scheme_id
                .or(section_scheme_id)
                .or(subject_scheme_id);
            let grade_period = periods.get(&item.period_id);
            let scheme =
                resolve_scheme_for_period(grade_period, effective_offering_scheme_id, &org_schemes);
            let resolved_component_id = item.component_id;
            let (resolved_component_code, component_max_score, component_type) =
                resolve_grade_component(
                    org_id,
                    scheme,
                    effective_offering_scheme_id.is_some()
                        || grade_period
                            .and_then(|p| p.assessment_scheme_id())
                            .is_some(),
                    item.component_code.as_deref(),
                    item.component_id,
                )?;

            let resolved_enrollment_id = if self.enrollment_repo.is_some() {
                let enrollment = if let Some(enrollment_id) = item.enrollment_id {
                    enrollments_by_id
                        .get(&enrollment_id)
                        .ok_or_else(|| DomainError::NotFound("Enrollment not found".into()))?
                } else {
                    let candidates = enrollments_by_student
                        .get(&item.student_id)
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    resolve_enrollment_for_offering(candidates.iter(), section_subject)?
                };

                if enrollment.org_id != org_id
                    || enrollment.student_id != item.student_id
                    || enrollment.period_id != section_subject.period_id
                    || enrollment.section_id != Some(section_subject.section_id)
                {
                    return Err(DomainError::Unauthorized(
                        "Enrollment does not match the student, period, and section".into(),
                    ));
                }
                Some(enrollment.id)
            } else {
                None
            };

            let max_score = resolve_grade_max_score(component_max_score, item.max_score)?;
            if item.score < Decimal::ZERO || item.score > max_score {
                return Err(DomainError::Validation(format!(
                    "Score {} is outside allowable range [0, {}] for student {}",
                    item.score, max_score, item.student_id
                )));
            }
            if let Some(error) = grade_entry_flag_error(
                item.score,
                item.is_absent,
                item.is_excused,
                item.is_exempt,
                item.is_deprived,
            ) {
                return Err(DomainError::Validation(error.into()));
            }

            let component_key = normalize_grade_component_key(
                resolved_component_code.as_deref(),
                resolved_component_id,
            );
            let key = (
                item.student_id,
                item.period_id,
                item.section_subject_id,
                component_key,
            );
            if !submitted_keys.insert(key.clone()) {
                return Err(DomainError::Validation(
                    "A grade batch cannot contain duplicate student assessment rows".into(),
                ));
            }
            let existing = existing_by_key.get(&key).cloned();
            let grade_id = existing
                .as_ref()
                .map(|grade| grade.id)
                .unwrap_or_else(Uuid::new_v4);
            let created_at = existing
                .as_ref()
                .map(|grade| grade.created_at)
                .unwrap_or(now);
            let grade = Grade {
                id: grade_id,
                org_id,
                period_id: item.period_id,
                student_id: item.student_id,
                enrollment_id: resolved_enrollment_id.filter(|id| *id != Uuid::nil()),
                section_subject_id: item.section_subject_id,
                component_code: resolved_component_code,
                component_type,
                component_id: resolved_component_id,
                score: item.score,
                max_score,
                weight: None,
                letter_grade: None,
                is_final: item.is_final,
                is_excused: item.is_excused,
                is_exempt: item.is_exempt,
                is_absent: item.is_absent,
                is_deprived: item.is_deprived,
                change_reason: item.change_reason,
                recorded_by: existing
                    .as_ref()
                    .and_then(|grade| grade.recorded_by)
                    .or_else(|| ctx.user_id()),
                updated_by: ctx.user_id(),
                notes: item.notes,
                exam_session_id: existing.as_ref().and_then(|g| g.exam_session_id),
                exam_schedule_id: existing.as_ref().and_then(|g| g.exam_schedule_id),
                secret_number_id: existing.as_ref().and_then(|g| g.secret_number_id),
                created_at,
                updated_at: now,
            };
            existing_by_key.insert(key, grade.clone());
            grades.push(grade);
        }

        if !override_targets.is_empty() {
            let error = DomainError::PeriodOverrideRequired(override_targets.into_iter().collect());
            return Err(self.grade_period_error(ctx, error).await?);
        }
        let grades = self.grade_repo.save_batch(&grades, ctx).await?;

        Ok(grades)
    }

    /// Delete a grade record
    pub async fn delete_grade(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        grade_id: Uuid,
    ) -> Result<(), DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeWrite,
        )
        .await?;

        let grade = self
            .grade_repo
            .find_by_id(grade_id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Grade {} not found", grade_id)))?;

        if grade.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        let mut periods = HashMap::new();
        self.load_grade_period_chain(grade.period_id, &mut periods)
            .await?;
        let offering = self
            .section_subject_repo
            .find_by_id(grade.section_subject_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Section subject not found".into()))?;
        let allow_after_close = self.is_grade_edit_allowed_after_close(org_id).await;
        if let Err(error) = self
            .validate_grade_period_or_override(
                &periods,
                org_id,
                grade.period_id,
                &offering,
                allow_after_close,
            )
            .await
        {
            return Err(self.grade_period_error(ctx, error).await?);
        }
        self.grade_repo.delete(grade_id, ctx.user_id()).await?;

        Ok(())
    }

    /// Calculate final grade from assessment scheme formula
    pub async fn calculate_scheme_grades(
        &self,
        ctx: &RequestContext,
        scheme_id: Uuid,
        student_id: Uuid,
        section_subject_id: Uuid,
    ) -> Result<Decimal, DomainError> {
        self.authorize_grade_analytics(ctx).await?;
        let org_id = ctx.tenant_id;
        let student_repo = self.student_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Student repository is required for grade calculations".into())
        })?;
        let student = student_repo
            .find_by_id(student_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
        if student.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        let section_subject = if !section_subject_id.is_nil() {
            let section_subject = self
                .section_subject_repo
                .find_by_id(section_subject_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Section subject not found".into()))?;
            if section_subject.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            Some(section_subject)
        } else {
            None
        };

        let scheme = self
            .scheme_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .find(|scheme| scheme.id == scheme_id)
            .ok_or_else(|| DomainError::NotFound("Assessment Scheme not found".into()))?;
        if section_subject
            .as_ref()
            .is_some_and(|subject| subject.scheme_id != Some(scheme_id))
        {
            return Err(DomainError::Validation(
                "Assessment scheme is not assigned to this section subject".into(),
            ));
        }
        let policy = self.resolve_policy(org_id, None).await?;
        let policy = self
            .scope_policy_to_section(
                org_id,
                policy,
                section_subject.as_ref().map(|subject| subject.section_id),
            )
            .await?;

        let grades = self
            .grade_repo
            .find_by_org_student_and_subject(org_id, student_id, section_subject_id)
            .await?
            .into_iter()
            .filter(|grade| {
                section_subject
                    .as_ref()
                    .is_none_or(|section_subject| grade.period_id == section_subject.period_id)
            })
            .collect::<Vec<_>>();

        if let Some(component) = missing_required_component(&scheme, grades.iter()) {
            return Err(DomainError::BusinessRule(format!(
                "Calculation is incomplete: required assessment component '{}' is not recorded",
                component.code
            )));
        }

        if let Some(formula_val) = scheme.formula {
            let formula: AstNode = serde_json::from_value(formula_val)
                .map_err(|e| DomainError::Validation(format!("Invalid formula format: {}", e)))?;

            let mut engine = CalcEngine::new();
            for grade in grades {
                let var_name = grade
                    .component_code
                    .clone()
                    .or_else(|| grade.component_id.map(|cid| cid.to_string()))
                    .unwrap_or_else(|| grade.section_subject_id.to_string());
                engine.set_variable(&var_name, grade.score);
            }

            let max_score_decimal = scheme.max_score;
            let final_score = engine.evaluate(&formula)?;
            return Ok(apply_rounding(
                final_score.max(Decimal::ZERO).min(max_score_decimal),
                policy.rounding_mode,
                policy.decimal_places,
            ));
        }

        let settings_repo = self.settings_repo.as_ref().ok_or_else(|| {
            DomainError::Validation(
                "Scheme has no formula and no organization calculation plan is available".into(),
            )
        })?;
        let settings = settings_repo.get_settings(org_id).await?;
        let institution_type = self
            .resolve_institution_type(org_id, settings.entity_profile.as_ref())
            .await?;
        let profile = settings.resolved_entity_profile(&institution_type);
        let plan: CalculationPlan = profile.calculation_plan.ok_or_else(|| {
            DomainError::Validation(
                "Scheme has no formula and the institution has no calculation plan".into(),
            )
        })?;
        let mut values = HashMap::new();
        for grade in grades {
            let Some(code) = grade.component_code.as_deref() else {
                continue;
            };
            if grade.max_score <= Decimal::ZERO {
                return Err(DomainError::Validation(format!(
                    "Grade component '{}' has an invalid maximum score",
                    code
                )));
            }
            values.insert(
                code.to_owned(),
                (grade.score / grade.max_score * Decimal::from(100)).round_dp(4),
            );
        }
        let result = AcademicCalculationEngine::calculate_plan(&plan, &values)?;
        let final_output = result
            .outputs
            .iter()
            .find(|output| output.name.eq_ignore_ascii_case("final_percentage"))
            .or_else(|| (result.outputs.len() == 1).then(|| &result.outputs[0]))
            .ok_or_else(|| {
                DomainError::Validation(
                    "Calculation plan must expose one unambiguous final percentage output".into(),
                )
            })?;
        let is_percentage = matches!(
            &final_output.unit,
            CalculationUnit::Score { scale }
                if ["percent", "percentage", "%"]
                    .iter()
                    .any(|expected| scale.trim().eq_ignore_ascii_case(expected))
        );
        if !is_percentage {
            return Err(DomainError::Validation(format!(
                "Calculation plan output '{}' must use a percentage score unit",
                final_output.name
            )));
        }
        let final_percentage = final_output.value;
        let final_score = final_percentage * scheme.max_score / Decimal::from(100);
        Ok(apply_rounding(
            final_score.max(Decimal::ZERO).min(scheme.max_score),
            policy.rounding_mode,
            policy.decimal_places,
        ))
    }

    /// Calculate and record GPA for a student in a specific academic period
    pub async fn calculate_gpa(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        period_id: Uuid,
        student_id: Uuid,
    ) -> Result<CumulativeGpaRecord, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeAnalytics,
        )
        .await?;

        let student_repo = self.student_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Student repository is required for GPA calculation".into())
        })?;
        let student = student_repo
            .find_by_id(student_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
        if student.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        let period_repo = self.period_repo.as_ref().ok_or_else(|| {
            DomainError::Internal(
                "Academic period repository is required for GPA calculation".into(),
            )
        })?;
        let period = period_repo
            .find_by_id(period_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?;
        if period.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        let year_periods = period_repo.find_by_year(period.year_id).await?;
        let child_periods = collect_descendant_periods(&year_periods, org_id, period_id);
        let period_ids: Vec<Uuid> = if child_periods.is_empty() {
            vec![period_id]
        } else {
            std::iter::once(period_id)
                .chain(child_periods.iter().map(|child| child.id))
                .collect()
        };
        let term_grades = self
            .grade_repo
            .find_by_org_student_and_periods(org_id, student_id, &period_ids)
            .await?;
        if term_grades.is_empty() {
            return Err(DomainError::BusinessRule(
                "GPA cannot be calculated before grades are recorded for the period".into(),
            ));
        }
        let historical_records = self
            .gpa_repo
            .find_by_student_in_org(org_id, student_id)
            .await?;
        let periods_by_id: HashMap<Uuid, _> = period_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .map(|period| (period.id, period))
            .collect();

        let mut term_attempted = Decimal::ZERO;
        let mut term_earned = Decimal::ZERO;
        let mut term_points = Decimal::ZERO;

        let policy = self.resolve_policy(org_id, None).await?;
        if !policy.has_valid_gpa_standing_thresholds() {
            return Err(DomainError::Validation(
                "GPA standing thresholds must be ordered within the canonical 0–4 scale".into(),
            ));
        }
        let sections_by_id: HashMap<Uuid, _> = if policy.has_org_unit_overrides() {
            self.section_repo
                .as_ref()
                .ok_or_else(|| {
                    DomainError::Internal(
                        "Section repository is required to resolve stage-scoped GPA policy".into(),
                    )
                })?
                .find_by_org(org_id)
                .await?
                .into_iter()
                .map(|section| (section.id, section))
                .collect()
        } else {
            HashMap::new()
        };
        let schemes_by_id: HashMap<Uuid, AssessmentScheme> = self
            .scheme_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .map(|scheme| (scheme.id, scheme))
            .collect();

        let mut grades_by_subject: HashMap<Uuid, Vec<&Grade>> = HashMap::new();
        for grade in &term_grades {
            grades_by_subject
                .entry(grade.section_subject_id)
                .or_default()
                .push(grade);
        }

        for (section_subject_id, subject_grades) in &grades_by_subject {
            // A course's credits are counted once after its assessment components
            // have been combined into one course result.
            let section_subject = self
                .section_subject_repo
                .find_by_id(*section_subject_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Section subject not found".into()))?;
            if section_subject.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            let scoped_policy = if policy.has_org_unit_overrides() {
                let section = sections_by_id
                    .get(&section_subject.section_id)
                    .ok_or_else(|| {
                        DomainError::NotFound("Section not found for GPA policy resolution".into())
                    })?;
                policy.for_org_unit(section.org_unit_id)
            } else {
                policy.clone()
            };
            let scheme = match section_subject.scheme_id {
                Some(scheme_id) => Some(schemes_by_id.get(&scheme_id).ok_or_else(|| {
                    DomainError::BusinessRule(
                        "Section subject references an unavailable assessment scheme".into(),
                    )
                })?),
                None => None,
            };
            if let Some(scheme) = scheme.filter(|scheme| !scheme.components.is_empty()) {
                if let Some(required) =
                    missing_required_component(scheme, subject_grades.iter().copied())
                {
                    return Err(DomainError::BusinessRule(format!(
                        "GPA is incomplete: required assessment component '{}' is not recorded",
                        required.code
                    )));
                }
            }

            let eligible_grades: Vec<&Grade> = subject_grades
                .iter()
                .copied()
                .filter(|grade| {
                    !grade.is_exempt
                        && !grade.is_excused
                        && scheme.is_none_or(|scheme| {
                            scheme.components.is_empty()
                                || scheme.components.iter().any(|component| {
                                    grade.component_code.as_deref().is_some_and(|code| {
                                        code.eq_ignore_ascii_case(&component.code)
                                    }) || grade.component_id.is_some_and(|id| {
                                        id.to_string().eq_ignore_ascii_case(&component.code)
                                    })
                                })
                        })
                })
                .collect();
            if eligible_grades.is_empty() {
                continue;
            }

            let subject = self
                .subject_repo
                .find_by_id(section_subject.subject_id)
                .await?
                .filter(|subject| subject.org_id == org_id)
                .ok_or_else(|| DomainError::NotFound("Subject not found".into()))?;
            if !scoped_policy.subject_counts_in_gpa(subject.id, &subject.code) {
                continue;
            }
            // Unconfigured subjects use a neutral equal-course weight. A
            // guessed university default of three credits skews a mixed
            // curriculum where only some subjects declare credit units.
            let credit = subject.credit_units.unwrap_or(Decimal::ONE);

            let scheme_max = scheme.map(|assessment_scheme| assessment_scheme.max_score);
            let mut monthly_results = Vec::new();
            let mut term_final_exam = None;
            let mut term_final_exam_max = None;
            if !child_periods.is_empty() {
                for child_period in &child_periods {
                    let period_grades: Vec<&Grade> = eligible_grades
                        .iter()
                        .copied()
                        .filter(|grade| grade.period_id == child_period.id)
                        .collect();
                    if child_period.is_term_final_exam() {
                        if let Some(grade) = select_final_exam_grade(&period_grades)? {
                            if term_final_exam.is_some() {
                                return Err(DomainError::BusinessRule(
                                    "Multiple final examination periods require an explicit aggregation rule".into(),
                                ));
                            }
                            term_final_exam = Some(grade.score);
                            term_final_exam_max = Some(grade.max_score);
                        }
                        continue;
                    }

                    let components: Vec<ComponentScore> = period_grades
                        .iter()
                        .map(|grade| ComponentScore {
                            code: grade
                                .component_code
                                .clone()
                                .or_else(|| grade.component_id.map(|id| id.to_string()))
                                .unwrap_or_else(|| "TOTAL".into()),
                            name: grade.notes.clone().unwrap_or_else(|| "Score".into()),
                            name_ar: None,
                            score: if grade.is_absent || grade.is_deprived {
                                Decimal::ZERO
                            } else {
                                grade.score
                            },
                            max_score: grade.max_score,
                        })
                        .collect();
                    let computed_max: Decimal = components.iter().map(|item| item.max_score).sum();
                    let mut breakdown = PeriodComponentScores {
                        components,
                        total: Decimal::ZERO,
                        total_max: scheme_max.unwrap_or_else(|| {
                            if computed_max > Decimal::ZERO {
                                computed_max
                            } else {
                                Decimal::from(100)
                            }
                        }),
                    };
                    breakdown.compute_total();
                    monthly_results.push(PeriodAssessmentResult {
                        period_id: child_period.id,
                        period_code: child_period.code.clone().unwrap_or_default(),
                        period_name: child_period.name.clone(),
                        period_name_ar: child_period.name_ar.clone(),
                        breakdown,
                    });
                }
            } else {
                let direct_components: Vec<ComponentScore> = eligible_grades
                    .iter()
                    .copied()
                    .filter(|grade| grade.period_id == period_id && !is_final_exam_grade(grade))
                    .map(|grade| ComponentScore {
                        code: grade
                            .component_code
                            .clone()
                            .or_else(|| grade.component_id.map(|id| id.to_string()))
                            .unwrap_or_else(|| "TOTAL".into()),
                        name: grade.notes.clone().unwrap_or_else(|| "Score".into()),
                        name_ar: None,
                        score: if grade.is_absent || grade.is_deprived {
                            Decimal::ZERO
                        } else {
                            grade.score
                        },
                        max_score: grade.max_score,
                    })
                    .collect();
                let final_grades = eligible_grades
                    .iter()
                    .copied()
                    .filter(|grade| grade.period_id == period_id && is_final_exam_grade(grade))
                    .collect::<Vec<_>>();
                if let Some(final_grade) = select_final_exam_grade(&final_grades)? {
                    term_final_exam = Some(final_grade.score);
                    term_final_exam_max = Some(final_grade.max_score);
                }
                if !direct_components.is_empty() {
                    let computed_max: Decimal =
                        direct_components.iter().map(|item| item.max_score).sum();
                    let mut breakdown = PeriodComponentScores {
                        components: direct_components,
                        total: Decimal::ZERO,
                        total_max: scheme_max.unwrap_or_else(|| {
                            if computed_max > Decimal::ZERO {
                                computed_max
                            } else {
                                Decimal::from(100)
                            }
                        }),
                    };
                    breakdown.compute_total();
                    monthly_results.push(PeriodAssessmentResult {
                        period_id,
                        period_code: "TERM".into(),
                        period_name: period.name.clone(),
                        period_name_ar: period.name_ar.clone(),
                        breakdown,
                    });
                }
            }

            if scoped_policy.has_final_exam_requirement(section_subject.subject_id, &subject.code)
                && term_final_exam.is_none()
            {
                return Err(DomainError::BusinessRule(format!(
                    "GPA is incomplete: final examination is required for subject '{}'",
                    subject.code
                )));
            }

            let result = AcademicCalculationEngine::calculate_subject_term_result_with_exam_max(
                section_subject.subject_id,
                subject.code.clone(),
                subject.name.clone(),
                subject.name_ar.clone(),
                credit,
                monthly_results,
                term_final_exam,
                term_final_exam_max,
                &scoped_policy,
            )?;
            term_attempted += credit;
            if matches!(
                result.status,
                AcademicStatus::Passed | AcademicStatus::PassedWithHonors
            ) {
                term_earned += credit;
            }
            let failed_exam_gate = result.trace.as_ref().is_some_and(|trace| {
                trace
                    .notes
                    .iter()
                    .any(|note| note.contains("Failed minimum final"))
            });
            if !failed_exam_gate {
                term_points += scoped_policy
                    .evaluate_percentage(result.percentage)
                    .grade_points
                    * credit;
            }
        }

        let term_gpa = if term_attempted > Decimal::ZERO {
            apply_rounding(
                term_points / term_attempted,
                policy.rounding_mode,
                policy.decimal_places,
            )
        } else {
            return Err(DomainError::BusinessRule(
                "GPA cannot be calculated because the period has no credit-bearing grades".into(),
            ));
        };

        let mut cum_attempted = term_attempted;
        let mut cum_earned = term_earned;
        let mut cum_points = term_points;

        // Old versions may contain repeated recalculations for one period. Use
        // only the latest value for each period so historical duplicates cannot
        // inflate cumulative credits or points.
        let mut latest_by_period = HashMap::new();
        for record in historical_records {
            if record.period_id != period_id {
                let Some(historical_period) = periods_by_id.get(&record.period_id) else {
                    continue;
                };
                let historical_order = (
                    historical_period.end_date,
                    historical_period.start_date,
                    historical_period.sort_order.unwrap_or_default(),
                );
                let current_order = (
                    period.end_date,
                    period.start_date,
                    period.sort_order.unwrap_or_default(),
                );
                if historical_period.period_type != period.period_type
                    || historical_order >= current_order
                {
                    continue;
                }
            }
            latest_by_period
                .entry(record.period_id)
                .and_modify(|current: &mut CumulativeGpaRecord| {
                    if record.calculated_at > current.calculated_at {
                        *current = record.clone();
                    }
                })
                .or_insert(record);
        }
        for record in latest_by_period.values() {
            if record.period_id != period_id {
                cum_attempted += record.term_attempted_credits;
                cum_earned += record.term_earned_credits;
                cum_points += record.term_points;
            }
        }

        let cumulative_gpa = if cum_attempted > Decimal::ZERO {
            apply_rounding(
                cum_points / cum_attempted,
                policy.rounding_mode,
                policy.decimal_places,
            )
        } else {
            Decimal::ZERO
        };

        let gpa_scale = policy.gpa_scale.max(Decimal::ONE);
        let scale_factor = gpa_scale / Decimal::from(4);
        let honor_threshold = policy.gpa_honors_threshold * scale_factor;
        let good_standing_threshold = policy.gpa_good_standing_threshold * scale_factor;
        let warning_threshold = policy.gpa_warning_threshold * scale_factor;
        let standing = if cumulative_gpa >= honor_threshold {
            AcademicStanding::HonorList
        } else if cumulative_gpa >= good_standing_threshold {
            AcademicStanding::GoodStanding
        } else if cumulative_gpa >= warning_threshold {
            AcademicStanding::AcademicWarning1
        } else {
            AcademicStanding::Probation
        };

        let now = Utc::now();
        let record = CumulativeGpaRecord {
            id: latest_by_period
                .get(&period_id)
                .map(|existing: &CumulativeGpaRecord| existing.id)
                .unwrap_or_else(Uuid::new_v4),
            org_id,
            student_id,
            period_id,
            term_attempted_credits: term_attempted,
            term_earned_credits: term_earned,
            term_points,
            term_gpa,
            cumulative_attempted_credits: cum_attempted,
            cumulative_earned_credits: cum_earned,
            cumulative_points: cum_points,
            cumulative_gpa,
            standing,
            calculated_at: now,
        };

        self.gpa_repo.save(&record).await?;
        let record = self
            .gpa_repo
            .find_by_student_in_org(org_id, student_id)
            .await?
            .into_iter()
            .filter(|saved| saved.period_id == period_id)
            .max_by_key(|saved| saved.calculated_at)
            .unwrap_or(record);

        Ok(record)
    }

    /// Mark attendance record
    pub async fn mark_attendance(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        _period_id: Uuid,
        student_id: Uuid,
        section_id: Option<Uuid>,
        section_subject_id: Option<Uuid>,
        date: NaiveDate,
        status: String,
        notes: Option<String>,
    ) -> Result<Attendance, DomainError> {
        self.permission_checker
            .check(ctx, Permission::AttendanceWrite)
            .await?;
        if org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Attendance organization does not match the request".into(),
            ));
        }
        self.ensure_legacy_attendance_allowed(ctx, org_id).await?;

        let now = Utc::now();
        let att_id = Uuid::new_v4();

        let attendance = Attendance {
            id: att_id,
            student_id,
            section_id,
            section_subject_id,
            scheduled_lesson_id: None,
            exam_session_id: None,
            exam_schedule_id: None,
            committee_id: None,
            attendance_date: date,
            status,
            notes,
            marked_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
        };

        self.attendance_repo.save(&attendance, ctx).await?;

        Ok(attendance)
    }

    /// Batch mark attendance records for a class on a date
    pub async fn batch_mark_attendance(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        section_id: Uuid,
        date: NaiveDate,
        items: Vec<BatchAttendanceItem>,
    ) -> Result<Vec<Attendance>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::AttendanceWrite)
            .await?;
        if org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Attendance organization does not match the request".into(),
            ));
        }

        if items.iter().any(|item| item.scheduled_lesson_id.is_some()) {
            self.validate_lesson_attendance_scope(ctx, org_id, section_id, date, &items)
                .await?;
        } else {
            self.ensure_legacy_attendance_allowed(ctx, org_id).await?;
        }

        let now = Utc::now();
        let existing_attendances = self
            .attendance_repo
            .find_by_section_and_date(org_id, section_id, date)
            .await?;
        let mut attendances = Vec::with_capacity(items.len());

        for item in items {
            let existing = existing_attendances.iter().find(|attendance| {
                attendance.student_id == item.student_id
                    && attendance.section_subject_id == item.section_subject_id
                    && attendance.scheduled_lesson_id == item.scheduled_lesson_id
            });
            attendances.push(Attendance {
                id: existing.map_or_else(Uuid::new_v4, |attendance| attendance.id),
                student_id: item.student_id,
                section_id: Some(section_id),
                section_subject_id: item.section_subject_id,
                scheduled_lesson_id: item.scheduled_lesson_id,
                exam_session_id: None,
                exam_schedule_id: None,
                committee_id: None,
                attendance_date: date,
                status: item.status,
                notes: item.notes,
                marked_by: ctx.user_id(),
                created_at: existing.map_or(now, |attendance| attendance.created_at),
                updated_at: now,
            });
        }

        self.attendance_repo.save_batch(&attendances, ctx).await?;

        Ok(attendances)
    }

    async fn validate_lesson_attendance_scope(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        section_id: Uuid,
        attendance_date: NaiveDate,
        items: &[BatchAttendanceItem],
    ) -> Result<(), DomainError> {
        let first = items
            .first()
            .ok_or_else(|| DomainError::Validation("Attendance items are required".into()))?;
        let scheduled_lesson_id = first.scheduled_lesson_id.ok_or_else(|| {
            DomainError::Validation(
                "A batch cannot mix lesson-specific and general attendance".into(),
            )
        })?;
        let section_subject_id = first.section_subject_id.ok_or_else(|| {
            DomainError::Validation("A section subject is required for lesson attendance".into())
        })?;
        let mut student_ids = std::collections::HashSet::with_capacity(items.len());
        for item in items {
            if item.scheduled_lesson_id != Some(scheduled_lesson_id)
                || item.section_subject_id != Some(section_subject_id)
            {
                return Err(DomainError::Validation(
                    "All attendance items must belong to the same scheduled lesson".into(),
                ));
            }
            if !student_ids.insert(item.student_id) {
                return Err(DomainError::Validation(
                    "A student can only be included once in an attendance batch".into(),
                ));
            }
        }

        let lesson_repo = self.scheduled_lesson_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Scheduled lesson repository is not configured".into())
        })?;
        let lesson = lesson_repo
            .find_by_id(scheduled_lesson_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Scheduled lesson not found".into()))?;
        if lesson.section_subject_id != section_subject_id {
            return Err(DomainError::Validation(
                "Scheduled lesson does not belong to the selected section subject".into(),
            ));
        }

        let section_subject = self
            .section_subject_repo
            .find_by_id(section_subject_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Section subject not found".into()))?;
        if section_subject.section_id != section_id
            || section_subject.org_id != org_id
            || !section_subject.is_active
        {
            return Err(DomainError::Forbidden(
                "Scheduled lesson is outside the requested section".into(),
            ));
        }

        let valid_period_ids = self
            .resolve_period_lineage(org_id, section_subject.period_id)
            .await?;
        let enrollment_repo = self.enrollment_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Enrollment repository is not configured".into())
        })?;
        let enrolled_students: std::collections::HashSet<Uuid> = enrollment_repo
            .find_by_section(section_id)
            .await?
            .into_iter()
            .filter(|enrollment| {
                enrollment.org_id == org_id
                    && valid_period_ids.contains(&enrollment.period_id)
                    && matches!(
                        enrollment.status,
                        EnrollmentStatus::Active | EnrollmentStatus::PendingApproval
                    )
            })
            .map(|enrollment| enrollment.student_id)
            .collect();
        if items
            .iter()
            .any(|item| !enrolled_students.contains(&item.student_id))
        {
            return Err(DomainError::Validation(
                "Attendance can only be recorded for students enrolled in this section".into(),
            ));
        }

        self.ensure_teacher_lesson_assignment(
            ctx,
            org_id,
            &lesson,
            &section_subject,
            attendance_date,
        )
        .await?;

        Ok(())
    }

    async fn resolve_period_lineage(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<Uuid>, DomainError> {
        let Some(pr) = &self.period_repo else {
            return Ok(vec![period_id]);
        };
        let period = pr.find_by_id(period_id).await?.ok_or_else(|| {
            DomainError::NotFound(format!("Academic period {} not found", period_id))
        })?;
        if period.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let year_periods = pr.find_by_year(period.year_id).await?;
        let parent_map: HashMap<Uuid, Option<Uuid>> = year_periods
            .into_iter()
            .filter(|p| p.org_id == org_id)
            .map(|p| (p.id, p.parent_id))
            .collect();
        let mut ids = vec![period_id];
        let mut seen = HashSet::from([period_id]);
        let mut current = period.parent_id;
        while let Some(pid) = current {
            if !seen.insert(pid) {
                return Err(DomainError::BusinessRule(
                    "Academic period hierarchy contains a cycle".into(),
                ));
            }
            current = *parent_map.get(&pid).ok_or_else(|| {
                DomainError::BusinessRule("Academic period parent is unavailable".into())
            })?;
            ids.push(pid);
        }
        Ok(ids)
    }

    async fn teacher_employee(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
    ) -> Result<Option<orbis_domain::entities::employee::Employee>, DomainError> {
        let Some(user_id) = ctx.user_id() else {
            return Ok(None);
        };
        let employee_repo = self
            .employee_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("Employee repository is not configured".into()))?;
        Ok(employee_repo
            .find_by_user_id(org_id, user_id)
            .await?
            .filter(|employee| employee.is_teacher()))
    }

    async fn ensure_legacy_attendance_allowed(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
    ) -> Result<(), DomainError> {
        if self.teacher_employee(ctx, org_id).await?.is_some() {
            return Err(DomainError::Forbidden(
                "Teachers must record attendance against a scheduled lesson".into(),
            ));
        }
        Ok(())
    }

    async fn teacher_covers_lesson_on_date(
        &self,
        org_id: Uuid,
        employee_id: Uuid,
        lesson: &orbis_domain::entities::scheduled_lesson::ScheduledLesson,
        section_subject: &orbis_domain::entities::section_subject::SectionSubject,
        attendance_date: NaiveDate,
    ) -> Result<bool, DomainError> {
        if teacher_is_assigned_to_lesson(employee_id, lesson, section_subject) {
            return Ok(true);
        }
        if let Some(sub_repo) = &self.lesson_substitution_repo {
            let subs = sub_repo
                .list_by_period_and_date(org_id, section_subject.period_id, Some(attendance_date))
                .await?;
            if subs.iter().any(|sub| {
                sub.scheduled_lesson_id == lesson.id
                    && sub.status != "cancelled"
                    && sub.substitute_teacher_id == employee_id
            }) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn ensure_teacher_lesson_assignment(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        lesson: &orbis_domain::entities::scheduled_lesson::ScheduledLesson,
        section_subject: &orbis_domain::entities::section_subject::SectionSubject,
        attendance_date: NaiveDate,
    ) -> Result<(), DomainError> {
        if let Some(employee) = self.teacher_employee(ctx, org_id).await? {
            if !employee.is_active()
                || !self
                    .teacher_covers_lesson_on_date(
                        org_id,
                        employee.id,
                        lesson,
                        section_subject,
                        attendance_date,
                    )
                    .await?
            {
                return Err(DomainError::Forbidden(
                    "Teachers may only record attendance for their assigned lesson".into(),
                ));
            }
        }
        Ok(())
    }

    /// Delete an attendance record
    pub async fn delete_attendance(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        attendance_id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::AttendanceWrite)
            .await?;
        if org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Attendance organization does not match the request".into(),
            ));
        }

        if let Some(employee) = self.teacher_employee(ctx, org_id).await? {
            let attendance = self
                .attendance_repo
                .find_by_id(org_id, attendance_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Attendance record not found".into()))?;
            let scheduled_lesson_id = attendance.scheduled_lesson_id.ok_or_else(|| {
                DomainError::Forbidden(
                    "Teachers may only delete attendance for their assigned lesson".into(),
                )
            })?;
            let section_subject_id = attendance.section_subject_id.ok_or_else(|| {
                DomainError::Forbidden(
                    "Teachers may only delete attendance for their assigned lesson".into(),
                )
            })?;
            let lesson_repo = self.scheduled_lesson_repo.as_ref().ok_or_else(|| {
                DomainError::Internal("Scheduled lesson repository is not configured".into())
            })?;
            let lesson = lesson_repo
                .find_by_id(scheduled_lesson_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Scheduled lesson not found".into()))?;
            let section_subject = self
                .section_subject_repo
                .find_by_id(section_subject_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Section subject not found".into()))?;
            if section_subject.org_id != org_id
                || !section_subject.is_active
                || attendance.section_id != Some(section_subject.section_id)
                || lesson.section_subject_id != section_subject_id
                || !self
                    .teacher_covers_lesson_on_date(
                        org_id,
                        employee.id,
                        &lesson,
                        &section_subject,
                        attendance.attendance_date,
                    )
                    .await?
            {
                return Err(DomainError::Forbidden(
                    "Teachers may only delete attendance for their assigned lesson".into(),
                ));
            }
        }

        self.attendance_repo.delete(attendance_id, ctx).await?;

        Ok(())
    }

    /// List student attendance records
    pub async fn list_student_attendance(
        &self,
        ctx: &RequestContext,
        student_id: Uuid,
    ) -> Result<Vec<Attendance>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::AttendanceRead)
            .await?;
        let student_repo = self.student_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Student repository is required for attendance reads".into())
        })?;
        student_repo
            .find_by_id(student_id)
            .await?
            .filter(|student| student.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
        self.attendance_repo.find_by_student(student_id).await
    }

    pub async fn list_section_attendance(
        &self,
        ctx: &RequestContext,
        section_id: Uuid,
        date: chrono::NaiveDate,
    ) -> Result<Vec<Attendance>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::AttendanceRead)
            .await?;
        let section_repo = self.section_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Section repository is required for attendance reads".into())
        })?;
        section_repo
            .find_by_id(section_id)
            .await?
            .filter(|section| section.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Section not found".into()))?;
        self.attendance_repo
            .find_by_section_and_date(ctx.tenant_id, section_id, date)
            .await
    }

    /// Create assessment scheme
    pub async fn create_assessment_scheme(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        name: String,
        name_ar: Option<String>,
        description: Option<String>,
        max_score: Decimal,
        formula: Option<serde_json::Value>,
        level: Option<AssessmentLevel>,
        institution_scope: Option<InstitutionScope>,
        components: Option<Vec<AssessmentComponent>>,
        is_default: bool,
    ) -> Result<AssessmentScheme, DomainError> {
        self.permission_checker
            .check(ctx, Permission::AssessmentWrite)
            .await?;

        validate_assessment_components(max_score, components.as_deref().unwrap_or_default())?;

        let now = Utc::now();
        let scheme_id = Uuid::new_v4();
        let scheme = AssessmentScheme {
            id: scheme_id,
            org_id,
            name: name.clone(),
            name_ar,
            description,
            max_score,
            formula,
            level: level.unwrap_or(AssessmentLevel::MonthlyPeriod),
            institution_scope: institution_scope.unwrap_or(InstitutionScope::All),
            components: components.unwrap_or_default(),
            is_default,
            is_system: false,
            source_document: None,
            source_authority: None,
            verification_status: None,
            effective_date: None,
            policy_version: 0,
            min_attendance_ratio: None,
            pass_threshold: None,
            created_at: now,
            updated_at: now,
        };

        self.scheme_repo.save(ctx, &scheme).await?;

        Ok(scheme)
    }

    /// Update assessment scheme
    pub async fn update_assessment_scheme(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        scheme_id: Uuid,
        name: Option<String>,
        name_ar: Option<String>,
        description: Option<String>,
        max_score: Option<Decimal>,
        formula: Option<serde_json::Value>,
        level: Option<AssessmentLevel>,
        institution_scope: Option<InstitutionScope>,
        components: Option<Vec<AssessmentComponent>>,
        is_default: Option<bool>,
    ) -> Result<AssessmentScheme, DomainError> {
        self.permission_checker
            .check(ctx, Permission::AssessmentWrite)
            .await?;

        let mut scheme = self
            .scheme_repo
            .find_by_id(scheme_id)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!("Assessment Scheme {} not found", scheme_id))
            })?;

        if scheme.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let effective_max_score = max_score.unwrap_or(scheme.max_score);
        if let Some(ref components) = components {
            validate_assessment_components(effective_max_score, components)?;
        }

        if let Some(n) = name {
            scheme.name = n;
        }
        if let Some(nar) = name_ar {
            scheme.name_ar = Some(nar);
        }
        if let Some(d) = description {
            scheme.description = Some(d);
        }
        if let Some(m) = max_score {
            scheme.max_score = m;
        }
        if let Some(f) = formula {
            scheme.formula = Some(f);
        }
        if let Some(lvl) = level {
            scheme.level = lvl;
        }
        if let Some(scope) = institution_scope {
            scheme.institution_scope = scope;
        }
        if let Some(comps) = components {
            scheme.components = comps;
        }
        if let Some(def) = is_default {
            scheme.is_default = def;
        }
        scheme.updated_at = Utc::now();

        self.scheme_repo.save(ctx, &scheme).await?;

        Ok(scheme)
    }

    /// Delete assessment scheme
    pub async fn delete_assessment_scheme(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        scheme_id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::AssessmentDelete)
            .await?;

        let scheme = self
            .scheme_repo
            .find_by_id(scheme_id)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!("Assessment Scheme {} not found", scheme_id))
            })?;

        if scheme.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        self.scheme_repo.delete(ctx, &scheme).await?;

        Ok(())
    }

    /// List assessment schemes
    pub async fn list_assessment_schemes(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
    ) -> Result<Vec<AssessmentScheme>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::AssessmentRead)
            .await?;
        self.scheme_repo.find_by_org(org_id).await
    }

    pub async fn get_assessment_scheme(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        scheme_id: Uuid,
    ) -> Result<AssessmentScheme, DomainError> {
        self.permission_checker
            .check(ctx, Permission::AssessmentRead)
            .await?;
        self.scheme_repo
            .find_by_org_and_id(org_id, scheme_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Assessment scheme not found".into()))
    }

    /// List grades
    pub async fn list_grades(
        &self,
        org_id: Uuid,
        filter: GradeFilter,
    ) -> Result<PaginatedList<Grade>, DomainError> {
        self.grade_repo.list(org_id, filter).await
    }

    pub async fn list_grades_for_request(
        &self,
        ctx: &RequestContext,
        student_id: Option<Uuid>,
        section_subject_id: Option<Uuid>,
    ) -> Result<Vec<Grade>, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            ctx.tenant_id,
            Permission::GradeRead,
        )
        .await?;

        if let Some(student_id) = student_id {
            self.grade_repo
                .find_by_org_and_student(ctx.tenant_id, student_id)
                .await
        } else if let Some(section_subject_id) = section_subject_id {
            self.grade_repo
                .find_by_org_and_section_subject(ctx.tenant_id, section_subject_id)
                .await
        } else {
            Ok(vec![])
        }
    }

    pub async fn authorize_grade_analytics(&self, ctx: &RequestContext) -> Result<(), DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            ctx.tenant_id,
            Permission::GradeAnalytics,
        )
        .await
    }

    /// List attendance
    pub async fn list_attendance(
        &self,
        org_id: Uuid,
        filter: AttendanceFilter,
    ) -> Result<PaginatedList<Attendance>, DomainError> {
        self.attendance_repo.list(org_id, filter).await
    }

    /// Record behavior for a student
    pub async fn record_behavior(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        student_id: Uuid,
        record_type: String,
        description: String,
        points: i32,
    ) -> Result<BehaviorRecord, DomainError> {
        self.permission_checker
            .check(ctx, Permission::BehaviorWrite)
            .await?;
        if org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Behavior organization does not match the request".into(),
            ));
        }
        let now = Utc::now();
        let record_id = Uuid::new_v4();
        let record = BehaviorRecord {
            id: record_id,
            student_id,
            org_id,
            reporter_id: ctx.user_id().unwrap_or(Uuid::nil()),
            record_type: record_type.clone(),
            description,
            points,
            created_at: now,
            updated_at: now,
        };
        self.behavior_repo.save(&record, ctx).await?;

        Ok(record)
    }

    /// Delete behavior record
    pub async fn delete_behavior(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        behavior_id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::BehaviorDelete)
            .await?;
        if org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Behavior organization does not match the request".into(),
            ));
        }

        let rec = self
            .behavior_repo
            .find_by_id(org_id, behavior_id)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!("Behavior record {} not found", behavior_id))
            })?;

        if rec.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        self.behavior_repo.delete(behavior_id, ctx).await?;

        Ok(())
    }

    /// List behavior records for a student
    pub async fn list_student_behavior_records(
        &self,
        ctx: &RequestContext,
        student_id: Uuid,
    ) -> Result<Vec<BehaviorRecord>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::BehaviorRead)
            .await?;
        self.behavior_repo
            .find_by_student(ctx.tenant_id, student_id)
            .await
    }

    /// List all behavior records for an organization
    pub async fn list_behavior_records(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
    ) -> Result<Vec<BehaviorRecord>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::BehaviorRead)
            .await?;
        if org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Behavior organization does not match the request".into(),
            ));
        }
        self.behavior_repo.find_by_org(org_id).await
    }

    /// Calculate comprehensive student term report card
    pub async fn calculate_student_term_report_card(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        student_id: Uuid,
        period_id: Uuid,
        section_id: Option<Uuid>,
        policy: Option<AcademicPolicy>,
    ) -> Result<StudentTermReportCard, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeRead,
        )
        .await?;

        if let Some(snapshot_repo) = &self.result_snapshot_repo {
            let result_key = format!("term:{period_id}");
            if let Some(snap) = snapshot_repo
                .find_latest_for_learner_key(org_id, student_id, &result_key)
                .await?
                && snap.is_finalized()
                && let Ok(card) = serde_json::from_value::<StudentTermReportCard>(snap.payload)
                && section_id.is_none_or(|sid| card.section_id == sid)
            {
                return Ok(card);
            }
        }

        let policy = self
            .resolve_policy_for_section(org_id, policy, section_id)
            .await?;

        // 1. Resolve student details
        if let Some(student_repo) = &self.student_repo {
            let student = student_repo
                .find_by_id(student_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
            if student.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            if student.is_deleted {
                return Err(DomainError::NotFound("Student not found".into()));
            }
        }
        let (student_name, student_name_ar, student_number) = if let Some(sr) = &self.student_repo {
            if let Some(detail) = sr.find_detail_by_id(student_id).await? {
                (
                    detail.person.full_name(),
                    detail.person.full_name_ar(),
                    Some(detail.student.student_number),
                )
            } else if let Some(st) = sr.find_by_id(student_id).await? {
                (
                    format!("Student {}", &st.id.to_string()[..8]),
                    None,
                    Some(st.student_number),
                )
            } else {
                ("Student".to_string(), None, None)
            }
        } else {
            ("Student".to_string(), None, None)
        };

        // 2. Resolve period details and child periods
        let (period_name, _period_state, child_periods) = if let Some(pr) = &self.period_repo {
            let p = pr.find_by_id(period_id).await?.ok_or_else(|| {
                DomainError::NotFound(format!("Academic period {} not found", period_id))
            })?;
            if p.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            let all_year_periods = pr.find_by_year(p.year_id).await?;
            let children = collect_descendant_periods(&all_year_periods, org_id, period_id);
            (p.name, p.state, children)
        } else {
            (
                "Term Period".to_string(),
                AcademicPeriodState::ActiveTeaching,
                vec![],
            )
        };

        // 3. Resolve class
        let resolved_section_id = if let Some(cid) = section_id {
            cid
        } else if let Some(er) = &self.enrollment_repo {
            let enrollments = er.find_by_student(student_id).await?;
            let valid_period_ids: HashSet<Uuid> = child_periods
                .iter()
                .map(|child_period| child_period.id)
                .chain(std::iter::once(period_id))
                .collect();
            enrollments
                .into_iter()
                .find(|enrollment| {
                    enrollment.org_id == org_id
                        && valid_period_ids.contains(&enrollment.period_id)
                        && matches!(
                            enrollment.status,
                            EnrollmentStatus::Active | EnrollmentStatus::PendingApproval
                        )
                })
                .and_then(|e| e.section_id)
                .unwrap_or_else(Uuid::nil)
        } else {
            Uuid::nil()
        };

        let (section_name, section_name_ar) = if let Some(cr) = &self.section_repo {
            if let Some(cls) = cr
                .find_by_id(resolved_section_id)
                .await?
                .filter(|section| section.org_id == org_id)
            {
                (cls.name, cls.name_ar)
            } else if resolved_section_id != Uuid::nil() {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            } else {
                ("Section".to_string(), None)
            }
        } else {
            ("Section".to_string(), None)
        };

        // 4. Resolve class subjects in configured system order
        let subjects_by_id: HashMap<Uuid, orbis_domain::entities::subject::Subject> = self
            .subject_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .map(|s| (s.id, s))
            .collect();

        let mut section_subjects = if resolved_section_id != Uuid::nil() {
            let period_lineage = self.resolve_period_lineage(org_id, period_id).await?;
            select_period_offerings(
                self.section_subject_repo
                    .find_by_section(resolved_section_id)
                    .await?,
                org_id,
                &period_lineage,
            )
        } else {
            vec![]
        };
        sort_section_subjects_by_catalog(&mut section_subjects, &subjects_by_id);

        // 5. Calculate subject term results
        let mut subject_results = Vec::with_capacity(section_subjects.len());

        let org_schemes = self.scheme_repo.find_by_org(org_id).await?;
        let monthly_fallback_max = resolve_scheme_for_period(
            child_periods
                .iter()
                .find(|c| !c.is_term_final_exam() && !c.is_resit_exam()),
            None,
            &org_schemes,
        )
        .map(|s| s.max_score)
        .filter(|max| *max > Decimal::ZERO);

        for cs in &section_subjects {
            let subject = match subjects_by_id.get(&cs.subject_id) {
                Some(s) => Some(s.clone()),
                None => self
                    .subject_repo
                    .find_by_id(cs.subject_id)
                    .await?
                    .filter(|subject| subject.org_id == org_id),
            };
            let (subject_code, subject_name, subject_name_ar, credit_units) = match &subject {
                Some(s) => (
                    s.code.clone(),
                    s.name.clone(),
                    s.name_ar.clone(),
                    s.credit_units.unwrap_or(Decimal::ONE),
                ),
                None => (
                    "SUBJ".to_string(),
                    "Subject".to_string(),
                    None,
                    Decimal::ONE,
                ),
            };

            let scheme_max = if let Some(sid) = cs.scheme_id {
                let scheme = self
                    .scheme_repo
                    .find_by_id(sid)
                    .await?
                    .filter(|scheme| scheme.org_id == org_id)
                    .ok_or_else(|| {
                        DomainError::BusinessRule(
                            "Section subject references an unavailable assessment scheme".into(),
                        )
                    })?;
                (scheme.max_score > Decimal::ZERO).then_some(scheme.max_score)
            } else {
                monthly_fallback_max
            };

            let all_grades = self
                .grade_repo
                .find_by_org_student_and_subject(org_id, student_id, cs.id)
                .await?;

            let (monthly_results, term_final_exam, term_final_exam_max, exam_entry_status) =
                resolve_term_subject_inputs(
                    &all_grades,
                    period_id,
                    &period_name,
                    &child_periods,
                    scheme_max,
                    policy.term_aggregation_strategy,
                )?;

            let mut res =
                AcademicCalculationEngine::calculate_subject_term_result_with_exam_status(
                    cs.subject_id,
                    subject_code,
                    subject_name,
                    subject_name_ar,
                    credit_units,
                    monthly_results,
                    term_final_exam,
                    term_final_exam_max,
                    exam_entry_status,
                    &policy,
                )?;
            if let Some(resit_grade) = resolve_resit_grade(&all_grades, period_id, &child_periods) {
                AcademicCalculationEngine::apply_resit_result_to_term(
                    &mut res,
                    resit_grade.score,
                    resit_grade.max_score,
                    resit_grade.is_absent || resit_grade.is_deprived,
                    &policy,
                );
            }
            subject_results.push(res);
        }

        // 6. Apply grace marks (درجات الرأفة) if enabled, then aggregate student term report card
        AcademicCalculationEngine::apply_grace_marks_to_term_results(&mut subject_results, &policy);
        let counted_subjects: Vec<&SubjectTermResult> = subject_results
            .iter()
            .filter(|subject| subject.counts_in_total)
            .collect();
        let total_score: Decimal = counted_subjects.iter().map(|s| s.term_total).sum();
        let max_possible_score: Decimal = counted_subjects.iter().map(|s| s.term_max).sum();
        let raw_pct = if max_possible_score > Decimal::ZERO {
            (total_score / max_possible_score) * Decimal::from(100)
        } else {
            Decimal::ZERO
        };
        let overall_percentage =
            apply_rounding(raw_pct, policy.rounding_mode, policy.decimal_places);

        let status_inputs: Vec<(Uuid, &str, AcademicStatus)> = subject_results
            .iter()
            .map(|s| (s.subject_id, s.subject_code.as_str(), s.status))
            .collect();
        let (status, failed_subjects_count, is_resit_eligible) =
            AcademicCalculationEngine::evaluate_overall_student_status(
                &status_inputs,
                overall_percentage,
                &policy,
            );
        let eval = policy.evaluate_percentage(overall_percentage);
        let gpa = if policy.gpa_enabled {
            Some(weighted_gpa(
                subject_results
                    .iter()
                    .filter(|subject| subject.counts_in_gpa)
                    .map(|subject| (subject.percentage, subject.credit_hours)),
                &policy,
                eval.grade_points,
            ))
        } else {
            None
        };

        Ok(StudentTermReportCard {
            student_id,
            student_name,
            student_name_ar,
            student_number,
            section_id: resolved_section_id,
            section_name,
            section_name_ar,
            period_id,
            period_name,
            subjects: subject_results,
            total_score,
            max_possible_score,
            overall_percentage,
            overall_letter_grade: (status != AcademicStatus::Incomplete)
                .then_some(eval.letter_grade),
            overall_letter_grade_ar: (status != AcademicStatus::Incomplete)
                .then_some(eval.letter_grade_ar),
            gpa: (status != AcademicStatus::Incomplete)
                .then_some(gpa)
                .flatten(),
            rank_in_class: None,
            rank_in_grade: None,
            percentile_in_class: None,
            percentile_in_grade: None,
            total_students_in_class: 0,
            total_students_in_grade: 0,
            failed_subjects_count,
            is_resit_eligible,
            policy_version: policy.policy_version,
            status,
            calculated_at: Utc::now(),
        })
    }

    /// Calculate comprehensive student annual report card
    pub async fn calculate_student_annual_report_card(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        student_id: Uuid,
        calendar_id: Uuid,
        section_id: Option<Uuid>,
        policy: Option<AcademicPolicy>,
    ) -> Result<StudentAnnualReportCard, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeRead,
        )
        .await?;

        if let Some(snapshot_repo) = &self.result_snapshot_repo {
            let result_key = format!("annual:{calendar_id}");
            if let Some(snap) = snapshot_repo
                .find_latest_for_learner_key(org_id, student_id, &result_key)
                .await?
                && snap.is_finalized()
                && let Ok(card) = serde_json::from_value::<StudentAnnualReportCard>(snap.payload)
                && section_id.is_none_or(|sid| card.section_id == sid)
            {
                return Ok(card);
            }
        }

        let policy = self
            .resolve_policy_for_section(org_id, policy, section_id)
            .await?;

        if let Some(student_repo) = &self.student_repo {
            let student = student_repo
                .find_by_id(student_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
            if student.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
        }

        let (year_name, term_periods) = if let Some(pr) = &self.period_repo {
            let all_periods = pr.find_by_year(calendar_id).await?;
            let annual_ids: std::collections::HashSet<Uuid> = all_periods
                .iter()
                .filter(|p| p.org_id == org_id && p.period_type.is_annual())
                .map(|p| p.id)
                .collect();
            let mut terms: Vec<_> = all_periods
                .into_iter()
                .filter(|p| {
                    p.org_id == org_id
                        && p.period_type.is_term()
                        && p.parent_id.is_none_or(|pid| annual_ids.contains(&pid))
                })
                .collect();
            terms.sort_by_key(|p| p.sort_order.unwrap_or(i32::MAX));

            let yr_name = if let Some(yr) = &self.year_repo {
                let year = yr
                    .find_by_id(calendar_id)
                    .await?
                    .ok_or_else(|| DomainError::NotFound("Academic calendar not found".into()))?;
                if year.org_id != org_id {
                    return Err(DomainError::Unauthorized("Organization mismatch".into()));
                }
                year.name
            } else {
                "Academic Year".into()
            };
            (yr_name, terms)
        } else {
            ("Academic Year".into(), vec![])
        };

        let mut term_cards = Vec::with_capacity(term_periods.len());
        for term in &term_periods {
            term_cards.push(
                self.calculate_student_term_report_card(
                    ctx,
                    org_id,
                    student_id,
                    term.id,
                    section_id,
                    Some(policy.clone()),
                )
                .await?,
            );
        }

        let student_name = term_cards
            .first()
            .map(|card| card.student_name.clone())
            .unwrap_or_else(|| "Student".into());
        let student_name_ar = term_cards
            .first()
            .and_then(|card| card.student_name_ar.clone());
        let student_number = term_cards
            .iter()
            .find_map(|card| card.student_number.clone());
        let resolved_section_id = section_id
            .or_else(|| term_cards.first().map(|card| card.section_id))
            .unwrap_or_else(Uuid::nil);
        let section_name = term_cards
            .first()
            .map(|card| card.section_name.clone())
            .unwrap_or_else(|| "Section".into());
        let section_name_ar = term_cards
            .first()
            .and_then(|card| card.section_name_ar.clone());

        // Match subjects while preserving the organization's configured subject order
        let subjects_by_id: HashMap<Uuid, orbis_domain::entities::subject::Subject> = self
            .subject_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .map(|s| (s.id, s))
            .collect();

        let mut subject_map: HashMap<Uuid, Vec<Option<SubjectTermResult>>> = HashMap::new();
        for (term_index, card) in term_cards.iter().enumerate() {
            for subject in &card.subjects {
                let results = subject_map
                    .entry(subject.subject_id)
                    .or_insert_with(|| vec![None; term_periods.len()]);
                results[term_index] = Some(subject.clone());
            }
        }

        let default_term_weight = if term_periods.is_empty() {
            Decimal::ZERO
        } else {
            policy.annual_max_score / Decimal::from(term_periods.len())
        };
        let mut annual_subjects = Vec::with_capacity(subject_map.len());
        for (subject_id, results) in subject_map {
            let (code, name, name_ar, credit) = if let Some(r) = results.iter().flatten().next() {
                (
                    r.subject_code.clone(),
                    r.subject_name.clone(),
                    r.subject_name_ar.clone(),
                    r.credit_hours,
                )
            } else {
                ("SUBJ".into(), "Subject".into(), None, Decimal::ONE)
            };

            let term_inputs = term_periods
                .iter()
                .enumerate()
                .map(|(idx, period)| {
                    let weight = policy.term_weights.get(idx).cloned().unwrap_or_else(|| {
                        orbis_domain::entities::entity_profile::TermWeightConfig {
                            code: period
                                .code
                                .clone()
                                .unwrap_or_else(|| format!("T{}", idx + 1)),
                            name: period.name.clone(),
                            name_ar: period
                                .name_ar
                                .clone()
                                .unwrap_or_else(|| period.name.clone()),
                            weight: default_term_weight,
                            is_optional: false,
                        }
                    });
                    (Some(period.id), weight, results.get(idx).cloned().flatten())
                })
                .collect();
            let annual_res = AcademicCalculationEngine::calculate_subject_annual_result_multi_term(
                subject_id,
                code,
                name,
                name_ar,
                credit,
                term_inputs,
                &policy,
            )?;
            annual_subjects.push(annual_res);
        }
        annual_subjects.sort_by(|left, right| {
            subject_sort_key(subjects_by_id.get(&left.subject_id))
                .cmp(&subject_sort_key(subjects_by_id.get(&right.subject_id)))
                .then_with(|| left.subject_name.cmp(&right.subject_name))
        });

        AcademicCalculationEngine::apply_grace_marks_to_annual_results(
            &mut annual_subjects,
            &policy,
        );

        let counted_subjects: Vec<_> = annual_subjects
            .iter()
            .filter(|subject| subject.counts_in_total)
            .collect();
        let total_score: Decimal = counted_subjects.iter().map(|s| s.annual_total).sum();
        let max_possible_score: Decimal = counted_subjects.iter().map(|s| s.annual_max).sum();
        let raw_pct = if max_possible_score > Decimal::ZERO {
            (total_score / max_possible_score) * Decimal::from(100)
        } else {
            Decimal::ZERO
        };
        let overall_percentage =
            apply_rounding(raw_pct, policy.rounding_mode, policy.decimal_places);

        let status_inputs: Vec<(Uuid, &str, AcademicStatus)> = annual_subjects
            .iter()
            .map(|s| (s.subject_id, s.subject_code.as_str(), s.status))
            .collect();
        let (status, failed_subjects_count, is_resit_eligible) =
            AcademicCalculationEngine::evaluate_overall_student_status(
                &status_inputs,
                overall_percentage,
                &policy,
            );
        let eval = policy.evaluate_percentage(overall_percentage);
        let cumulative_gpa = if policy.gpa_enabled {
            Some(weighted_gpa(
                annual_subjects
                    .iter()
                    .filter(|subject| subject.counts_in_gpa)
                    .map(|subject| (subject.percentage, subject.credit_hours)),
                &policy,
                eval.grade_points,
            ))
        } else {
            None
        };

        Ok(StudentAnnualReportCard {
            student_id,
            student_name,
            student_name_ar,
            student_number,
            section_id: resolved_section_id,
            section_name,
            section_name_ar,
            calendar_id,
            academic_calendar_name: year_name,
            subjects: annual_subjects,
            total_score,
            max_possible_score,
            overall_percentage,
            overall_letter_grade: (status != AcademicStatus::Incomplete)
                .then_some(eval.letter_grade),
            overall_letter_grade_ar: (status != AcademicStatus::Incomplete)
                .then_some(eval.letter_grade_ar),
            cumulative_gpa: (status != AcademicStatus::Incomplete)
                .then_some(cumulative_gpa)
                .flatten(),
            rank_in_class: None,
            rank_in_grade: None,
            percentile_in_class: None,
            percentile_in_grade: None,
            total_students_in_class: 0,
            total_students_in_grade: 0,
            failed_subjects_count,
            is_resit_eligible,
            policy_version: policy.policy_version,
            status,
            calculated_at: Utc::now(),
        })
    }

    /// Calculate class term results with rankings
    pub async fn calculate_class_term_report_cards(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        section_id: Uuid,
        period_id: Uuid,
        policy: Option<AcademicPolicy>,
    ) -> Result<Vec<StudentTermReportCard>, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeRead,
        )
        .await?;

        let policy = self
            .resolve_policy_for_section(org_id, policy, Some(section_id))
            .await?;

        let valid_period_ids = self.resolve_period_lineage(org_id, period_id).await?;
        let enrollments = if let Some(er) = &self.enrollment_repo {
            let mut seen_students = std::collections::HashSet::new();
            er.find_by_section(section_id)
                .await?
                .into_iter()
                .filter(|en| {
                    en.org_id == org_id
                        && valid_period_ids.contains(&en.period_id)
                        && matches!(
                            en.status,
                            EnrollmentStatus::Active | EnrollmentStatus::PendingApproval
                        )
                        && seen_students.insert(en.student_id)
                })
                .collect()
        } else {
            vec![]
        };

        // Pre-fetch period, section, subjects, schemes, and grades ONCE for the entire class (eliminates N+1)
        let (period_name, period_state, child_periods) = if let Some(pr) = &self.period_repo {
            let p = pr.find_by_id(period_id).await?.ok_or_else(|| {
                DomainError::NotFound(format!("Academic period {} not found", period_id))
            })?;
            if p.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            let all_year_periods = pr.find_by_year(p.year_id).await?;
            let children = collect_descendant_periods(&all_year_periods, org_id, period_id);
            (p.name, p.state, children)
        } else {
            (
                "Term Period".to_string(),
                AcademicPeriodState::ActiveTeaching,
                vec![],
            )
        };

        let (section_name, section_name_ar) = if let Some(cr) = &self.section_repo {
            let section = cr
                .find_by_id(section_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Section not found".into()))?;
            if section.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            (section.name, section.name_ar)
        } else {
            ("Section".to_string(), None)
        };

        let student_ids = enrollments
            .iter()
            .map(|enrollment| enrollment.student_id)
            .collect::<Vec<_>>();

        let locked_term_by_learner: HashMap<Uuid, StudentTermReportCard> =
            if let Some(snapshot_repo) = &self.result_snapshot_repo {
                snapshot_repo
                    .find_latest_for_scope(org_id, Some(period_id), None, "period_report_card")
                    .await?
                    .into_iter()
                    .filter(|s| s.is_finalized())
                    .filter_map(|s| {
                        serde_json::from_value::<StudentTermReportCard>(s.payload)
                            .ok()
                            .filter(|card| card.section_id == section_id)
                            .map(|card| (s.learner_id, card))
                    })
                    .collect()
            } else {
                HashMap::new()
            };

        let student_details: HashMap<Uuid, StudentDetail> = if let Some(repo) = &self.student_repo {
            repo.find_details_by_ids(&student_ids)
                .await?
                .into_iter()
                .map(|detail| (detail.student.id, detail))
                .collect()
        } else {
            HashMap::new()
        };

        // Fast-path: when every enrolled student already has a finalized snapshot,
        // return frozen cards immediately without querying subjects, schemes, or grades.
        if !enrollments.is_empty()
            && enrollments
                .iter()
                .all(|en| locked_term_by_learner.contains_key(&en.student_id))
        {
            let mut fast_cards: Vec<StudentTermReportCard> = enrollments
                .iter()
                .filter_map(|en| {
                    let mut card = locked_term_by_learner.get(&en.student_id)?.clone();
                    if card.student_name_ar.is_none()
                        && let Some(detail) = student_details.get(&en.student_id)
                    {
                        card.student_name_ar = detail.person.full_name_ar();
                    }
                    Some(card)
                })
                .collect();
            let student_sort = self.resolve_student_sort(org_id).await;
            fast_cards.sort_by(|a, b| {
                compare_student_details(
                    a.student_id,
                    a.student_number.as_deref(),
                    student_details.get(&a.student_id),
                    b.student_id,
                    b.student_number.as_deref(),
                    student_details.get(&b.student_id),
                    &student_sort,
                )
            });
            return Ok(fast_cards);
        }

        let subjects_by_id: HashMap<Uuid, orbis_domain::entities::subject::Subject> = self
            .subject_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .map(|s| (s.id, s))
            .collect();

        let mut section_subjects = select_period_offerings(
            self.section_subject_repo
                .find_by_section(section_id)
                .await?,
            org_id,
            &valid_period_ids,
        );
        sort_section_subjects_by_catalog(&mut section_subjects, &subjects_by_id);
        let grade_period_ids = std::iter::once(period_id)
            .chain(child_periods.iter().map(|period| period.id))
            .collect::<Vec<_>>();
        let org_schemes = self.scheme_repo.find_by_org(org_id).await?;
        let schemes_by_id = org_schemes
            .iter()
            .map(|scheme| (scheme.id, scheme.clone()))
            .collect::<HashMap<_, _>>();
        let monthly_fallback_max = resolve_scheme_for_period(
            child_periods
                .iter()
                .find(|c| !c.is_term_final_exam() && !c.is_resit_exam()),
            None,
            &org_schemes,
        )
        .map(|s| s.max_score)
        .filter(|max| *max > Decimal::ZERO);

        struct CachedSubjectData {
            subject_id: Uuid,
            subject_code: String,
            subject_name: String,
            subject_name_ar: Option<String>,
            credit_units: Decimal,
            scheme_max: Option<Decimal>,
            grades_by_student: HashMap<Uuid, Vec<Grade>>,
        }

        let mut cached_subjects = Vec::with_capacity(section_subjects.len());

        for cs in &section_subjects {
            let subject = match subjects_by_id.get(&cs.subject_id) {
                Some(s) => Some(s.clone()),
                None => self
                    .subject_repo
                    .find_by_id(cs.subject_id)
                    .await?
                    .filter(|subject| subject.org_id == org_id),
            };
            let (subject_code, subject_name, subject_name_ar, credit_units) = match &subject {
                Some(s) => (
                    s.code.clone(),
                    s.name.clone(),
                    s.name_ar.clone(),
                    s.credit_units.unwrap_or(Decimal::ONE),
                ),
                None => (
                    "SUBJ".to_string(),
                    "Subject".to_string(),
                    None,
                    Decimal::ONE,
                ),
            };
            let scheme_max = cs
                .scheme_id
                .map(|id| {
                    schemes_by_id
                        .get(&id)
                        .map(|scheme| scheme.max_score)
                        .ok_or_else(|| {
                            DomainError::BusinessRule(
                                "Section subject references an unavailable assessment scheme"
                                    .into(),
                            )
                        })
                })
                .transpose()?
                .filter(|max| *max > Decimal::ZERO)
                .or(monthly_fallback_max);
            let all_subj_grades = self
                .grade_repo
                .find_by_org_section_subject_and_students(
                    org_id,
                    cs.id,
                    &student_ids,
                    &grade_period_ids,
                )
                .await?;
            let mut grades_by_student: HashMap<Uuid, Vec<Grade>> = HashMap::new();
            for g in all_subj_grades {
                grades_by_student.entry(g.student_id).or_default().push(g);
            }
            cached_subjects.push(CachedSubjectData {
                subject_id: cs.subject_id,
                subject_code,
                subject_name,
                subject_name_ar,
                credit_units,
                scheme_max,
                grades_by_student,
            });
        }

        let mut cards = Vec::with_capacity(enrollments.len());
        for en in &enrollments {
            let (student_name, student_name_ar, student_number) = if self.student_repo.is_some() {
                match student_details.get(&en.student_id) {
                    Some(detail) if !detail.student.is_deleted => (
                        detail.person.full_name(),
                        detail.person.full_name_ar(),
                        Some(detail.student.student_number.clone()),
                    ),
                    _ => continue,
                }
            } else {
                ("Student".to_string(), None, Some(en.student_number.clone()))
            };

            let mut subject_results = Vec::with_capacity(cached_subjects.len());
            for subj in &cached_subjects {
                let student_grades = subj
                    .grades_by_student
                    .get(&en.student_id)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);

                let (monthly_results, term_final_exam, term_final_exam_max, exam_entry_status) =
                    resolve_term_subject_inputs(
                        student_grades,
                        period_id,
                        &period_name,
                        &child_periods,
                        subj.scheme_max,
                        policy.term_aggregation_strategy,
                    )?;

                let mut res =
                    AcademicCalculationEngine::calculate_subject_term_result_with_exam_status(
                        subj.subject_id,
                        subj.subject_code.clone(),
                        subj.subject_name.clone(),
                        subj.subject_name_ar.clone(),
                        subj.credit_units,
                        monthly_results,
                        term_final_exam,
                        term_final_exam_max,
                        exam_entry_status,
                        &policy,
                    )?;
                if let Some(resit_grade) =
                    resolve_resit_grade(student_grades, period_id, &child_periods)
                {
                    AcademicCalculationEngine::apply_resit_result_to_term(
                        &mut res,
                        resit_grade.score,
                        resit_grade.max_score,
                        resit_grade.is_absent || resit_grade.is_deprived,
                        &policy,
                    );
                }
                subject_results.push(res);
            }

            AcademicCalculationEngine::apply_grace_marks_to_term_results(
                &mut subject_results,
                &policy,
            );

            let term_is_in_progress = !matches!(
                period_state,
                AcademicPeriodState::Closed | AcademicPeriodState::Archived
            );
            let class_has_final_exams = subject_results.iter().any(|s| s.term_final_exam.is_some());
            let counted_subjects: Vec<&SubjectTermResult> = subject_results
                .iter()
                .filter(|s| {
                    s.counts_in_total
                        && (!term_is_in_progress
                            || s.term_final_exam.is_some()
                            || s.monthly_contribution > Decimal::ZERO)
                })
                .collect();
            let total_score: Decimal = counted_subjects.iter().map(|s| s.term_total).sum();
            let max_possible_score: Decimal = counted_subjects
                .iter()
                .map(|s| {
                    if term_is_in_progress
                        && !class_has_final_exams
                        && s.term_final_exam.is_none()
                        && policy.coursework_max_score > Decimal::ZERO
                    {
                        policy.coursework_max_score
                    } else {
                        s.term_max
                    }
                })
                .sum();
            let raw_pct = if max_possible_score > Decimal::ZERO {
                (total_score / max_possible_score) * Decimal::from(100)
            } else {
                Decimal::ZERO
            };
            let overall_percentage =
                apply_rounding(raw_pct, policy.rounding_mode, policy.decimal_places);
            let overall_eval = policy.evaluate_percentage(overall_percentage);
            let gpa = if policy.gpa_enabled {
                let gpa_subjects: Vec<&SubjectTermResult> =
                    subject_results.iter().filter(|s| s.counts_in_gpa).collect();
                let total_credits: Decimal = gpa_subjects.iter().map(|s| s.credit_hours).sum();
                if total_credits > Decimal::ZERO {
                    let weighted_pts: Decimal = gpa_subjects
                        .iter()
                        .map(|s| {
                            policy.evaluate_percentage(s.percentage).grade_points * s.credit_hours
                        })
                        .sum();
                    Some(apply_rounding(
                        weighted_pts / total_credits,
                        policy.rounding_mode,
                        policy.decimal_places,
                    ))
                } else {
                    Some(overall_eval.grade_points)
                }
            } else {
                None
            };

            let status_inputs: Vec<(Uuid, &str, AcademicStatus)> = subject_results
                .iter()
                .map(|s| (s.subject_id, s.subject_code.as_str(), s.status))
                .collect();
            let (overall_status, failed_subjects_count, is_resit_eligible) =
                AcademicCalculationEngine::evaluate_overall_student_status(
                    &status_inputs,
                    overall_percentage,
                    &policy,
                );

            cards.push(StudentTermReportCard {
                student_id: en.student_id,
                student_name,
                student_name_ar,
                student_number,
                section_id,
                section_name: section_name.clone(),
                section_name_ar: section_name_ar.clone(),
                period_id,
                period_name: period_name.clone(),
                subjects: subject_results,
                total_score,
                max_possible_score,
                overall_percentage,
                overall_letter_grade: (overall_status != AcademicStatus::Incomplete)
                    .then_some(overall_eval.letter_grade),
                overall_letter_grade_ar: (overall_status != AcademicStatus::Incomplete)
                    .then_some(overall_eval.letter_grade_ar),
                gpa: (overall_status != AcademicStatus::Incomplete)
                    .then_some(gpa)
                    .flatten(),
                rank_in_class: None,
                rank_in_grade: None,
                percentile_in_class: None,
                percentile_in_grade: None,
                total_students_in_class: 0,
                total_students_in_grade: 0,
                failed_subjects_count,
                is_resit_eligible,
                policy_version: policy.policy_version,
                status: overall_status,
                calculated_at: chrono::Utc::now(),
            });
        }

        let total_students = cards.len();
        if !cards.is_empty() {
            let scores: Vec<(Uuid, Decimal)> = cards
                .iter()
                .filter(|card| card.status != AcademicStatus::Incomplete)
                .map(|c| {
                    let score = if c.max_possible_score > Decimal::ZERO {
                        (c.total_score / c.max_possible_score) * Decimal::from(100)
                    } else {
                        c.overall_percentage
                    };
                    (c.student_id, score)
                })
                .collect();
            let rank_map: HashMap<Uuid, u32> = if policy.ranking_enabled {
                AcademicCalculationEngine::compute_rankings(&scores, policy.tie_policy)
                    .into_iter()
                    .filter_map(|(id, r)| r.round().to_u32().map(|v| (id, v)))
                    .collect()
            } else {
                HashMap::new()
            };
            let percentile_map: HashMap<Uuid, Decimal> = if policy.percentile_ranking_enabled {
                AcademicCalculationEngine::compute_percentile_ranks(&scores, &policy)
                    .into_iter()
                    .collect()
            } else {
                HashMap::new()
            };

            for c in &mut cards {
                if let Some(r) = rank_map.get(&c.student_id) {
                    if let Some(max_r) = policy.max_displayed_rank {
                        if *r <= max_r {
                            c.rank_in_class = Some(*r);
                        }
                    } else {
                        c.rank_in_class = Some(*r);
                    }
                }
                if let Some(pct) = percentile_map.get(&c.student_id) {
                    c.percentile_in_class = Some(*pct);
                }
                c.total_students_in_class = total_students;
            }
        }

        let student_sort = self.resolve_student_sort(org_id).await;
        cards.sort_by(|a, b| {
            compare_student_details(
                a.student_id,
                a.student_number.as_deref(),
                student_details.get(&a.student_id),
                b.student_id,
                b.student_number.as_deref(),
                student_details.get(&b.student_id),
                &student_sort,
            )
        });

        for card in &mut cards {
            if let Some(frozen) = locked_term_by_learner.get(&card.student_id) {
                let mut localized = frozen.clone();
                if localized.student_name_ar.is_none() {
                    localized.student_name_ar = card.student_name_ar.clone();
                }
                *card = localized;
            }
        }

        Ok(cards)
    }

    /// Calculate class annual results with rankings in batch (eliminates N+1 student queries
    /// and supports arbitrary N-term structures from Entity Profile).
    pub async fn calculate_class_annual_report_cards(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        section_id: Uuid,
        calendar_id: Uuid,
        policy: Option<AcademicPolicy>,
    ) -> Result<Vec<StudentAnnualReportCard>, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeRead,
        )
        .await?;

        let policy = self
            .resolve_policy_for_section(org_id, policy, Some(section_id))
            .await?;

        let all_year_periods = if let Some(pr) = &self.period_repo {
            pr.find_by_year(calendar_id)
                .await?
                .into_iter()
                .filter(|period| period.org_id == org_id)
                .collect()
        } else {
            vec![]
        };
        let year_period_ids: std::collections::HashSet<Uuid> =
            all_year_periods.iter().map(|p| p.id).collect();

        // Collect all top-level terms in this academic year (supports 1, 2, 3, 4, or N terms,
        // including calendars where terms sit under an Annual root period).
        let annual_ids: std::collections::HashSet<Uuid> = all_year_periods
            .iter()
            .filter(|p| p.period_type.is_annual())
            .map(|p| p.id)
            .collect();
        let mut term_periods: Vec<AcademicPeriod> = all_year_periods
            .into_iter()
            .filter(|p| {
                p.period_type.is_term() && p.parent_id.is_none_or(|pid| annual_ids.contains(&pid))
            })
            .collect();
        term_periods.sort_by_key(|p| p.sort_order.unwrap_or(i32::MAX));

        let year_name = if let Some(yr) = &self.year_repo {
            let year = yr
                .find_by_id(calendar_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Academic calendar not found".into()))?;
            if year.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            year.name
        } else {
            "Academic Year".to_string()
        };

        let (section_name, section_name_ar) = if let Some(cr) = &self.section_repo {
            let section = cr
                .find_by_id(section_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Section not found".into()))?;
            if section.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            (section.name, section.name_ar)
        } else {
            ("Section".to_string(), None)
        };

        let enrollments = if let Some(er) = &self.enrollment_repo {
            let mut seen_students = std::collections::HashSet::new();
            er.find_by_section(section_id)
                .await?
                .into_iter()
                .filter(|en| {
                    en.org_id == org_id
                        && (year_period_ids.is_empty() || year_period_ids.contains(&en.period_id))
                        && matches!(
                            en.status,
                            EnrollmentStatus::Active | EnrollmentStatus::PendingApproval
                        )
                        && seen_students.insert(en.student_id)
                })
                .collect()
        } else {
            vec![]
        };

        let student_ids = enrollments
            .iter()
            .map(|enrollment| enrollment.student_id)
            .collect::<Vec<_>>();

        let locked_annual_by_learner: HashMap<Uuid, StudentAnnualReportCard> =
            if let Some(snapshot_repo) = &self.result_snapshot_repo {
                snapshot_repo
                    .find_latest_for_scope(org_id, None, Some(calendar_id), "annual_report_card")
                    .await?
                    .into_iter()
                    .filter(|s| s.is_finalized())
                    .filter_map(|s| {
                        serde_json::from_value::<StudentAnnualReportCard>(s.payload)
                            .ok()
                            .filter(|card| card.section_id == section_id)
                            .map(|card| (s.learner_id, card))
                    })
                    .collect()
            } else {
                HashMap::new()
            };

        let student_details: HashMap<Uuid, StudentDetail> = if let Some(repo) = &self.student_repo {
            repo.find_details_by_ids(&student_ids)
                .await?
                .into_iter()
                .map(|detail| (detail.student.id, detail))
                .collect()
        } else {
            HashMap::new()
        };

        // Fast-path: when every enrolled student already has a finalized annual snapshot,
        // return frozen cards immediately without recalculating term cards or subjects.
        if !enrollments.is_empty()
            && enrollments
                .iter()
                .all(|en| locked_annual_by_learner.contains_key(&en.student_id))
        {
            let mut fast_cards: Vec<StudentAnnualReportCard> = enrollments
                .iter()
                .filter_map(|en| {
                    let mut card = locked_annual_by_learner.get(&en.student_id)?.clone();
                    if card.student_name_ar.is_none()
                        && let Some(detail) = student_details.get(&en.student_id)
                    {
                        card.student_name_ar = detail.person.full_name_ar();
                    }
                    Some(card)
                })
                .collect();
            let student_sort = self.resolve_student_sort(org_id).await;
            fast_cards.sort_by(|a, b| {
                compare_student_details(
                    a.student_id,
                    a.student_number.as_deref(),
                    student_details.get(&a.student_id),
                    b.student_id,
                    b.student_number.as_deref(),
                    student_details.get(&b.student_id),
                    &student_sort,
                )
            });
            return Ok(fast_cards);
        }

        // Pre-compute each term's class report cards ONCE per term (O(terms) instead of O(students * terms))
        let mut term_cards_by_term: Vec<(AcademicPeriod, HashMap<Uuid, StudentTermReportCard>)> =
            Vec::with_capacity(term_periods.len());
        for term in term_periods {
            let term_cards = self
                .calculate_class_term_report_cards(
                    ctx,
                    org_id,
                    section_id,
                    term.id,
                    Some(policy.clone()),
                )
                .await?;
            let by_student: HashMap<Uuid, StudentTermReportCard> =
                term_cards.into_iter().map(|c| (c.student_id, c)).collect();
            term_cards_by_term.push((term, by_student));
        }

        let mut cards = Vec::with_capacity(enrollments.len());
        let term_count = term_cards_by_term.len().max(1);
        let default_equal_weight = policy.annual_max_score / Decimal::from(term_count);

        for en in &enrollments {
            let (student_name, student_name_ar, student_number) = if self.student_repo.is_some() {
                match student_details.get(&en.student_id) {
                    Some(detail) if !detail.student.is_deleted => (
                        detail.person.full_name(),
                        detail.person.full_name_ar(),
                        Some(detail.student.student_number.clone()),
                    ),
                    _ => continue,
                }
            } else {
                ("Student".to_string(), None, Some(en.student_number.clone()))
            };

            // Collect ordered unique subjects appearing across any term for this student
            let mut subject_order: Vec<Uuid> = Vec::new();
            let mut subject_meta: HashMap<Uuid, (String, String, Option<String>, Decimal)> =
                HashMap::new();
            for (_, by_student) in &term_cards_by_term {
                if let Some(tcard) = by_student.get(&en.student_id) {
                    for s in &tcard.subjects {
                        if !subject_meta.contains_key(&s.subject_id) {
                            subject_order.push(s.subject_id);
                            subject_meta.insert(
                                s.subject_id,
                                (
                                    s.subject_code.clone(),
                                    s.subject_name.clone(),
                                    s.subject_name_ar.clone(),
                                    s.credit_hours,
                                ),
                            );
                        }
                    }
                }
            }

            let mut annual_subjects = Vec::with_capacity(subject_order.len());
            for subj_id in subject_order {
                let (subj_code, subj_name, subj_name_ar, credit_hours) =
                    subject_meta.remove(&subj_id).unwrap();

                let mut term_inputs = Vec::with_capacity(term_cards_by_term.len());
                for (idx, (term_period, by_student)) in term_cards_by_term.iter().enumerate() {
                    let term_has_grades = by_student.values().any(|tc| {
                        tc.total_score > Decimal::ZERO
                            || tc.subjects.iter().any(|s| s.term_final_exam.is_some())
                    });
                    let term_unstarted = !term_has_grades
                        && !matches!(
                            term_period.state,
                            AcademicPeriodState::Closed | AcademicPeriodState::Archived
                        );
                    let mut weight_cfg =
                        policy.term_weights.get(idx).cloned().unwrap_or_else(|| {
                            orbis_domain::entities::entity_profile::TermWeightConfig {
                                code: term_period
                                    .code
                                    .clone()
                                    .unwrap_or_else(|| format!("T{}", idx + 1)),
                                name: term_period.name.clone(),
                                name_ar: term_period
                                    .name_ar
                                    .clone()
                                    .unwrap_or_else(|| term_period.name.clone()),
                                weight: default_equal_weight,
                                is_optional: false,
                            }
                        });
                    if term_unstarted {
                        weight_cfg.is_optional = true;
                    }
                    let subj_term_res = by_student
                        .get(&en.student_id)
                        .and_then(|tc| tc.subjects.iter().find(|s| s.subject_id == subj_id))
                        .cloned();
                    term_inputs.push((Some(term_period.id), weight_cfg, subj_term_res));
                }

                let annual_subj =
                    AcademicCalculationEngine::calculate_subject_annual_result_multi_term(
                        subj_id,
                        subj_code,
                        subj_name,
                        subj_name_ar,
                        credit_hours,
                        term_inputs,
                        &policy,
                    )?;
                annual_subjects.push(annual_subj);
            }

            AcademicCalculationEngine::apply_grace_marks_to_annual_results(
                &mut annual_subjects,
                &policy,
            );

            let counted: Vec<_> = annual_subjects
                .iter()
                .filter(|s| {
                    s.counts_in_total
                        && (s.annual_total > Decimal::ZERO
                            || s.status != AcademicStatus::Incomplete)
                })
                .collect();
            let total_score: Decimal = counted.iter().map(|s| s.annual_total).sum();
            let max_possible_score: Decimal = counted.iter().map(|s| s.annual_max).sum();
            let raw_pct = if max_possible_score > Decimal::ZERO {
                (total_score / max_possible_score) * Decimal::from(100)
            } else {
                Decimal::ZERO
            };
            let overall_percentage =
                apply_rounding(raw_pct, policy.rounding_mode, policy.decimal_places);
            let eval = policy.evaluate_percentage(overall_percentage);

            let cumulative_gpa = if policy.gpa_enabled {
                let gpa_subjs: Vec<_> =
                    annual_subjects.iter().filter(|s| s.counts_in_gpa).collect();
                let total_credits: Decimal = gpa_subjs.iter().map(|s| s.credit_hours).sum();
                if total_credits > Decimal::ZERO {
                    let weighted_pts: Decimal = gpa_subjs
                        .iter()
                        .map(|s| {
                            policy.evaluate_percentage(s.percentage).grade_points * s.credit_hours
                        })
                        .sum();
                    Some(apply_rounding(
                        weighted_pts / total_credits,
                        policy.rounding_mode,
                        policy.decimal_places,
                    ))
                } else {
                    Some(eval.grade_points)
                }
            } else {
                None
            };

            let status_inputs: Vec<(Uuid, &str, AcademicStatus)> = annual_subjects
                .iter()
                .map(|s| (s.subject_id, s.subject_code.as_str(), s.status))
                .collect();
            let (status, failed_subjects_count, is_resit_eligible) =
                AcademicCalculationEngine::evaluate_overall_student_status(
                    &status_inputs,
                    overall_percentage,
                    &policy,
                );

            cards.push(StudentAnnualReportCard {
                student_id: en.student_id,
                student_name,
                student_name_ar,
                student_number,
                section_id,
                section_name: section_name.clone(),
                section_name_ar: section_name_ar.clone(),
                calendar_id,
                academic_calendar_name: year_name.clone(),
                subjects: annual_subjects,
                total_score,
                max_possible_score,
                overall_percentage,
                overall_letter_grade: (status != AcademicStatus::Incomplete)
                    .then_some(eval.letter_grade),
                overall_letter_grade_ar: (status != AcademicStatus::Incomplete)
                    .then_some(eval.letter_grade_ar),
                cumulative_gpa: (status != AcademicStatus::Incomplete)
                    .then_some(cumulative_gpa)
                    .flatten(),
                rank_in_class: None,
                rank_in_grade: None,
                percentile_in_class: None,
                percentile_in_grade: None,
                total_students_in_class: 0,
                total_students_in_grade: 0,
                failed_subjects_count,
                is_resit_eligible,
                policy_version: policy.policy_version,
                status,
                calculated_at: Utc::now(),
            });
        }

        let total_students = cards.len();
        if !cards.is_empty() {
            let scores: Vec<(Uuid, Decimal)> = cards
                .iter()
                .filter(|card| card.status != AcademicStatus::Incomplete)
                .map(|c| {
                    let score = if c.max_possible_score > Decimal::ZERO {
                        (c.total_score / c.max_possible_score) * Decimal::from(100)
                    } else {
                        c.overall_percentage
                    };
                    (c.student_id, score)
                })
                .collect();
            let rank_map: HashMap<Uuid, u32> = if policy.ranking_enabled {
                AcademicCalculationEngine::compute_rankings(&scores, policy.tie_policy)
                    .into_iter()
                    .filter_map(|(id, r)| r.round().to_u32().map(|v| (id, v)))
                    .collect()
            } else {
                HashMap::new()
            };
            let percentile_map: HashMap<Uuid, Decimal> = if policy.percentile_ranking_enabled {
                AcademicCalculationEngine::compute_percentile_ranks(&scores, &policy)
                    .into_iter()
                    .collect()
            } else {
                HashMap::new()
            };

            for c in &mut cards {
                if let Some(r) = rank_map.get(&c.student_id) {
                    if let Some(max_r) = policy.max_displayed_rank {
                        if *r <= max_r {
                            c.rank_in_class = Some(*r);
                        }
                    } else {
                        c.rank_in_class = Some(*r);
                    }
                }
                if let Some(pct) = percentile_map.get(&c.student_id) {
                    c.percentile_in_class = Some(*pct);
                }
                c.total_students_in_class = total_students;
            }
        }

        let student_sort = self.resolve_student_sort(org_id).await;
        cards.sort_by(|a, b| {
            compare_student_details(
                a.student_id,
                a.student_number.as_deref(),
                student_details.get(&a.student_id),
                b.student_id,
                b.student_number.as_deref(),
                student_details.get(&b.student_id),
                &student_sort,
            )
        });

        if !locked_annual_by_learner.is_empty() {
            for card in &mut cards {
                if let Some(frozen) = locked_annual_by_learner.get(&card.student_id) {
                    let mut localized = frozen.clone();
                    if localized.student_name_ar.is_none() {
                        localized.student_name_ar = card.student_name_ar.clone();
                    }
                    *card = localized;
                }
            }
        }

        Ok(cards)
    }

    /// Calculate standalone monthly / sub-period report cards (كشف الشهر / شهادة الفترة)
    /// for an entire section in batch (zero N+1 grade queries).
    pub async fn calculate_class_period_report_cards(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        section_id: Uuid,
        period_id: Uuid,
        policy: Option<AcademicPolicy>,
    ) -> Result<Vec<StudentPeriodReportCard>, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeRead,
        )
        .await?;

        let policy = self
            .resolve_policy_for_section(org_id, policy, Some(section_id))
            .await?;
        let valid_period_ids = self.resolve_period_lineage(org_id, period_id).await?;
        let enrollments = if let Some(er) = &self.enrollment_repo {
            let mut seen = HashSet::new();
            er.find_by_section(section_id)
                .await?
                .into_iter()
                .filter(|en| {
                    en.org_id == org_id
                        && valid_period_ids.contains(&en.period_id)
                        && matches!(
                            en.status,
                            EnrollmentStatus::Active | EnrollmentStatus::PendingApproval
                        )
                        && seen.insert(en.student_id)
                })
                .collect()
        } else {
            vec![]
        };

        let (period_opt, period_code, period_name, period_name_ar) =
            if let Some(pr) = &self.period_repo {
                let p = pr.find_by_id(period_id).await?.ok_or_else(|| {
                    DomainError::NotFound(format!("Academic period {} not found", period_id))
                })?;
                if p.org_id != org_id {
                    return Err(DomainError::Unauthorized("Organization mismatch".into()));
                }
                let code = p.code.clone().unwrap_or_default();
                let name = p.name.clone();
                let name_ar = p.name_ar.clone();
                (Some(p), code, name, name_ar)
            } else {
                (None, String::new(), "Period".to_string(), None)
            };

        let (section_name, section_name_ar) = if let Some(cr) = &self.section_repo {
            let section = cr
                .find_by_id(section_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Section not found".into()))?;
            if section.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            (section.name, section.name_ar)
        } else {
            ("Section".to_string(), None)
        };

        let student_ids = enrollments
            .iter()
            .map(|enrollment| enrollment.student_id)
            .collect::<Vec<_>>();

        let locked_term_by_learner: HashMap<Uuid, StudentPeriodReportCard> =
            if let Some(snapshot_repo) = &self.result_snapshot_repo {
                snapshot_repo
                    .find_latest_for_scope(org_id, Some(period_id), None, "period_report_card")
                    .await?
                    .into_iter()
                    .filter(|s| s.is_finalized())
                    .filter_map(|s| {
                        serde_json::from_value::<StudentPeriodReportCard>(s.payload)
                            .ok()
                            .filter(|card| card.section_id == section_id)
                            .map(|card| (s.learner_id, card))
                    })
                    .collect()
            } else {
                HashMap::new()
            };

        let student_details: HashMap<Uuid, StudentDetail> = if let Some(repo) = &self.student_repo {
            repo.find_details_by_ids(&student_ids)
                .await?
                .into_iter()
                .map(|detail| (detail.student.id, detail))
                .collect()
        } else {
            HashMap::new()
        };

        // Fast-path: when every enrolled student already has a finalized snapshot,
        // return frozen cards immediately without querying subjects, schemes, or grades.
        if !enrollments.is_empty()
            && enrollments
                .iter()
                .all(|en| locked_term_by_learner.contains_key(&en.student_id))
        {
            let mut fast_cards: Vec<StudentPeriodReportCard> = enrollments
                .iter()
                .filter_map(|en| {
                    let mut card = locked_term_by_learner.get(&en.student_id)?.clone();
                    if card.student_name_ar.is_none()
                        && let Some(detail) = student_details.get(&en.student_id)
                    {
                        card.student_name_ar = detail.person.full_name_ar();
                    }
                    Some(card)
                })
                .collect();
            let student_sort = self.resolve_student_sort(org_id).await;
            fast_cards.sort_by(|a, b| {
                compare_student_details(
                    a.student_id,
                    a.student_number.as_deref(),
                    student_details.get(&a.student_id),
                    b.student_id,
                    b.student_number.as_deref(),
                    student_details.get(&b.student_id),
                    &student_sort,
                )
            });
            return Ok(fast_cards);
        }

        let subjects_by_id: HashMap<Uuid, orbis_domain::entities::subject::Subject> = self
            .subject_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .map(|s| (s.id, s))
            .collect();

        let mut section_subjects = select_period_offerings(
            self.section_subject_repo
                .find_by_section(section_id)
                .await?,
            org_id,
            &valid_period_ids,
        );
        sort_section_subjects_by_catalog(&mut section_subjects, &subjects_by_id);
        let org_schemes = self.scheme_repo.find_by_org(org_id).await?;
        let schemes_by_id = org_schemes
            .iter()
            .map(|scheme| (scheme.id, scheme.clone()))
            .collect::<HashMap<_, _>>();
        let default_period_scheme =
            resolve_scheme_for_period(period_opt.as_ref(), None, &org_schemes).cloned();

        struct CachedPeriodSubject {
            subject_id: Uuid,
            subject_code: String,
            subject_name: String,
            subject_name_ar: Option<String>,
            scheme: Option<AssessmentScheme>,
            grades_by_student: HashMap<Uuid, Vec<Grade>>,
        }

        let mut cached_subjects = Vec::with_capacity(section_subjects.len());

        for cs in &section_subjects {
            let subj = subjects_by_id.get(&cs.subject_id);
            let (subject_code, subject_name, subject_name_ar) = match subj {
                Some(s) => (s.code.clone(), s.name.clone(), s.name_ar.clone()),
                None => ("SUBJ".into(), "Subject".into(), None),
            };
            let scheme = match cs.scheme_id {
                Some(id) => Some(schemes_by_id.get(&id).cloned().ok_or_else(|| {
                    DomainError::BusinessRule(
                        "Section subject references an unavailable assessment scheme".into(),
                    )
                })?),
                None => default_period_scheme.clone(),
            };
            let all_grades = self
                .grade_repo
                .find_by_org_section_subject_and_students(org_id, cs.id, &student_ids, &[period_id])
                .await?;
            let mut grades_by_student: HashMap<Uuid, Vec<Grade>> = HashMap::new();
            for g in all_grades {
                grades_by_student.entry(g.student_id).or_default().push(g);
            }
            cached_subjects.push(CachedPeriodSubject {
                subject_id: cs.subject_id,
                subject_code,
                subject_name,
                subject_name_ar,
                scheme,
                grades_by_student,
            });
        }

        let mut cards = Vec::with_capacity(enrollments.len());

        for en in &enrollments {
            let (student_name, student_name_ar, student_number) = if self.student_repo.is_some() {
                match student_details.get(&en.student_id) {
                    Some(detail) if !detail.student.is_deleted => (
                        detail.person.full_name(),
                        detail.person.full_name_ar(),
                        Some(detail.student.student_number.clone()),
                    ),
                    _ => continue,
                }
            } else {
                ("Student".to_string(), None, Some(en.student_number.clone()))
            };

            let mut rows = Vec::with_capacity(cached_subjects.len());
            for subj in &cached_subjects {
                let s_grades = subj
                    .grades_by_student
                    .get(&en.student_id)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);

                let any_deprived = s_grades.iter().any(|g| g.is_deprived);
                let components: Vec<ComponentScore> = s_grades
                    .iter()
                    .filter(|g| !g.is_exempt)
                    .map(|g| ComponentScore {
                        code: g
                            .component_code
                            .clone()
                            .or_else(|| g.component_id.map(|cid| cid.to_string()))
                            .unwrap_or_else(|| "TOTAL".into()),
                        name: g.notes.clone().unwrap_or_else(|| "Score".into()),
                        name_ar: None,
                        score: if g.is_absent || g.is_deprived {
                            Decimal::ZERO
                        } else {
                            g.score
                        },
                        max_score: g.max_score,
                    })
                    .collect();

                let computed_max: Decimal = components.iter().map(|c| c.max_score).sum();
                let mut breakdown = PeriodComponentScores {
                    components,
                    total: Decimal::ZERO,
                    total_max: subj
                        .scheme
                        .as_ref()
                        .map(|scheme| scheme.max_score)
                        .filter(|max| *max > Decimal::ZERO)
                        .unwrap_or_else(|| {
                            if computed_max > Decimal::ZERO {
                                computed_max
                            } else {
                                Decimal::from(100)
                            }
                        }),
                };
                breakdown.compute_total();

                let raw_pct = if breakdown.total_max > Decimal::ZERO {
                    (breakdown.total / breakdown.total_max) * Decimal::from(100)
                } else {
                    Decimal::ZERO
                };
                let pct = apply_rounding(raw_pct, policy.rounding_mode, policy.decimal_places);
                let eval = policy.evaluate_subject_percentage(
                    subj.subject_id,
                    &subj.subject_code,
                    pct,
                    any_deprived,
                );
                let counts_in_total =
                    policy.subject_counts_in_total(subj.subject_id, &subj.subject_code);
                let status = if any_deprived {
                    AcademicStatus::Deprived
                } else if s_grades.is_empty()
                    || subj.scheme.as_ref().is_some_and(|scheme| {
                        missing_required_component(scheme, s_grades.iter()).is_some()
                    })
                {
                    AcademicStatus::Incomplete
                } else if eval.is_honors {
                    AcademicStatus::PassedWithHonors
                } else if eval.is_passed {
                    AcademicStatus::Passed
                } else {
                    AcademicStatus::Failed
                };

                rows.push(SubjectPeriodScoreRow {
                    subject_id: subj.subject_id,
                    subject_code: subj.subject_code.clone(),
                    subject_name: subj.subject_name.clone(),
                    subject_name_ar: subj.subject_name_ar.clone(),
                    breakdown,
                    percentage: pct,
                    letter_grade: (status != AcademicStatus::Incomplete)
                        .then_some(eval.letter_grade),
                    status,
                    counts_in_total,
                });
            }

            let counted: Vec<&SubjectPeriodScoreRow> =
                rows.iter().filter(|r| r.counts_in_total).collect();
            let total_score: Decimal = counted.iter().map(|r| r.breakdown.total).sum();
            let max_possible_score: Decimal = counted.iter().map(|r| r.breakdown.total_max).sum();
            let raw_overall_pct = if max_possible_score > Decimal::ZERO {
                (total_score / max_possible_score) * Decimal::from(100)
            } else {
                Decimal::ZERO
            };
            let overall_percentage =
                apply_rounding(raw_overall_pct, policy.rounding_mode, policy.decimal_places);
            let eval = policy.evaluate_percentage(overall_percentage);
            let status_inputs: Vec<(Uuid, &str, AcademicStatus)> = rows
                .iter()
                .map(|r| (r.subject_id, r.subject_code.as_str(), r.status))
                .collect();
            let (overall_status, _, _) = AcademicCalculationEngine::evaluate_overall_student_status(
                &status_inputs,
                overall_percentage,
                &policy,
            );

            cards.push(StudentPeriodReportCard {
                student_id: en.student_id,
                student_name,
                student_name_ar,
                student_number,
                section_id,
                section_name: section_name.clone(),
                section_name_ar: section_name_ar.clone(),
                period_id,
                period_code: period_code.clone(),
                period_name: period_name.clone(),
                period_name_ar: period_name_ar.clone(),
                subjects: rows,
                total_score,
                max_possible_score,
                overall_percentage,
                overall_letter_grade: (overall_status != AcademicStatus::Incomplete)
                    .then_some(eval.letter_grade),
                overall_letter_grade_ar: (overall_status != AcademicStatus::Incomplete)
                    .then_some(eval.letter_grade_ar),
                rank_in_class: None,
                percentile_in_class: None,
                total_students_in_class: 0,
                status: overall_status,
                policy_version: policy.policy_version,
                calculated_at: Utc::now(),
            });
        }

        let total_students = cards.len();
        if !cards.is_empty() {
            let scores: Vec<(Uuid, Decimal)> = cards
                .iter()
                .filter(|card| card.status != AcademicStatus::Incomplete)
                .map(|c| {
                    let score = if c.max_possible_score > Decimal::ZERO {
                        (c.total_score / c.max_possible_score) * Decimal::from(100)
                    } else {
                        c.overall_percentage
                    };
                    (c.student_id, score)
                })
                .collect();
            let rank_map: HashMap<Uuid, u32> = if policy.ranking_enabled {
                AcademicCalculationEngine::compute_rankings(&scores, policy.tie_policy)
                    .into_iter()
                    .filter_map(|(id, r)| r.round().to_u32().map(|v| (id, v)))
                    .collect()
            } else {
                HashMap::new()
            };
            let pct_map: HashMap<Uuid, Decimal> = if policy.percentile_ranking_enabled {
                AcademicCalculationEngine::compute_percentile_ranks(&scores, &policy)
                    .into_iter()
                    .collect()
            } else {
                HashMap::new()
            };
            for c in &mut cards {
                if let Some(r) = rank_map.get(&c.student_id) {
                    if policy.max_displayed_rank.is_none_or(|max_r| *r <= max_r) {
                        c.rank_in_class = Some(*r);
                    }
                }
                c.percentile_in_class = pct_map.get(&c.student_id).copied();
                c.total_students_in_class = total_students;
            }
        }

        let student_sort = self.resolve_student_sort(org_id).await;
        cards.sort_by(|a, b| {
            compare_student_details(
                a.student_id,
                a.student_number.as_deref(),
                student_details.get(&a.student_id),
                b.student_id,
                b.student_number.as_deref(),
                student_details.get(&b.student_id),
                &student_sort,
            )
        });

        if !locked_term_by_learner.is_empty() {
            for card in &mut cards {
                if let Some(frozen) = locked_term_by_learner.get(&card.student_id) {
                    let mut localized = frozen.clone();
                    if localized.student_name_ar.is_none() {
                        localized.student_name_ar = card.student_name_ar.clone();
                    }
                    *card = localized;
                }
            }
        }

        Ok(cards)
    }

    /// Freeze and approve term or monthly report card snapshots for a section & period.
    pub async fn approve_class_term_snapshots(
        &self,
        ctx: &RequestContext,
        section_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<ResultSnapshot>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GradeApprove)
            .await?;
        let snapshot_repo = self.result_snapshot_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("ResultSnapshotRepository is not configured".into())
        })?;
        let period = if let Some(pr) = &self.period_repo {
            pr.find_by_id(period_id).await?
        } else {
            None
        };
        let is_monthly = period.as_ref().is_some_and(|p| {
            p.period_type.is_sub_period()
                || matches!(
                    p.assessment_role(),
                    Some("monthly_assessment" | "monthly_exam")
                )
        });
        let entries: Vec<(Uuid, u32, serde_json::Value)> = if is_monthly {
            let cards = self
                .calculate_class_period_report_cards(
                    ctx,
                    ctx.tenant_id,
                    section_id,
                    period_id,
                    None,
                )
                .await?;
            cards
                .into_iter()
                .map(|card| {
                    let payload = serde_json::to_value(&card).map_err(|e| {
                        DomainError::Internal(format!("Snapshot serialization failed: {e}"))
                    })?;
                    Ok((card.student_id, card.policy_version, payload))
                })
                .collect::<Result<Vec<_>, DomainError>>()?
        } else {
            let cards = self
                .calculate_class_term_report_cards(ctx, ctx.tenant_id, section_id, period_id, None)
                .await?;
            cards
                .into_iter()
                .map(|card| {
                    let payload = serde_json::to_value(&card).map_err(|e| {
                        DomainError::Internal(format!("Snapshot serialization failed: {e}"))
                    })?;
                    Ok((card.student_id, card.policy_version, payload))
                })
                .collect::<Result<Vec<_>, DomainError>>()?
        };
        let now = chrono::Utc::now();
        let actor_id = ctx.user_id().unwrap_or_default();
        let result_key = format!("term:{period_id}");
        let mut current: HashMap<_, _> = snapshot_repo
            .find_latest_for_scope(ctx.tenant_id, Some(period_id), None, "term_report_card")
            .await?
            .into_iter()
            .filter(|snap| snap.result_key == result_key)
            .map(|snap| (snap.learner_id, snap))
            .collect();
        let mut changes = Vec::with_capacity(entries.len() * 2);

        for (student_id, policy_version, payload) in entries {
            let existing = current.remove(&student_id);
            if existing.as_ref().is_some_and(ResultSnapshot::is_finalized) {
                continue;
            }
            let revision = existing.as_ref().map_or(1, |s| s.revision + 1);
            let mut snap = ResultSnapshot::new(
                ctx.tenant_id,
                student_id,
                "term_report_card",
                result_key.clone(),
                policy_version,
                now,
                payload,
            )
            .with_context(None, Some(period_id), None, Some(actor_id), vec![]);
            snap.revision = revision;
            snap.state = ResultLifecycleState::Approved;
            snap.approved_by = Some(actor_id);
            snap.approved_at = Some(now);
            if let Some(mut prev) = existing {
                snap.parent_snapshot_id = Some(prev.id);
                snap.supersedes_snapshot_id = Some(prev.id);
                if prev.state != ResultLifecycleState::Archived {
                    prev.state = ResultLifecycleState::Archived;
                    changes.push(prev);
                }
            }
            changes.push(snap);
        }

        snapshot_repo.save_batch(&changes).await?;
        Ok(changes
            .into_iter()
            .filter(|snap| snap.state == ResultLifecycleState::Approved)
            .collect())
    }

    /// Freeze and approve annual report card snapshots for a section & academic calendar.
    pub async fn approve_class_annual_snapshots(
        &self,
        ctx: &RequestContext,
        section_id: Uuid,
        calendar_id: Uuid,
    ) -> Result<Vec<ResultSnapshot>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GradeApprove)
            .await?;
        let snapshot_repo = self.result_snapshot_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("ResultSnapshotRepository is not configured".into())
        })?;
        let cards = self
            .calculate_class_annual_report_cards(ctx, ctx.tenant_id, section_id, calendar_id, None)
            .await?;
        let now = chrono::Utc::now();
        let actor_id = ctx.user_id().unwrap_or_default();
        let result_key = format!("annual:{calendar_id}");
        let mut current: HashMap<_, _> = snapshot_repo
            .find_latest_for_scope(ctx.tenant_id, None, Some(calendar_id), "annual_report_card")
            .await?
            .into_iter()
            .filter(|snap| snap.result_key == result_key)
            .map(|snap| (snap.learner_id, snap))
            .collect();
        let mut changes = Vec::with_capacity(cards.len() * 2);

        for card in cards {
            let existing = current.remove(&card.student_id);
            if existing.as_ref().is_some_and(ResultSnapshot::is_finalized) {
                continue;
            }
            let revision = existing.as_ref().map_or(1, |s| s.revision + 1);
            let payload = serde_json::to_value(&card).map_err(|e| {
                DomainError::Internal(format!("Snapshot serialization failed: {e}"))
            })?;
            let mut snap = ResultSnapshot::new(
                ctx.tenant_id,
                card.student_id,
                "annual_report_card",
                result_key.clone(),
                card.policy_version,
                now,
                payload,
            )
            .with_context(None, None, Some(calendar_id), Some(actor_id), vec![]);
            snap.revision = revision;
            snap.state = ResultLifecycleState::Approved;
            snap.approved_by = Some(actor_id);
            snap.approved_at = Some(now);
            if let Some(mut prev) = existing {
                snap.parent_snapshot_id = Some(prev.id);
                snap.supersedes_snapshot_id = Some(prev.id);
                if prev.state != ResultLifecycleState::Archived {
                    prev.state = ResultLifecycleState::Archived;
                    changes.push(prev);
                }
            }
            changes.push(snap);
        }

        snapshot_repo.save_batch(&changes).await?;
        Ok(changes
            .into_iter()
            .filter(|snap| snap.state == ResultLifecycleState::Approved)
            .collect())
    }

    /// Publish approved snapshots in scope (optionally scoped to a section).
    pub async fn publish_scope_snapshots(
        &self,
        ctx: &RequestContext,
        period_id: Option<Uuid>,
        calendar_id: Option<Uuid>,
        section_id: Option<Uuid>,
        result_type: &str,
    ) -> Result<u64, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GradeApprove)
            .await?;
        let snapshot_repo = self.result_snapshot_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("ResultSnapshotRepository is not configured".into())
        })?;
        let section_students = match section_id {
            Some(sid) => self.section_student_ids(ctx.tenant_id, sid).await?,
            None => None,
        };
        let snaps = snapshot_repo
            .find_latest_for_scope(ctx.tenant_id, period_id, calendar_id, result_type)
            .await?;
        let mut changes = Vec::new();
        for mut snap in snaps {
            if let Some(ref allowed) = section_students
                && !allowed.contains(&snap.learner_id)
            {
                continue;
            }
            if snap.state == ResultLifecycleState::Approved {
                snap.state = ResultLifecycleState::Published;
                changes.push(snap);
            }
        }
        snapshot_repo.save_batch(&changes).await?;
        Ok(changes.len() as u64)
    }

    /// Archive locked snapshots in scope (optionally scoped to a section) and create draft revisions.
    pub async fn revise_scope_snapshots(
        &self,
        ctx: &RequestContext,
        period_id: Option<Uuid>,
        calendar_id: Option<Uuid>,
        section_id: Option<Uuid>,
        result_type: &str,
        reason: String,
    ) -> Result<u64, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GradeApprove)
            .await?;
        if reason.trim().is_empty() {
            return Err(DomainError::Validation(
                "Correction reason is required to revise approved/published results".into(),
            ));
        }
        let snapshot_repo = self.result_snapshot_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("ResultSnapshotRepository is not configured".into())
        })?;
        let section_students = match section_id {
            Some(sid) => self.section_student_ids(ctx.tenant_id, sid).await?,
            None => None,
        };
        let snaps = snapshot_repo
            .find_latest_for_scope(ctx.tenant_id, period_id, calendar_id, result_type)
            .await?;
        let mut changes = Vec::new();
        for mut snap in snaps {
            if let Some(ref allowed) = section_students
                && !allowed.contains(&snap.learner_id)
            {
                continue;
            }
            if snap.is_finalized() {
                let mut next = snap
                    .new_revision(
                        snap.policy_version,
                        snap.payload.clone(),
                        Some(reason.as_str()),
                    )
                    .map_err(DomainError::Validation)?;
                next.state = ResultLifecycleState::Draft;
                snap.state = ResultLifecycleState::Archived;
                changes.push(snap);
                changes.push(next);
            }
        }
        snapshot_repo.save_batch(&changes).await?;
        Ok((changes.len() / 2) as u64)
    }

    /// List latest active snapshots for a period or calendar scope.
    pub async fn list_scope_snapshots(
        &self,
        ctx: &RequestContext,
        period_id: Option<Uuid>,
        calendar_id: Option<Uuid>,
        result_type: &str,
    ) -> Result<Vec<ResultSnapshot>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GradeRead)
            .await?;
        let Some(snapshot_repo) = &self.result_snapshot_repo else {
            return Ok(Vec::new());
        };
        snapshot_repo
            .find_latest_for_scope(ctx.tenant_id, period_id, calendar_id, result_type)
            .await
    }

    /// List full snapshot revision history (including archived revisions) for a scope.
    pub async fn list_scope_snapshot_history(
        &self,
        ctx: &RequestContext,
        period_id: Option<Uuid>,
        calendar_id: Option<Uuid>,
        result_type: &str,
    ) -> Result<Vec<ResultSnapshot>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GradeRead)
            .await?;
        let Some(snapshot_repo) = &self.result_snapshot_repo else {
            return Ok(Vec::new());
        };
        snapshot_repo
            .find_history_for_scope(ctx.tenant_id, period_id, calendar_id, result_type)
            .await
    }

    /// Calculate certificate examination report card (Grade 9 basic / Grade 12 Thanawiya).
    ///
    /// For each subject, the certificate result combines:
    /// - Ministerial exam score (from grades marked as `is_final = true`)
    /// - Cumulative prior-year contribution (from grades with component code "cumulative_prior_years")
    ///
    /// The `certificate_type` parameter should be "basic_grade9" or "secondary_thanawiya".
    pub async fn calculate_student_certificate_report_card(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        student_id: Uuid,
        calendar_id: Uuid,
        section_id: Option<Uuid>,
        certificate_type: String,
        policy: Option<AcademicPolicy>,
    ) -> Result<StudentCertificateReportCard, DomainError> {
        authorize_grade_access(
            self.permission_checker.as_ref(),
            ctx,
            org_id,
            Permission::GradeRead,
        )
        .await?;

        let policy = self
            .resolve_policy_for_section(org_id, policy, section_id)
            .await?;

        // 1. Resolve student
        if let Some(student_repo) = &self.student_repo {
            let student = student_repo
                .find_by_id(student_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
            if student.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            if student.is_deleted {
                return Err(DomainError::NotFound("Student not found".into()));
            }
        }
        let (student_name, student_name_ar, student_number) = if let Some(sr) = &self.student_repo {
            if let Some(detail) = sr.find_detail_by_id(student_id).await? {
                (
                    detail.person.full_name(),
                    detail.person.full_name_ar(),
                    Some(detail.student.student_number),
                )
            } else if let Some(st) = sr.find_by_id(student_id).await? {
                (
                    format!("Student {}", &st.id.to_string()[..8]),
                    None,
                    Some(st.student_number),
                )
            } else {
                ("Student".to_string(), None, None)
            }
        } else {
            ("Student".to_string(), None, None)
        };

        let calendar = self
            .year_repo
            .as_ref()
            .ok_or_else(|| {
                DomainError::Internal("Academic calendar repository is required".into())
            })?
            .find_by_id(calendar_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Academic calendar not found".into()))?;
        if calendar.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let calendar_periods = self
            .period_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("Academic period repository is required".into()))?
            .find_by_year(calendar_id)
            .await?
            .into_iter()
            .filter(|period| period.org_id == org_id)
            .collect::<Vec<_>>();
        let calendar_period_ids: HashSet<Uuid> =
            calendar_periods.iter().map(|period| period.id).collect();

        // 2. Resolve section
        let resolved_section_id = if let Some(cid) = section_id {
            cid
        } else if let Some(er) = &self.enrollment_repo {
            let enrollments = er.find_by_student(student_id).await?;
            enrollments
                .into_iter()
                .find(|enrollment| {
                    enrollment.org_id == org_id
                        && calendar_period_ids.contains(&enrollment.period_id)
                        && matches!(
                            enrollment.status,
                            EnrollmentStatus::Active | EnrollmentStatus::PendingApproval
                        )
                })
                .and_then(|e| e.section_id)
                .unwrap_or_else(Uuid::nil)
        } else {
            Uuid::nil()
        };

        let (section_name, section_name_ar) = if let Some(cr) = &self.section_repo {
            if let Some(cls) = cr
                .find_by_id(resolved_section_id)
                .await?
                .filter(|section| section.org_id == org_id)
            {
                (cls.name, cls.name_ar)
            } else if resolved_section_id != Uuid::nil() {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            } else {
                ("Section".to_string(), None)
            }
        } else {
            ("Section".to_string(), None)
        };

        // 3. Resolve calendar name
        let calendar_name = if let Some(yr) = &self.year_repo {
            if let Some(cal) = yr.find_by_id(calendar_id).await? {
                cal.name
            } else {
                "Academic Year".to_string()
            }
        } else {
            "Academic Year".to_string()
        };

        // 4. Get section subjects in configured system order
        let subjects_by_id: HashMap<Uuid, orbis_domain::entities::subject::Subject> = self
            .subject_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .map(|s| (s.id, s))
            .collect();

        let mut section_subjects = if resolved_section_id != Uuid::nil() {
            self.section_subject_repo
                .find_by_section(resolved_section_id)
                .await?
        } else {
            vec![]
        };
        section_subjects.retain(|offering| {
            offering.org_id == org_id && calendar_period_ids.contains(&offering.period_id)
        });
        sort_section_subjects_by_catalog(&mut section_subjects, &subjects_by_id);

        // 5. Calculate certificate result per subject
        let mut subject_results = Vec::with_capacity(section_subjects.len());

        for cs in &section_subjects {
            let subject = match subjects_by_id.get(&cs.subject_id) {
                Some(s) => Some(s.clone()),
                None => self
                    .subject_repo
                    .find_by_id(cs.subject_id)
                    .await?
                    .filter(|subject| subject.org_id == org_id),
            };
            let (subject_code, subject_name, subject_name_ar, credit_units) = match &subject {
                Some(s) => (
                    s.code.clone(),
                    s.name.clone(),
                    s.name_ar.clone(),
                    s.credit_units.unwrap_or(Decimal::ONE),
                ),
                None => (
                    "SUBJ".to_string(),
                    "Subject".to_string(),
                    None,
                    Decimal::ONE,
                ),
            };

            // Fetch all grades for this student + subject
            let all_grades = self
                .grade_repo
                .find_by_org_student_and_subject(org_id, student_id, cs.id)
                .await?
                .into_iter()
                .filter(|grade| calendar_period_ids.contains(&grade.period_id))
                .collect::<Vec<_>>();

            // Exam score = grade marked as is_final
            let exam_score = all_grades
                .iter()
                .find(|g| is_final_exam_grade(g))
                .map(|g| g.score);

            // Cumulative score = grade with component matching cumulative pattern
            let cumulative_score = all_grades
                .iter()
                .find(|g| {
                    (g.component_id.is_none()
                        && g.component_code.is_none()
                        && !is_final_exam_grade(g))
                        || g.component_code.as_deref() == Some("cumulative_prior_years")
                        || g.notes
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains("cumulative")
                })
                .filter(|g| !is_final_exam_grade(g))
                .map(|g| g.score);

            let res = AcademicCalculationEngine::calculate_certificate_result(
                cs.subject_id,
                subject_code,
                subject_name,
                subject_name_ar,
                credit_units,
                exam_score,
                cumulative_score,
                &policy,
            )?;
            subject_results.push(res);
        }

        // 6. Aggregate
        let counted_subjects: Vec<&SubjectTermResult> = subject_results
            .iter()
            .filter(|subject| subject.counts_in_total)
            .collect();
        let total_score: Decimal = counted_subjects.iter().map(|s| s.term_total).sum();
        let max_possible_score: Decimal = counted_subjects.iter().map(|s| s.term_max).sum();
        let raw_pct = if max_possible_score > Decimal::ZERO {
            (total_score / max_possible_score) * Decimal::from(100)
        } else {
            Decimal::ZERO
        };
        let overall_percentage =
            apply_rounding(raw_pct, policy.rounding_mode, policy.decimal_places);

        let failed_count = subject_results
            .iter()
            .filter(|s| s.status == AcademicStatus::Failed)
            .count();
        let any_incomplete = subject_results
            .iter()
            .any(|s| s.status == AcademicStatus::Incomplete);

        let status = if any_incomplete {
            AcademicStatus::Incomplete
        } else if failed_count == 0 {
            if overall_percentage >= policy.honors_threshold_percentage {
                AcademicStatus::PassedWithHonors
            } else if overall_percentage >= policy.passing_threshold_percentage {
                AcademicStatus::Passed
            } else {
                AcademicStatus::Failed
            }
        } else if failed_count <= policy.max_failed_subjects_for_conditional_pass {
            AcademicStatus::ConditionalPass
        } else {
            AcademicStatus::Failed
        };

        Ok(StudentCertificateReportCard {
            student_id,
            student_name,
            student_name_ar,
            student_number,
            section_id: resolved_section_id,
            section_name,
            section_name_ar,
            calendar_id,
            academic_calendar_name: calendar_name,
            certificate_type,
            subjects: subject_results,
            total_score,
            max_possible_score,
            overall_percentage,
            overall_letter_grade: {
                let eval = policy.evaluate_percentage(overall_percentage);
                (status != AcademicStatus::Incomplete).then_some(eval.letter_grade)
            },
            overall_letter_grade_ar: {
                let eval = policy.evaluate_percentage(overall_percentage);
                (status != AcademicStatus::Incomplete).then_some(eval.letter_grade_ar)
            },
            rank_in_class: None,
            rank_in_grade: None,
            total_students_in_class: 0,
            total_students_in_grade: 0,
            status,
            calculated_at: Utc::now(),
        })
    }
}

#[cfg(test)]
mod assessment_service_tests {
    use super::*;
    use chrono::Utc;

    struct AllowPermissions;

    #[async_trait::async_trait]
    impl PermissionCheckerPort for AllowPermissions {
        async fn check(
            &self,
            _ctx: &RequestContext,
            _permission: Permission,
        ) -> Result<(), DomainError> {
            Ok(())
        }
    }

    struct DenyPermissions;

    #[async_trait::async_trait]
    impl PermissionCheckerPort for DenyPermissions {
        async fn check(
            &self,
            _ctx: &RequestContext,
            _permission: Permission,
        ) -> Result<(), DomainError> {
            Err(DomainError::Unauthorized("Permission denied".into()))
        }
    }

    fn request_context(tenant_id: Uuid) -> RequestContext {
        RequestContext {
            tenant_id,
            actor: orbis_domain::iam::actor::Actor::User(Uuid::new_v4()),
            request_id: "test".into(),
            source: crate::context::ActionSource::Api,
            org_unit_path: None,
        }
    }

    fn assessment_component(
        code: &str,
        weight: Decimal,
        max_score: Decimal,
        sort_order: i32,
    ) -> AssessmentComponent {
        AssessmentComponent {
            code: code.into(),
            name: code.into(),
            name_ar: None,
            max_score,
            weight,
            sort_order,
            is_required: true,
            component_type: None,
            min_score: None,
        }
    }

    #[test]
    fn period_offerings_prefer_the_nearest_period_and_exclude_other_tenants() {
        let org_id = Uuid::new_v4();
        let term_id = Uuid::new_v4();
        let month_id = Uuid::new_v4();
        let unrelated_period = Uuid::new_v4();
        let subject_id = Uuid::new_v4();
        let parent = SectionSubject {
            id: Uuid::new_v4(),
            org_id,
            section_id: Uuid::new_v4(),
            subject_id,
            period_id: term_id,
            instructor_id: None,
            assistant_instructor_id: None,
            substitute_instructor_id: None,
            scheme_id: None,
            weekly_hours: None,
            theory_hours: None,
            practical_hours: None,
            assessment_config: None,
            grade_groups: None,
            capacity: None,
            status: "active".into(),
            is_active: true,
            created_at: None,
            updated_at: None,
        };
        let child = SectionSubject {
            id: Uuid::new_v4(),
            period_id: month_id,
            ..parent.clone()
        };
        let other_tenant = SectionSubject {
            org_id: Uuid::new_v4(),
            subject_id: Uuid::new_v4(),
            ..parent.clone()
        };
        let other_period = SectionSubject {
            period_id: unrelated_period,
            subject_id: Uuid::new_v4(),
            ..parent.clone()
        };
        let selected = select_period_offerings(
            vec![parent, other_tenant, other_period, child.clone()],
            org_id,
            &[month_id, term_id],
        );
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].id, child.id);
    }

    #[test]
    fn grade_entry_flags_reject_conflicting_or_nonzero_absence() {
        let zero = Decimal::ZERO;
        let five = Decimal::from(5);
        assert!(grade_entry_flag_error(zero, false, false, false, false).is_none());
        assert!(grade_entry_flag_error(zero, true, false, false, false).is_none());
        assert!(grade_entry_flag_error(five, true, false, false, false).is_some());
        assert!(grade_entry_flag_error(five, false, false, false, true).is_some());
        assert!(grade_entry_flag_error(zero, true, true, false, false).is_some());
    }

    #[test]
    fn required_component_check_distinguishes_partial_from_complete_grades() {
        let now = Utc::now();
        let mut optional = assessment_component("bonus", Decimal::ZERO, Decimal::new(5, 0), 3);
        optional.is_required = false;
        let scheme = AssessmentScheme {
            id: Uuid::new_v4(),
            org_id: Uuid::new_v4(),
            name: "Monthly".into(),
            name_ar: None,
            description: None,
            max_score: Decimal::new(100, 0),
            formula: None,
            level: AssessmentLevel::MonthlyPeriod,
            institution_scope: InstitutionScope::All,
            components: vec![
                assessment_component("coursework", Decimal::new(4, 1), Decimal::new(40, 0), 1),
                assessment_component("exam", Decimal::new(6, 1), Decimal::new(60, 0), 2),
                optional,
            ],
            is_default: false,
            is_system: false,
            source_document: None,
            source_authority: None,
            verification_status: None,
            effective_date: None,
            policy_version: 1,
            min_attendance_ratio: None,
            pass_threshold: None,
            created_at: now,
            updated_at: now,
        };
        let mut grade = Grade {
            id: Uuid::new_v4(),
            org_id: scheme.org_id,
            period_id: Uuid::new_v4(),
            student_id: Uuid::new_v4(),
            enrollment_id: None,
            section_subject_id: Uuid::new_v4(),
            component_code: Some("COURSEWORK".into()),
            component_type: None,
            component_id: None,
            score: Decimal::new(35, 0),
            max_score: Decimal::new(40, 0),
            weight: None,
            letter_grade: None,
            is_final: false,
            is_excused: false,
            is_exempt: false,
            is_absent: false,
            is_deprived: false,
            change_reason: None,
            recorded_by: None,
            updated_by: None,
            notes: None,
            exam_session_id: None,
            exam_schedule_id: None,
            secret_number_id: None,
            created_at: now,
            updated_at: now,
        };
        assert_eq!(
            missing_required_component(&scheme, std::iter::once(&grade)).map(|c| c.code.as_str()),
            Some("exam")
        );
        grade.component_code = Some("exam".into());
        let mut exam = grade.clone();
        exam.id = Uuid::new_v4();
        grade.component_code = Some("coursework".into());
        assert!(missing_required_component(&scheme, [&grade, &exam].into_iter()).is_none());
        assert!(matches!(
            select_final_exam_grade(&[&grade, &exam]),
            Err(DomainError::BusinessRule(_))
        ));
        exam.is_final = true;
        assert_eq!(
            select_final_exam_grade(&[&grade, &exam])
                .unwrap()
                .map(|g| g.id),
            Some(exam.id)
        );
    }

    #[test]
    fn assessment_components_can_be_saved_incrementally_but_not_over_total() {
        let partial = [assessment_component(
            "coursework",
            Decimal::new(1, 1),
            Decimal::new(10, 0),
            1,
        )];
        assert!(validate_assessment_components(Decimal::new(100, 0), &partial).is_ok());

        let over_limit = [
            assessment_component("coursework", Decimal::new(6, 1), Decimal::new(60, 0), 1),
            assessment_component("exam", Decimal::new(5, 1), Decimal::new(50, 0), 2),
        ];
        assert!(matches!(
            validate_assessment_components(Decimal::new(100, 0), &over_limit),
            Err(DomainError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn grade_access_rejects_callers_without_permission() {
        let ctx = request_context(Uuid::new_v4());
        let result =
            authorize_grade_access(&DenyPermissions, &ctx, ctx.tenant_id, Permission::GradeRead)
                .await;

        assert!(matches!(result, Err(DomainError::Unauthorized(_))));
    }

    #[tokio::test]
    async fn grade_access_rejects_cross_organization_requests() {
        let ctx = request_context(Uuid::new_v4());
        let result = authorize_grade_access(
            &AllowPermissions,
            &ctx,
            Uuid::new_v4(),
            Permission::GradeAnalytics,
        )
        .await;

        assert!(matches!(result, Err(DomainError::Unauthorized(_))));
    }

    fn section_subject(
        instructor_id: Uuid,
    ) -> orbis_domain::entities::section_subject::SectionSubject {
        orbis_domain::entities::section_subject::SectionSubject {
            id: Uuid::new_v4(),
            org_id: Uuid::new_v4(),
            section_id: Uuid::new_v4(),
            subject_id: Uuid::new_v4(),
            period_id: Uuid::new_v4(),
            instructor_id: Some(instructor_id),
            assistant_instructor_id: None,
            substitute_instructor_id: None,
            scheme_id: None,
            weekly_hours: None,
            theory_hours: None,
            practical_hours: None,
            assessment_config: None,
            grade_groups: None,
            capacity: None,
            status: "active".into(),
            is_active: true,
            created_at: None,
            updated_at: None,
        }
    }

    fn grading_period(org_id: Uuid, year_id: Uuid, parent_id: Option<Uuid>) -> AcademicPeriod {
        use orbis_domain::entities::academic_period::{
            AcademicPeriodState, PeriodKind, PeriodType,
        };
        let now = Utc::now();
        AcademicPeriod {
            id: Uuid::new_v4(),
            org_id,
            year_id,
            parent_id,
            name: "Grading period".into(),
            name_ar: None,
            code: None,
            period_type: PeriodType::Custom,
            period_kind: PeriodKind::Teaching,
            state: AcademicPeriodState::GradeSubmission,
            start_date: now,
            end_date: now,
            hijri_start: None,
            hijri_end: None,
            enrollment_starts_at: None,
            enrollment_ends_at: None,
            is_enrollment_open: false,
            grade_entry_starts_at: None,
            grade_entry_ends_at: None,
            is_grade_entry_open: true,
            exam_starts_at: None,
            exam_ends_at: None,
            is_locked: false,
            locked_at: None,
            locked_by: None,
            sort_order: None,
            metadata: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn grades_can_use_parent_offerings_but_not_sibling_or_locked_periods() {
        let mut offering = section_subject(Uuid::new_v4());
        let parent = grading_period(offering.org_id, Uuid::new_v4(), None);
        let child = grading_period(parent.org_id, parent.year_id, Some(parent.id));
        let sibling = grading_period(parent.org_id, parent.year_id, Some(parent.id));
        let mut periods = HashMap::from([
            (parent.id, parent.clone()),
            (child.id, child.clone()),
            (sibling.id, sibling.clone()),
        ]);

        offering.period_id = parent.id;
        assert!(validate_grade_period(&periods, offering.org_id, child.id, &offering).is_ok());

        offering.period_id = sibling.id;
        assert!(matches!(
            validate_grade_period(&periods, offering.org_id, child.id, &offering),
            Err(DomainError::Unauthorized(_))
        ));

        offering.period_id = parent.id;
        periods.get_mut(&parent.id).unwrap().is_locked = true;
        assert!(matches!(
            validate_grade_period(&periods, offering.org_id, child.id, &offering),
            Err(DomainError::PeriodOverrideRequired(_))
        ));
    }

    #[test]
    fn grade_deadline_and_administrative_closure_return_an_exact_target() {
        let mut offering = section_subject(Uuid::new_v4());
        let mut period = grading_period(offering.org_id, Uuid::new_v4(), None);
        offering.period_id = period.id;
        let expected = [PeriodOverrideTarget::grade(period.id, offering.id)];
        period.grade_entry_ends_at = Some(Utc::now() - chrono::Duration::seconds(1));
        let mut periods = HashMap::from([(period.id, period.clone())]);
        let error =
            validate_grade_period(&periods, offering.org_id, period.id, &offering).unwrap_err();
        assert_eq!(error.period_override_targets(), Some(expected.as_slice()));

        period.grade_entry_ends_at = None;
        period.is_grade_entry_open = false;
        periods.insert(period.id, period.clone());
        let error =
            validate_grade_period(&periods, offering.org_id, period.id, &offering).unwrap_err();
        assert_eq!(error.period_override_targets(), Some(expected.as_slice()));

        period.state = AcademicPeriodState::Archived;
        periods.insert(period.id, period.clone());
        let error =
            validate_grade_period(&periods, offering.org_id, period.id, &offering).unwrap_err();
        assert!(error.period_override_targets().is_none());
    }

    fn lesson(
        teacher_id: Option<Uuid>,
    ) -> orbis_domain::entities::scheduled_lesson::ScheduledLesson {
        orbis_domain::entities::scheduled_lesson::ScheduledLesson {
            id: Uuid::new_v4(),
            section_subject_id: Uuid::new_v4(),
            room_id: None,
            time_slot_id: Uuid::new_v4(),
            teacher_id,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn scheduled_lesson_teacher_overrides_section_assignment() {
        let assigned_teacher = Uuid::new_v4();
        let substitute_teacher = Uuid::new_v4();
        let section_subject = section_subject(assigned_teacher);
        let lesson = lesson(Some(substitute_teacher));

        assert!(!teacher_is_assigned_to_lesson(
            assigned_teacher,
            &lesson,
            &section_subject
        ));
        assert!(teacher_is_assigned_to_lesson(
            substitute_teacher,
            &lesson,
            &section_subject
        ));
    }

    #[test]
    fn section_subject_assignment_applies_without_lesson_override() {
        let assigned_teacher = Uuid::new_v4();
        let section_subject = section_subject(assigned_teacher);
        let lesson = lesson(None);

        assert!(teacher_is_assigned_to_lesson(
            assigned_teacher,
            &lesson,
            &section_subject
        ));
    }

    #[test]
    fn normalize_grade_component_key_prefers_trimmed_lowercased_code() {
        let key = super::normalize_grade_component_key(Some("  Written_Test  "), None);
        assert_eq!(key.as_deref(), Some("written_test"));
    }

    #[test]
    fn normalize_grade_component_key_falls_back_to_legacy_component_id() {
        let id = Uuid::nil();
        let key = super::normalize_grade_component_key(None, Some(id));
        assert_eq!(key, Some(id.to_string()));
    }

    #[test]
    fn resolve_grade_max_score_uses_configured_scheme_maximum() {
        let configured = Decimal::from(20);
        let resolved = super::resolve_grade_max_score(Some(configured), None).unwrap();
        assert_eq!(resolved, configured);
    }

    #[test]
    fn resolve_grade_max_score_rejects_mismatched_requested_maximum() {
        let err = super::resolve_grade_max_score(Some(Decimal::from(20)), Some(Decimal::from(30)))
            .unwrap_err();
        assert!(matches!(err, DomainError::Validation(_)));
    }

    #[test]
    fn resolve_grade_max_score_defaults_to_hundred_without_scheme_component() {
        let resolved = super::resolve_grade_max_score(None, None).unwrap();
        assert_eq!(resolved, Decimal::from(100));
    }

    #[test]
    fn sort_section_subjects_follows_catalog_sort_order_instead_of_uuids() {
        let org_id = Uuid::new_v4();
        let now = Utc::now();
        let make_subject = |id: Uuid, name: &str, code: &str, sort_order: Option<i32>| {
            orbis_domain::entities::subject::Subject {
                id,
                org_id,
                unit_id: None,
                code: code.into(),
                name: name.into(),
                name_ar: None,
                description: None,
                subject_type: "subject".into(),
                is_core: true,
                is_elective: false,
                credit_units: None,
                workload_units: None,
                theory_hours: None,
                practical_hours: None,
                is_lab_required: false,
                max_students_per_section: None,
                color: None,
                icon: None,
                sort_order,
                default_scheme_id: None,
                is_active: true,
                created_at: now,
                updated_at: now,
            }
        };

        let s_third = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let s_first = Uuid::parse_str("ffffffff-ffff-ffff-ffff-ffffffffffff").unwrap();
        let s_second = Uuid::parse_str("80000000-0000-0000-0000-000000000002").unwrap();

        let subjects_by_id = HashMap::from([
            (s_third, make_subject(s_third, "Science", "SCI", Some(3))),
            (s_first, make_subject(s_first, "Quran", "QUR", Some(1))),
            (s_second, make_subject(s_second, "Arabic", "ARB", Some(2))),
        ]);

        let mut offerings = vec![
            {
                let mut item = section_subject(Uuid::new_v4());
                item.subject_id = s_third;
                item
            },
            {
                let mut item = section_subject(Uuid::new_v4());
                item.subject_id = s_first;
                item
            },
            {
                let mut item = section_subject(Uuid::new_v4());
                item.subject_id = s_second;
                item
            },
        ];

        super::sort_section_subjects_by_catalog(&mut offerings, &subjects_by_id);
        let ordered_ids: Vec<Uuid> = offerings.into_iter().map(|o| o.subject_id).collect();
        assert_eq!(ordered_ids, vec![s_first, s_second, s_third]);
    }

    #[test]
    fn hybrid_term_resolution_keeps_term_exam_and_allows_coursework_override() {
        use orbis_domain::entities::academic_period::{PeriodKind, PeriodType};
        use orbis_domain::entities::academic_policy::TermAggregationStrategy;

        let org_id = Uuid::new_v4();
        let year_id = Uuid::new_v4();
        let term = grading_period(org_id, year_id, None);
        let mut month1 = grading_period(org_id, year_id, Some(term.id));
        month1.period_type = PeriodType::Month;
        let mut exam_child = grading_period(org_id, year_id, Some(term.id));
        exam_child.period_type = PeriodType::Month;
        exam_child.period_kind = PeriodKind::Examination;
        let children = vec![month1.clone(), exam_child.clone()];

        let now = Utc::now();
        let make_grade =
            |period_id: Uuid, code: &str, score: i64, max: i64, is_final: bool| Grade {
                id: Uuid::new_v4(),
                org_id,
                period_id,
                student_id: Uuid::new_v4(),
                enrollment_id: None,
                section_subject_id: Uuid::new_v4(),
                component_code: Some(code.to_string()),
                component_type: None,
                component_id: None,
                score: Decimal::from(score),
                max_score: Decimal::from(max),
                weight: None,
                letter_grade: None,
                is_final,
                is_excused: false,
                is_exempt: false,
                is_absent: false,
                is_deprived: false,
                change_reason: None,
                recorded_by: None,
                updated_by: None,
                notes: None,
                exam_session_id: None,
                exam_schedule_id: None,
                secret_number_id: None,
                created_at: now,
                updated_at: now,
            };

        // 1. Monthly grades + final exam entered directly on term period (Hybrid must NOT drop the exam!)
        let grades_with_term_exam = vec![
            make_grade(month1.id, "written_test", 80, 100, false),
            make_grade(term.id, "term_exam", 27, 30, true),
        ];
        let (monthly, exam, exam_max, _) = super::resolve_term_subject_inputs(
            &grades_with_term_exam,
            term.id,
            &term.name,
            &children,
            Some(Decimal::from(100)),
            TermAggregationStrategy::Hybrid,
        )
        .expect("hybrid with term exam succeeds");
        assert_eq!(monthly.len(), 1);
        assert_eq!(monthly[0].period_id, month1.id);
        assert_eq!(exam, Some(Decimal::from(27)));
        assert_eq!(exam_max, Some(Decimal::from(30)));

        // 2. Teacher explicitly overrides/adjusts coursework on term period -> overrides monthly average
        let mut grades_with_override = grades_with_term_exam.clone();
        grades_with_override.push(make_grade(
            term.id,
            "coursework_contribution",
            19,
            20,
            false,
        ));
        let (monthly_override, exam2, _, _) = super::resolve_term_subject_inputs(
            &grades_with_override,
            term.id,
            &term.name,
            &children,
            Some(Decimal::from(100)),
            TermAggregationStrategy::Hybrid,
        )
        .expect("hybrid with explicit coursework override succeeds");
        assert_eq!(monthly_override.len(), 1);
        assert_eq!(monthly_override[0].period_id, term.id);
        assert_eq!(monthly_override[0].breakdown.total, Decimal::from(19));
        assert_eq!(exam2, Some(Decimal::from(27)));

        // 3. SubPeriodsAverage also resolves final exam entered on term period
        let (sub_monthly, sub_exam, _, _) = super::resolve_term_subject_inputs(
            &grades_with_term_exam,
            term.id,
            &term.name,
            &children,
            Some(Decimal::from(100)),
            TermAggregationStrategy::SubPeriodsAverage,
        )
        .expect("sub-periods strategy resolves term exam");
        assert_eq!(sub_monthly[0].period_id, month1.id);
        assert_eq!(sub_exam, Some(Decimal::from(27)));

        // 4. Conflicting final exams in both term and examination child period -> explicit error
        let conflicting = vec![
            make_grade(term.id, "term_exam", 25, 30, true),
            make_grade(exam_child.id, "term_exam", 28, 30, true),
        ];
        assert!(matches!(
            super::resolve_term_subject_inputs(
                &conflicting,
                term.id,
                &term.name,
                &children,
                Some(Decimal::from(100)),
                TermAggregationStrategy::Hybrid,
            ),
            Err(DomainError::BusinessRule(_))
        ));
    }
}
