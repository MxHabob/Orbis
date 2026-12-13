use std::collections::HashMap;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::academic_calculation::CalculationPlan;
use super::academic_policy::{
    AcademicPolicy, GraceMarksPolicy, PolicyGradeBand, RankingScope, ResitPolicy, RoundingMode,
    TermAggregationStrategy, TiePolicy,
};
use super::assessment_scheme::{AssessmentComponent, AssessmentComponentKind};
use super::organization::InstitutionType;

/// Weight configuration for a single term in annual aggregation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TermWeightConfig {
    /// Stable term code (e.g. "T1", "T2", "T3", "SUMMER").
    pub code: String,
    pub name: String,
    pub name_ar: String,
    /// Weight or maximum score contribution of this term toward the annual total.
    pub weight: Decimal,
    /// Whether this term is optional (e.g. Summer semester).
    #[serde(default)]
    pub is_optional: bool,
}

fn default_week_starts_on() -> u8 {
    7 // Saturday (1=Sun .. 7=Sat)
}

fn default_working_days() -> Vec<u8> {
    vec![7, 1, 2, 3, 4, 5] // Saturday through Thursday
}

/// Academic calendar structure configuration inside an Entity Profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct CalendarProfileConfig {
    /// Structural preset: "two_terms", "trimester", "quarter", "semesters_with_summer", "modular", "custom".
    pub term_structure: String,
    /// Default number of main terms per academic year.
    pub terms_per_year: u32,
    /// Default number of sub-periods (e.g. months) per term. 0 means no sub-periods.
    pub sub_periods_per_term: u32,
    /// Whether an optional summer / intensive term is supported.
    pub allow_summer_term: bool,
    /// First day of the academic work week (1 = Sunday, 2 = Monday, ..., 7 = Saturday).
    #[serde(default = "default_week_starts_on")]
    pub week_starts_on: u8,
    /// Active working days of the week in display order (1 = Sunday .. 7 = Saturday).
    #[serde(default = "default_working_days")]
    pub working_days: Vec<u8>,
    /// Configurable term weights for annual aggregation (supports any N terms).
    pub term_weights: Vec<TermWeightConfig>,
}

impl Default for CalendarProfileConfig {
    fn default() -> Self {
        Self::school_default()
    }
}

impl CalendarProfileConfig {
    pub fn school_default() -> Self {
        Self {
            term_structure: "two_terms".into(),
            terms_per_year: 2,
            sub_periods_per_term: 4,
            allow_summer_term: false,
            week_starts_on: default_week_starts_on(),
            working_days: default_working_days(),
            term_weights: vec![
                TermWeightConfig {
                    code: "T1".into(),
                    name: "First Term".into(),
                    name_ar: "الفصل الدراسي الأول".into(),
                    weight: Decimal::from(50),
                    is_optional: false,
                },
                TermWeightConfig {
                    code: "T2".into(),
                    name: "Second Term".into(),
                    name_ar: "الفصل الدراسي الثاني".into(),
                    weight: Decimal::from(50),
                    is_optional: false,
                },
            ],
        }
    }

    pub fn university_default() -> Self {
        Self {
            term_structure: "semesters_with_summer".into(),
            terms_per_year: 2,
            sub_periods_per_term: 0,
            allow_summer_term: true,
            week_starts_on: default_week_starts_on(),
            working_days: default_working_days(),
            term_weights: vec![
                TermWeightConfig {
                    code: "FALL".into(),
                    name: "Fall Semester".into(),
                    name_ar: "الفصل الأول".into(),
                    weight: Decimal::from(50),
                    is_optional: false,
                },
                TermWeightConfig {
                    code: "SPRING".into(),
                    name: "Spring Semester".into(),
                    name_ar: "الفصل الثاني".into(),
                    weight: Decimal::from(50),
                    is_optional: false,
                },
                TermWeightConfig {
                    code: "SUMMER".into(),
                    name: "Summer Semester".into(),
                    name_ar: "الفصل الصيفي".into(),
                    weight: Decimal::ZERO,
                    is_optional: true,
                },
            ],
        }
    }

    pub fn institute_default() -> Self {
        Self {
            term_structure: "modular".into(),
            terms_per_year: 3,
            sub_periods_per_term: 0,
            allow_summer_term: false,
            week_starts_on: default_week_starts_on(),
            working_days: default_working_days(),
            term_weights: vec![TermWeightConfig {
                code: "M1".into(),
                name: "Module 1".into(),
                name_ar: "المستوى الأول".into(),
                weight: Decimal::from(100),
                is_optional: false,
            }],
        }
    }
}

