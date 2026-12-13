use chrono::Utc;
use rust_decimal::Decimal;
use uuid::Uuid;

use super::{
    CountryCalendarTemplate, CountryGradingPolicy, CountryProfile, EducationLevel, EducationStage,
    RegulatoryAuthority, SupplementaryPeriodDef, standard_arab_grade_bands,
};
use crate::entities::academic_period::{PeriodKind, PeriodType};

fn level(code: &str, name: &str, name_ar: &str, order: u32) -> EducationLevel {
    EducationLevel {
        code: code.to_string(),
        name: name.to_string(),
        name_ar: name_ar.to_string(),
        order,
        track: None,
    }
}

/// Arab Republic of Egypt (EG) educational, regulatory, and certificate profile.
pub fn build() -> CountryProfile {
    let basic_levels = vec![
        level("G01", "First Primary", "الصف الأول الابتدائي", 1),
        level("G02", "Second Primary", "الصف الثاني الابتدائي", 2),
        level("G03", "Third Primary", "الصف الثالث الابتدائي", 3),
        level("G04", "Fourth Primary", "الصف الرابع الابتدائي", 4),
        level("G05", "Fifth Primary", "الصف الخامس الابتدائي", 5),
        level("G06", "Sixth Primary", "الصف السادس الابتدائي", 6),
        level("G07", "First Preparatory", "الصف الأول الإعدادي", 7),
        level("G08", "Second Preparatory", "الصف الثاني الإعدادي", 8),
        level("G09", "Third Preparatory", "الصف الثالث الإعدادي", 9),
    ];

    let secondary_levels = vec![
        level("G10", "First Secondary", "الصف الأول الثانوي", 10),
        level("G11", "Second Secondary", "الصف الثاني الثانوي", 11),
        level("G12", "Third Secondary", "الصف الثالث الثانوي", 12),
    ];

    let stages = vec![
        EducationStage {
            code: "BASIC".to_string(),
            name: "Primary & Preparatory (Grades 1-9)".to_string(),
            name_ar: "التعليم الأساسي: الابتدائي والإعدادي (1-9)".to_string(),
            order: 1,
            levels: basic_levels,
        },
        EducationStage {
            code: "SECONDARY".to_string(),
            name: "General Secondary (Grades 10-12)".to_string(),
            name_ar: "التعليم الثانوي العام (10-12)".to_string(),
            order: 2,
            levels: secondary_levels,
        },
    ];

    let authorities = vec![
        RegulatoryAuthority {
            institution_type: "school".to_string(),
            ministry_name: "Ministry of Education and Technical Education".to_string(),
            ministry_name_ar: "وزارة التربية والتعليم والتعليم الفني".to_string(),
        },
        RegulatoryAuthority {
            institution_type: "university".to_string(),
            ministry_name: "Ministry of Higher Education and Scientific Research".to_string(),
            ministry_name_ar: "وزارة التعليم العالي والبحث العلمي".to_string(),
        },
    ];

    let grading_policy = CountryGradingPolicy {
        passing_percentage: Decimal::from(50),
        honors_percentage: Decimal::from(85),
        default_scale: "percentage".to_string(),
        minimum_final_exam_percentage: None,
        grade_bands: standard_arab_grade_bands(50),
    };

    let now = Utc::now();
    CountryProfile {
        id: Uuid::nil(),
        country_code: "EG".to_string(),
        name: "Egypt".to_string(),
        name_ar: "جمهورية مصر العربية".to_string(),
        default_locale: "ar".to_string(),
        default_timezone: "Africa/Cairo".to_string(),
        default_currency: "EGP".to_string(),
        default_calendar: "gregorian".to_string(),
        is_active: true,
        version: 2,
        stages,
        grading_policy: Some(grading_policy),
        authorities,
        default_subjects: {
            let mut s = vec![
                super::generic::subj(
                    "ARB-01",
                    "Arabic Language",
                    "اللغة العربية",
                    true,
                    6,
                    "school",
                ),
                super::generic::subj(
                    "REL-01",
                    "Religious Education",
                    "التربية الدينية",
                    true,
                    2,
                    "school",
                ),
            ];
            s.extend(super::generic::standard_all_subjects());
            s
        },
        calendar_template: Some(CountryCalendarTemplate {
            code: "EG-OFFICIAL-SCHOOL".to_string(),
            name: "Egypt Official School Calendar Template".to_string(),
            name_ar: "قالب التقويم المدرسي الرسمي — جمهورية مصر العربية".to_string(),
            hijri_start_year: super::ye::current_hijri_year(),
            hijri_start_month: 3,
            hijri_start_day: 1,
            gregorian_years: String::new(),
            decision_number: None,
            decision_date_hijri: None,
            decision_date_gregorian: None,
            authority: "Ministry of Education and Technical Education, Egypt".to_string(),
            authority_ar: "وزارة التربية والتعليم والتعليم الفني".to_string(),
            school_week_days: 5,
            total_calendar_days: 365,
            total_holiday_days: 70,
            preparation_days: 5,
            supplementary_periods: vec![
                SupplementaryPeriodDef {
                    code: "EG-REG-OPEN".to_string(),
                    name: "Student Registration & Admissions".to_string(),
                    name_ar: "فتح باب القيد والتنسيق المدرسي".to_string(),
                    period_type: PeriodType::Custom,
                    period_kind: PeriodKind::Registration,
                    start_offset_days: -21,
                    duration_days: 14,
                    sort_order: -20,
                    parent_term_code: None,
                },
                SupplementaryPeriodDef {
                    code: "EG-MIDYEAR-BREAK".to_string(),
                    name: "Mid-Year Vacation".to_string(),
                    name_ar: "إجازة نصف العام الدراسي".to_string(),
                    period_type: PeriodType::Custom,
                    period_kind: PeriodKind::Break,
                    start_offset_days: 0,
                    duration_days: 14,
                    sort_order: 50,
                    parent_term_code: None,
                },
                SupplementaryPeriodDef {
                    code: "EG-FINAL-EXAMS".to_string(),
                    name: "End-of-Year Examinations".to_string(),
                    name_ar: "امتحانات نهاية العام الدراسي".to_string(),
                    period_type: PeriodType::Custom,
                    period_kind: PeriodKind::Examination,
                    start_offset_days: 0,
                    duration_days: 14,
                    sort_order: 200,
                    parent_term_code: None,
                },
            ],
            provenance_metadata: serde_json::json!({
                "source": "moe_eg_calendar",
                "template_code": "EG-OFFICIAL-SCHOOL"
            }),
        }),
        metadata: serde_json::json!({
            "currency_symbol": "ج.م",
            "phone_prefix": "+20",
            "default_academic_term_model": "two_semesters",
            "grading_policy_provenance": {
                "status": "incomplete",
                "source_title": "Ministerial Decision No. 230 of 2025 amending Decision No. 137 of 2024",
                "source_url": "https://mediadr.sis.gov.eg/bitstream/handle/123456789/111536/WQ234_20251020_5502.pdf?sequence=2&isAllowed=y",
                "issuer": "Ministry of Education and Technical Education, Egypt",
                "reviewed_on": "2026-12-02",
                "coverage_note": "The country pack does not yet model the current grade-specific assessment and pass rules; the configured percentage bands are provisional defaults, not a complete transcription of the applicable decisions."
            }
        }),
        created_at: now,
        updated_at: now,
    }
}