/// Grading scale, component distribution, and score boundary defaults in an Entity Profile.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct GradingProfileConfig {
    /// Primary grading system: "percentage", "gpa", "letter", "competency".
    pub grading_system: String,
    /// Whether GPA / CGPA calculation and display are enabled.
    pub gpa_enabled: bool,
    /// Maximum GPA scale (e.g. 4.0 or 5.0).
    pub gpa_scale: Decimal,
    /// Maximum coursework / continuous assessment score per term.
    pub coursework_max_score: Decimal,
    /// Maximum term / final examination score per term.
    pub exam_max_score: Decimal,
    /// Maximum total score per term (normally coursework_max + exam_max).
    pub term_max_score: Decimal,
    /// Maximum annual total score across all terms.
    pub annual_max_score: Decimal,
    /// Maximum score for public/certificate exams (if applicable).
    pub certificate_exam_max_score: Decimal,
    /// Maximum cumulative prior-year score for certificates (if applicable).
    pub certificate_cumulative_max_score: Decimal,
    /// Number of prior years included in cumulative certificate score.
    pub certificate_cumulative_year_count: usize,
    /// Default assessment component distribution for a grading period.
    pub default_components: Vec<AssessmentComponent>,
    /// When false (recommended), intermediate calculation steps retain full decimal precision
    /// and rounding is applied only at final output boundaries.
    pub round_intermediate_results: bool,
}

impl Default for GradingProfileConfig {
    fn default() -> Self {
        Self::school_default()
    }
}

impl GradingProfileConfig {
    pub fn school_default() -> Self {
        Self {
            grading_system: "percentage".into(),
            gpa_enabled: false,
            gpa_scale: Decimal::from(4),
            coursework_max_score: Decimal::from(20),
            exam_max_score: Decimal::from(30),
            term_max_score: Decimal::from(50),
            annual_max_score: Decimal::from(100),
            certificate_exam_max_score: Decimal::from(80),
            certificate_cumulative_max_score: Decimal::from(20),
            certificate_cumulative_year_count: 3,
            default_components: vec![
                AssessmentComponent {
                    code: "assignments".into(),
                    name: "Assignments".into(),
                    name_ar: Some("الواجبات".into()),
                    max_score: Decimal::from(20),
                    weight: Decimal::ONE,
                    sort_order: 1,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Assignment),
                    min_score: None,
                },
                AssessmentComponent {
                    code: "oral".into(),
                    name: "Participation".into(),
                    name_ar: Some("المشاركة".into()),
                    max_score: Decimal::from(20),
                    weight: Decimal::ONE,
                    sort_order: 2,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Participation),
                    min_score: None,
                },
                AssessmentComponent {
                    code: "attendance".into(),
                    name: "Attendance".into(),
                    name_ar: Some("الحضور".into()),
                    max_score: Decimal::from(10),
                    weight: Decimal::ONE,
                    sort_order: 3,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Attendance),
                    min_score: None,
                },
                AssessmentComponent {
                    code: "conduct".into(),
                    name: "Conduct".into(),
                    name_ar: Some("السلوك".into()),
                    max_score: Decimal::from(10),
                    weight: Decimal::ONE,
                    sort_order: 4,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Other),
                    min_score: None,
                },
                AssessmentComponent {
                    code: "written_test".into(),
                    name: "Written".into(),
                    name_ar: Some("التحريري".into()),
                    max_score: Decimal::from(40),
                    weight: Decimal::ONE,
                    sort_order: 5,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Quiz),
                    min_score: None,
                },
            ],
            round_intermediate_results: false,
        }
    }

    pub fn university_default() -> Self {
        Self {
            grading_system: "gpa".into(),
            gpa_enabled: true,
            gpa_scale: Decimal::from(4),
            coursework_max_score: Decimal::from(40),
            exam_max_score: Decimal::from(60),
            term_max_score: Decimal::from(100),
            annual_max_score: Decimal::from(100),
            certificate_exam_max_score: Decimal::from(100),
            certificate_cumulative_max_score: Decimal::ZERO,
            certificate_cumulative_year_count: 0,
            default_components: vec![
                AssessmentComponent {
                    code: "coursework".into(),
                    name: "Assignments & Quizzes".into(),
                    name_ar: Some("أعمال السنة والواجبات".into()),
                    max_score: Decimal::from(20),
                    weight: Decimal::ONE,
                    sort_order: 1,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Coursework),
                    min_score: None,
                },
                AssessmentComponent {
                    code: "midterm".into(),
                    name: "Midterm Exam".into(),
                    name_ar: Some("الاختبار النصفي".into()),
                    max_score: Decimal::from(20),
                    weight: Decimal::ONE,
                    sort_order: 2,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Midterm),
                    min_score: None,
                },
                AssessmentComponent {
                    code: "final_exam".into(),
                    name: "Final Exam".into(),
                    name_ar: Some("الاختبار النهائي".into()),
                    max_score: Decimal::from(60),
                    weight: Decimal::ONE,
                    sort_order: 3,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::FinalExam),
                    min_score: Some(Decimal::from(24)),
                },
            ],
            round_intermediate_results: false,
        }
    }

    pub fn institute_default() -> Self {
        Self {
            grading_system: "competency".into(),
            gpa_enabled: false,
            gpa_scale: Decimal::from(4),
            coursework_max_score: Decimal::from(40),
            exam_max_score: Decimal::from(60),
            term_max_score: Decimal::from(100),
            annual_max_score: Decimal::from(100),
            certificate_exam_max_score: Decimal::from(100),
            certificate_cumulative_max_score: Decimal::ZERO,
            certificate_cumulative_year_count: 0,
            default_components: vec![
                AssessmentComponent {
                    code: "theory".into(),
                    name: "Theory".into(),
                    name_ar: Some("النظري".into()),
                    max_score: Decimal::from(30),
                    weight: Decimal::ONE,
                    sort_order: 1,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Coursework),
                    min_score: Some(Decimal::from(15)),
                },
                AssessmentComponent {
                    code: "practical".into(),
                    name: "Practical".into(),
                    name_ar: Some("العملي".into()),
                    max_score: Decimal::from(50),
                    weight: Decimal::ONE,
                    sort_order: 2,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Practical),
                    min_score: Some(Decimal::from(30)),
                },
                AssessmentComponent {
                    code: "competency".into(),
                    name: "Competency & Attendance".into(),
                    name_ar: Some("الجدارة والحضور".into()),
                    max_score: Decimal::from(20),
                    weight: Decimal::ONE,
                    sort_order: 3,
                    is_required: true,
                    component_type: Some(AssessmentComponentKind::Competency),
                    min_score: None,
                },
            ],
            round_intermediate_results: false,
        }
    }
}

/// Optional per-subject or per-stage/grade-level policy override.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SubjectPolicyOverride {
    /// Optional subject UUID this override applies to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<Uuid>,
    /// Optional subject code (e.g. "REL", "PE") if applied by catalog code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_code: Option<String>,
    /// Optional stage/grade-level org_unit UUID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_unit_id: Option<Uuid>,
    /// Custom passing threshold percentage for this subject/level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passing_threshold_percentage: Option<Decimal>,
    /// Custom minimum final-exam percentage for this subject/level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_final_exam_percentage: Option<Decimal>,
    /// Whether this subject counts in the student's overall total score.
    #[serde(default = "default_true")]
    pub counts_in_total: bool,
    /// Whether this subject counts in GPA calculation.
    #[serde(default = "default_true")]
    pub counts_in_gpa: bool,
    /// Whether failing this subject triggers overall failure or resit.
    #[serde(default = "default_true")]
    pub affects_promotion: bool,
}

/// Academic outcome, promotion, resit, ranking, and rounding policy inside an Entity Profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct AcademicPolicyProfileConfig {
    pub passing_threshold_percentage: Decimal,
    pub honors_threshold_percentage: Decimal,
    /// GPA standing cutoffs are stored on a canonical 4-point scale.
    pub gpa_honors_threshold: Decimal,
    pub gpa_good_standing_threshold: Decimal,
    pub gpa_warning_threshold: Decimal,
    pub minimum_final_exam_score: Option<Decimal>,
    /// Minimum final-exam score as a percentage of that exam's own maximum.
    #[serde(default)]
    pub minimum_final_exam_percentage: Option<Decimal>,
    pub max_failed_subjects_for_conditional_pass: usize,
    /// Whether resit / second-round / compensatory exams are supported.
    pub resit_enabled: bool,
    /// Maximum failed subjects allowed to qualify for resit (الدور الثاني) instead of repeating.
    pub max_failed_subjects_for_resit: usize,
    pub min_attendance_rate: Decimal,
    /// Whether falling below min_attendance_rate marks a student as Deprived (محروم).
    pub deprivation_on_absence_enabled: bool,
    pub rounding_mode: RoundingMode,
    pub decimal_places: u32,
    pub ranking_enabled: bool,
    pub ranking_scope: RankingScope,
    pub tie_policy: TiePolicy,
    /// Maximum numeric rank displayed (e.g. Some(5), Some(10), Some(20), or None for all).
    pub max_displayed_rank: Option<u32>,
    /// Whether tied ranks show "مكرر" (e.g. "الأول مكرر") on reports/certificates.
    #[serde(default = "default_true")]
    pub show_tied_rank_label: bool,
    /// Whether percentile ranking (الترتيب بالنسبة المئوية) is computed alongside numeric rank.
    pub percentile_ranking_enabled: bool,
    /// Configurable grade bands (Arabic & English labels + GPA points).
    pub grade_bands: Vec<PolicyGradeBand>,
    /// Per-subject or per-stage/grade-level policy overrides.
    pub subject_overrides: Vec<SubjectPolicyOverride>,
    /// How term coursework is aggregated (sub-period average, direct components, or hybrid).
    #[serde(default)]
    pub term_aggregation_strategy: TermAggregationStrategy,
    /// Automatic borderline grace marks policy (درجات الرأفة).
    #[serde(default)]
    pub grace_marks_policy: GraceMarksPolicy,
    /// Second-round / October resit & carryover policy.
    #[serde(default)]
    pub resit_policy: ResitPolicy,
}