/// Egyptian school term assessment scheme (40 year work + 60 final exam = 100).
pub fn school_assessment_schemes(
    org_id: Uuid,
) -> Vec<super::super::assessment_scheme::AssessmentScheme> {
    use super::super::assessment_scheme::{
        AssessmentComponent, AssessmentComponentKind, AssessmentLevel, AssessmentScheme,
        InstitutionScope,
    };
    let now = Utc::now();
    vec![AssessmentScheme {
        id: Uuid::new_v4(),
        org_id,
        name: "Egyptian School Term Assessment (100 pts)".to_string(),
        name_ar: Some("تقييم الفصل الدراسي — النظام المصري (100 درجة)".to_string()),
        description: Some(
            "Egyptian standard school term: Year Work & Evaluations(40) + Final Exam(60) = 100"
                .to_string(),
        ),
        max_score: Decimal::from(100),
        formula: None,
        level: AssessmentLevel::Term,
        institution_scope: InstitutionScope::School,
        components: vec![
            AssessmentComponent {
                code: "coursework".to_string(),
                name: "Year Work & Weekly Evaluations".to_string(),
                name_ar: Some("أعمال السنة والتقييمات الأسبوعية".to_string()),
                max_score: Decimal::from(40),
                weight: Decimal::ONE,
                sort_order: 1,
                is_required: true,
                component_type: Some(AssessmentComponentKind::Coursework),
                min_score: None,
            },
            AssessmentComponent {
                code: "final_exam".to_string(),
                name: "Term Final Examination".to_string(),
                name_ar: Some("امتحان نهاية الفصل".to_string()),
                max_score: Decimal::from(60),
                weight: Decimal::ONE,
                sort_order: 2,
                is_required: true,
                component_type: Some(AssessmentComponentKind::FinalExam),
                min_score: None,
            },
        ],
        is_default: true,
        is_system: true,
        source_document: None,
        source_authority: None,
        verification_status: None,
        effective_date: None,
        policy_version: 0,
        min_attendance_ratio: None,
        pass_threshold: Some(Decimal::from(50)),
        created_at: now,
        updated_at: now,
    }]
}