fn default_true() -> bool {
    true
}

fn standard_grade_bands() -> Vec<PolicyGradeBand> {
    vec![
        PolicyGradeBand {
            code: "A".into(),
            label: "Excellent".into(),
            label_ar: "ممتاز".into(),
            minimum_score: Decimal::from(90),
            grade_points: Decimal::from(4),
        },
        PolicyGradeBand {
            code: "B".into(),
            label: "Very Good".into(),
            label_ar: "جيد جداً".into(),
            minimum_score: Decimal::from(80),
            grade_points: Decimal::from(3),
        },
        PolicyGradeBand {
            code: "C".into(),
            label: "Good".into(),
            label_ar: "جيد".into(),
            minimum_score: Decimal::from(70),
            grade_points: Decimal::from(2),
        },
        PolicyGradeBand {
            code: "D+".into(),
            label: "Above Average".into(),
            label_ar: "مقبول مرتفع".into(),
            minimum_score: Decimal::from(65),
            grade_points: Decimal::from_str_exact("1.5").unwrap_or(Decimal::ONE),
        },
        PolicyGradeBand {
            code: "D".into(),
            label: "Pass".into(),
            label_ar: "مقبول".into(),
            minimum_score: Decimal::from(50),
            grade_points: Decimal::ONE,
        },
        PolicyGradeBand {
            code: "F".into(),
            label: "Fail".into(),
            label_ar: "راسب".into(),
            minimum_score: Decimal::ZERO,
            grade_points: Decimal::ZERO,
        },
    ]
}

fn university_grade_bands() -> Vec<PolicyGradeBand> {
    vec![
        PolicyGradeBand {
            code: "A+".into(),
            label: "Exceptional".into(),
            label_ar: "ممتاز مرتفع".into(),
            minimum_score: Decimal::from(95),
            grade_points: Decimal::from(4),
        },
        PolicyGradeBand {
            code: "A".into(),
            label: "Excellent".into(),
            label_ar: "ممتاز".into(),
            minimum_score: Decimal::from(90),
            grade_points: Decimal::from_str_exact("3.75").unwrap_or(Decimal::from(4)),
        },
        PolicyGradeBand {
            code: "B+".into(),
            label: "Superior".into(),
            label_ar: "جيد جداً مرتفع".into(),
            minimum_score: Decimal::from(85),
            grade_points: Decimal::from_str_exact("3.5").unwrap_or(Decimal::from(3)),
        },
        PolicyGradeBand {
            code: "B".into(),
            label: "Very Good".into(),
            label_ar: "جيد جداً".into(),
            minimum_score: Decimal::from(80),
            grade_points: Decimal::from(3),
        },
        PolicyGradeBand {
            code: "C+".into(),
            label: "Above Average".into(),
            label_ar: "جيد مرتفع".into(),
            minimum_score: Decimal::from(75),
            grade_points: Decimal::from_str_exact("2.5").unwrap_or(Decimal::from(2)),
        },
        PolicyGradeBand {
            code: "C".into(),
            label: "Good".into(),
            label_ar: "جيد".into(),
            minimum_score: Decimal::from(70),
            grade_points: Decimal::from(2),
        },
        PolicyGradeBand {
            code: "D+".into(),
            label: "High Pass".into(),
            label_ar: "مقبول مرتفع".into(),
            minimum_score: Decimal::from(65),
            grade_points: Decimal::from_str_exact("1.5").unwrap_or(Decimal::ONE),
        },
        PolicyGradeBand {
            code: "D".into(),
            label: "Pass".into(),
            label_ar: "مقبول".into(),
            minimum_score: Decimal::from(60),
            grade_points: Decimal::ONE,
        },
        PolicyGradeBand {
            code: "F".into(),
            label: "Fail".into(),
            label_ar: "راسب".into(),
            minimum_score: Decimal::ZERO,
            grade_points: Decimal::ZERO,
        },
    ]
}

impl Default for AcademicPolicyProfileConfig {
    fn default() -> Self {
        Self::school_default()
    }
}

impl AcademicPolicyProfileConfig {
    pub fn school_default() -> Self {
        Self {
            passing_threshold_percentage: Decimal::from(50),
            honors_threshold_percentage: Decimal::from(85),
            gpa_honors_threshold: Decimal::new(35, 1),
            gpa_good_standing_threshold: Decimal::from(2),
            gpa_warning_threshold: Decimal::new(175, 2),
            minimum_final_exam_score: None,
            minimum_final_exam_percentage: None,
            max_failed_subjects_for_conditional_pass: 0,
            resit_enabled: true,
            max_failed_subjects_for_resit: 3,
            min_attendance_rate: Decimal::from(75),
            deprivation_on_absence_enabled: false,
            rounding_mode: RoundingMode::RoundHalfUp,
            decimal_places: 2,
            ranking_enabled: true,
            ranking_scope: RankingScope::Class,
            tie_policy: TiePolicy::StandardCompetition,
            max_displayed_rank: Some(10),
            show_tied_rank_label: true,
            percentile_ranking_enabled: false,
            grade_bands: standard_grade_bands(),
            subject_overrides: Vec::new(),
            term_aggregation_strategy: TermAggregationStrategy::Hybrid,
            grace_marks_policy: GraceMarksPolicy::default(),
            resit_policy: ResitPolicy::default(),
        }
    }

    pub fn university_default() -> Self {
        Self {
            passing_threshold_percentage: Decimal::from(60),
            honors_threshold_percentage: Decimal::from(90),
            gpa_honors_threshold: Decimal::new(35, 1),
            gpa_good_standing_threshold: Decimal::from(2),
            gpa_warning_threshold: Decimal::new(175, 2),
            minimum_final_exam_score: None,
            minimum_final_exam_percentage: None,
            max_failed_subjects_for_conditional_pass: 0,
            resit_enabled: true,
            max_failed_subjects_for_resit: 2,
            min_attendance_rate: Decimal::from(75),
            deprivation_on_absence_enabled: true,
            rounding_mode: RoundingMode::RoundHalfUp,
            decimal_places: 2,
            ranking_enabled: true,
            ranking_scope: RankingScope::Cohort,
            tie_policy: TiePolicy::StandardCompetition,
            max_displayed_rank: None,
            show_tied_rank_label: true,
            percentile_ranking_enabled: true,
            grade_bands: university_grade_bands(),
            subject_overrides: Vec::new(),
            term_aggregation_strategy: TermAggregationStrategy::DirectComponents,
            grace_marks_policy: GraceMarksPolicy::default(),
            resit_policy: ResitPolicy {
                score_cap_percentage: Some(Decimal::from(60)),
                allow_carryover: true,
                max_carryover_subjects: 2,
            },
        }
    }

    pub fn institute_default() -> Self {
        Self {
            passing_threshold_percentage: Decimal::from(60),
            honors_threshold_percentage: Decimal::from(85),
            gpa_honors_threshold: Decimal::new(35, 1),
            gpa_good_standing_threshold: Decimal::from(2),
            gpa_warning_threshold: Decimal::new(175, 2),
            minimum_final_exam_score: None,
            minimum_final_exam_percentage: None,
            max_failed_subjects_for_conditional_pass: 1,
            resit_enabled: true,
            max_failed_subjects_for_resit: 2,
            min_attendance_rate: Decimal::from(80),
            deprivation_on_absence_enabled: true,
            rounding_mode: RoundingMode::RoundHalfUp,
            decimal_places: 2,
            ranking_enabled: true,
            ranking_scope: RankingScope::Class,
            tie_policy: TiePolicy::StandardCompetition,
            max_displayed_rank: None,
            show_tied_rank_label: true,
            percentile_ranking_enabled: false,
            grade_bands: standard_grade_bands(),
            subject_overrides: Vec::new(),
            term_aggregation_strategy: TermAggregationStrategy::Hybrid,
            grace_marks_policy: GraceMarksPolicy::default(),
            resit_policy: ResitPolicy::default(),
        }
    }
}

/// Exam and control room configuration inside an Entity Profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct ExamProfileConfig {
    pub secret_numbers_enabled: bool,
    pub committees_enabled: bool,
    pub seating_auto_assign: bool,
    pub blind_grading_enabled: bool,
}

impl Default for ExamProfileConfig {
    fn default() -> Self {
        Self {
            secret_numbers_enabled: true,
            committees_enabled: true,
            seating_auto_assign: true,
            blind_grading_enabled: false,
        }
    }
}

/// DocForge template and certificate configuration inside an Entity Profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct DocForgeProfileConfig {
    /// Default template code or UUID per document type (e.g. "TERM_CERTIFICATE" -> "...").
    pub default_templates: HashMap<String, String>,
    /// Enabled certificate extraction levels: "monthly", "period", "term", "annual".
    pub enabled_certificate_levels: Vec<String>,
    /// Whether calculation explanation/breakdown is shown on certificates/reports.
    pub show_calculation_breakdown: bool,
}

impl Default for DocForgeProfileConfig {
    fn default() -> Self {
        Self {
            default_templates: HashMap::new(),
            enabled_certificate_levels: vec![
                "monthly".into(),
                "period".into(),
                "term".into(),
                "annual".into(),
            ],
            show_calculation_breakdown: false,
        }
    }
}

/// Institution-specific bilingual terminology overrides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct TerminologyConfig {
    pub learner_en: String,
    pub learner_ar: String,
    pub subject_en: String,
    pub subject_ar: String,
    pub term_en: String,
    pub term_ar: String,
    pub section_en: String,
    pub section_ar: String,
    pub coursework_en: String,
    pub coursework_ar: String,
    pub exam_en: String,
    pub exam_ar: String,
}

impl Default for TerminologyConfig {
    fn default() -> Self {
        Self::school_default()
    }
}

impl TerminologyConfig {
    pub fn school_default() -> Self {
        Self {
            learner_en: "Student".into(),
            learner_ar: "الطالب".into(),
            subject_en: "Subject".into(),
            subject_ar: "المادة".into(),
            term_en: "Term".into(),
            term_ar: "الفصل الدراسي".into(),
            section_en: "Class".into(),
            section_ar: "الشعبة".into(),
            coursework_en: "Coursework".into(),
            coursework_ar: "أعمال السنة".into(),
            exam_en: "Term Exam".into(),
            exam_ar: "الاختبار الفصلي".into(),
        }
    }

    pub fn university_default() -> Self {
        Self {
            learner_en: "Student".into(),
            learner_ar: "الطالب الجامعي".into(),
            subject_en: "Course".into(),
            subject_ar: "المقرر".into(),
            term_en: "Semester".into(),
            term_ar: "الفصل الجامعي".into(),
            section_en: "Cohort / Section".into(),
            section_ar: "الشعبة / الدفعة".into(),
            coursework_en: "Continuous Assessment".into(),
            coursework_ar: "أعمال الفصل".into(),
            exam_en: "Final Exam".into(),
            exam_ar: "الاختبار النهائي".into(),
        }
    }

    pub fn institute_default() -> Self {
        Self {
            learner_en: "Trainee".into(),
            learner_ar: "المتدرب".into(),
            subject_en: "Module".into(),
            subject_ar: "الوحدة التدريبية".into(),
            term_en: "Level / Cycle".into(),
            term_ar: "المستوى / الدورة".into(),
            section_en: "Group".into(),
            section_ar: "المجموعة".into(),
            coursework_en: "Theory & Practice".into(),
            coursework_ar: "النظري والتطبيق".into(),
            exam_en: "Final Assessment".into(),
            exam_ar: "التقييم النهائي".into(),
        }
    }
}

/// Entity Profile — the single source of truth for organization defaults. Academic,
/// grading, and exam settings are inactive for the sector-neutral `general` profile.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct EntityProfile {
    /// Monotonic profile version persisted into ResultSnapshots for historical immutability.
    pub version: u32,
    /// Profile type ("school", "university", "institute", or "general").
    pub institution_type: String,
    /// Optional profile preset key (e.g. "school_standard", "university_credit", "general_erp").
    pub preset_key: String,
    /// Country pack that supplied the institution's regulatory defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
    /// Version of the country pack selected when this profile was initialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_profile_version: Option<u32>,
    /// Typed calculation contract selected by the organization.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calculation_plan: Option<CalculationPlan>,
    pub calendar: CalendarProfileConfig,
    pub grading: GradingProfileConfig,
    pub policy: AcademicPolicyProfileConfig,
    pub exams: ExamProfileConfig,
    pub docforge: DocForgeProfileConfig,
    pub terminology: TerminologyConfig,
}

impl Default for EntityProfile {
    fn default() -> Self {
        Self::school_default()
    }
}

impl EntityProfile {
    /// Resolve the default Entity Profile for an institution type string.
    pub fn for_institution_type(inst_type: &str) -> Self {
        match InstitutionType::from_str_loose(inst_type) {
            InstitutionType::University => Self::university_default(),
            InstitutionType::Institute => Self::institute_default(),
            InstitutionType::School => Self::school_default(),
            InstitutionType::General => Self::general_default(),
        }
    }

    pub fn general_default() -> Self {
        let mut profile = Self::school_default();
        profile.institution_type = "general".into();
        profile.preset_key = "general_erp".into();
        profile.calendar = CalendarProfileConfig {
            term_structure: "custom".into(),
            terms_per_year: 0,
            sub_periods_per_term: 0,
            allow_summer_term: false,
            week_starts_on: default_week_starts_on(),
            working_days: default_working_days(),
            term_weights: Vec::new(),
        };
        profile.grading.grading_system = "none".into();
        profile.grading.gpa_enabled = false;
        profile.grading.coursework_max_score = Decimal::ZERO;
        profile.grading.exam_max_score = Decimal::ZERO;
        profile.grading.term_max_score = Decimal::ZERO;
        profile.grading.annual_max_score = Decimal::ZERO;
        profile.grading.certificate_exam_max_score = Decimal::ZERO;
        profile.grading.certificate_cumulative_max_score = Decimal::ZERO;
        profile.grading.certificate_cumulative_year_count = 0;
        profile.grading.default_components.clear();
        profile.policy.passing_threshold_percentage = Decimal::ZERO;
        profile.policy.honors_threshold_percentage = Decimal::ZERO;
        profile.policy.minimum_final_exam_score = None;
        profile.policy.minimum_final_exam_percentage = None;
        profile.policy.min_attendance_rate = Decimal::ZERO;
        profile.policy.ranking_enabled = false;
        profile.policy.max_displayed_rank = None;
        profile.policy.percentile_ranking_enabled = false;
        profile.policy.grade_bands.clear();
        profile.policy.subject_overrides.clear();
        profile.exams = ExamProfileConfig {
            secret_numbers_enabled: false,
            committees_enabled: false,
            seating_auto_assign: false,
            blind_grading_enabled: false,
        };
        profile.docforge.enabled_certificate_levels.clear();
        profile.terminology = TerminologyConfig {
            learner_en: "Person".into(),
            learner_ar: "الشخص".into(),
            subject_en: "Item".into(),
            subject_ar: "العنصر".into(),
            term_en: "Period".into(),
            term_ar: "الفترة".into(),
            section_en: "Group".into(),
            section_ar: "المجموعة".into(),
            coursework_en: "Activity".into(),
            coursework_ar: "النشاط".into(),
            exam_en: "Assessment".into(),
            exam_ar: "التقييم".into(),
        };
        profile
    }

    pub fn school_default() -> Self {
        Self {
            version: 1,
            institution_type: "school".into(),
            preset_key: "school_standard".into(),
            country_code: None,
            country_profile_version: None,
            calculation_plan: None,
            calendar: CalendarProfileConfig::school_default(),
            grading: GradingProfileConfig::school_default(),
            policy: AcademicPolicyProfileConfig::school_default(),
            exams: ExamProfileConfig::default(),
            docforge: DocForgeProfileConfig::default(),
            terminology: TerminologyConfig::school_default(),
        }
    }

    pub fn university_default() -> Self {
        Self {
            version: 1,
            institution_type: "university".into(),
            preset_key: "university_credit".into(),
            country_code: None,
            country_profile_version: None,
            calculation_plan: None,
            calendar: CalendarProfileConfig::university_default(),
            grading: GradingProfileConfig::university_default(),
            policy: AcademicPolicyProfileConfig::university_default(),
            exams: ExamProfileConfig {
                secret_numbers_enabled: true,
                committees_enabled: true,
                seating_auto_assign: true,
                blind_grading_enabled: true,
            },
            docforge: DocForgeProfileConfig {
                default_templates: HashMap::new(),
                enabled_certificate_levels: vec!["period".into(), "term".into(), "annual".into()],
                show_calculation_breakdown: false,
            },
            terminology: TerminologyConfig::university_default(),
        }
    }

    pub fn institute_default() -> Self {
        Self {
            version: 1,
            institution_type: "institute".into(),
            preset_key: "institute_vocational".into(),
            country_code: None,
            country_profile_version: None,
            calculation_plan: None,
            calendar: CalendarProfileConfig::institute_default(),
            grading: GradingProfileConfig::institute_default(),
            policy: AcademicPolicyProfileConfig::institute_default(),
            exams: ExamProfileConfig {
                secret_numbers_enabled: false,
                committees_enabled: false,
                seating_auto_assign: false,
                blind_grading_enabled: false,
            },
            docforge: DocForgeProfileConfig {
                default_templates: HashMap::new(),
                enabled_certificate_levels: vec!["period".into(), "term".into(), "annual".into()],
                show_calculation_breakdown: true,
            },
            terminology: TerminologyConfig::institute_default(),
        }
    }

    /// Return all built-in Entity Profile presets for onboarding and profile switching.
    pub fn built_in_presets() -> Vec<Self> {
        vec![
            Self::school_default(),
            Self::university_default(),
            Self::institute_default(),
        ]
    }

    /// Build the authoritative `AcademicPolicy` directly from this Entity Profile.
    /// Zero hardcoded institution-specific constants.
    pub fn to_academic_policy(&self, org_id: Uuid) -> AcademicPolicy {
        AcademicPolicy {
            org_id,
            passing_threshold_percentage: self.policy.passing_threshold_percentage,
            honors_threshold_percentage: self.policy.honors_threshold_percentage,
            gpa_honors_threshold: self.policy.gpa_honors_threshold,
            gpa_good_standing_threshold: self.policy.gpa_good_standing_threshold,
            gpa_warning_threshold: self.policy.gpa_warning_threshold,
            minimum_final_exam_score: self.policy.minimum_final_exam_score,
            minimum_final_exam_percentage: self.policy.minimum_final_exam_percentage,
            max_failed_subjects_for_conditional_pass: if self.policy.resit_policy.allow_carryover {
                self.policy.max_failed_subjects_for_conditional_pass
            } else {
                0
            },
            rounding_mode: self.policy.rounding_mode,
            decimal_places: self.policy.decimal_places,
            ranking_scope: self.policy.ranking_scope,
            tie_policy: self.policy.tie_policy,
            ranking_enabled: self.policy.ranking_enabled,
            max_displayed_rank: self.policy.max_displayed_rank,
            show_tied_rank_label: self.policy.show_tied_rank_label,
            coursework_max_score: self.grading.coursework_max_score,
            exam_max_score: self.grading.exam_max_score,
            term_max_score: self.grading.term_max_score,
            annual_max_score: self.grading.annual_max_score,
            certificate_exam_max_score: self.grading.certificate_exam_max_score,
            certificate_cumulative_max_score: self.grading.certificate_cumulative_max_score,
            certificate_cumulative_year_count: self.grading.certificate_cumulative_year_count,
            grade_bands: self.policy.grade_bands.clone(),
            policy_version: self.version,
            round_intermediate_results: self.grading.round_intermediate_results,
            resit_enabled: self.policy.resit_enabled,
            max_failed_subjects_for_resit: self.policy.max_failed_subjects_for_resit,
            min_attendance_rate: self.policy.min_attendance_rate,
            deprivation_on_absence_enabled: self.policy.deprivation_on_absence_enabled,
            percentile_ranking_enabled: self.policy.percentile_ranking_enabled,
            gpa_enabled: self.grading.gpa_enabled,
            gpa_scale: self.grading.gpa_scale,
            term_weights: self.calendar.term_weights.clone(),
            subject_overrides: self.policy.subject_overrides.clone(),
            term_aggregation_strategy: self.policy.term_aggregation_strategy,
            grace_marks_policy: self.policy.grace_marks_policy.clone(),
            resit_policy: self.policy.resit_policy.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_differ_by_institution_type_without_hardcoded_crosstalk() {
        let school = EntityProfile::for_institution_type("school");
        let uni = EntityProfile::for_institution_type("university");
        let inst = EntityProfile::for_institution_type("institute");

        assert_eq!(school.calendar.sub_periods_per_term, 4);
        assert_eq!(school.grading.coursework_max_score, Decimal::from(20));
        assert_eq!(school.grading.exam_max_score, Decimal::from(30));
        assert_eq!(school.grading.term_max_score, Decimal::from(50));
        assert!(!school.grading.gpa_enabled);

        assert_eq!(uni.calendar.sub_periods_per_term, 0);
        assert!(uni.calendar.allow_summer_term);
        assert_eq!(uni.grading.coursework_max_score, Decimal::from(40));
        assert_eq!(uni.grading.exam_max_score, Decimal::from(60));
        assert_eq!(uni.grading.term_max_score, Decimal::from(100));
        assert!(uni.grading.gpa_enabled);
        assert!(uni.policy.percentile_ranking_enabled);

        assert_eq!(inst.grading.grading_system, "competency");
        assert_eq!(inst.policy.passing_threshold_percentage, Decimal::from(60));
        assert!(inst.policy.deprivation_on_absence_enabled);
    }

    #[test]
    fn entity_profile_converts_to_academic_policy_preserving_all_fields() {
        let org_id = Uuid::new_v4();
        let mut uni = EntityProfile::university_default();
        uni.version = 5;
        uni.policy.max_displayed_rank = Some(20);

        let policy = uni.to_academic_policy(org_id);
        assert_eq!(policy.org_id, org_id);
        assert_eq!(policy.policy_version, 5);
        assert_eq!(policy.coursework_max_score, Decimal::from(40));
        assert_eq!(policy.exam_max_score, Decimal::from(60));
        assert_eq!(policy.term_max_score, Decimal::from(100));
        assert_eq!(policy.max_displayed_rank, Some(20));
        assert!(policy.gpa_enabled);
        assert!(policy.percentile_ranking_enabled);
        assert!(!policy.round_intermediate_results);
    }
}
