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

/// Kingdom of Saudi Arabia (SA) educational, regulatory, and certificate profile.
pub fn build() -> CountryProfile {
    let basic_levels = vec![
        level("G01", "First Primary", "الصف الأول الابتدائي", 1),
        level("G02", "Second Primary", "الصف الثاني الابتدائي", 2),
        level("G03", "Third Primary", "الصف الثالث الابتدائي", 3),
        level("G04", "Fourth Primary", "الصف الرابع الابتدائي", 4),
        level("G05", "Fifth Primary", "الصف الخامس الابتدائي", 5),
        level("G06", "Sixth Primary", "الصف السادس الابتدائي", 6),
        level("G07", "First Intermediate", "الصف الأول المتوسط", 7),
        level("G08", "Second Intermediate", "الصف الثاني المتوسط", 8),
        level("G09", "Third Intermediate", "الصف الثالث المتوسط", 9),
    ];

    let secondary_levels = vec![
        level("G10", "First Secondary", "الصف الأول الثانوي", 10),
        level("G11", "Second Secondary", "الصف الثاني الثانوي", 11),
        level("G12", "Third Secondary", "الصف الثالث الثانوي", 12),
    ];

    let stages = vec![
        EducationStage {
            code: "BASIC".to_string(),
            name: "Primary & Intermediate (Grades 1-9)".to_string(),
            name_ar: "التعليم الابتدائي والمتوسط (1-9)".to_string(),
            order: 1,
            levels: basic_levels,
        },
        EducationStage {
            code: "SECONDARY".to_string(),
            name: "Secondary Pathways (Grades 10-12)".to_string(),
            name_ar: "التعليم الثانوي - المسارات (10-12)".to_string(),
            order: 2,
            levels: secondary_levels,
        },
    ];

    let authorities = vec![
        RegulatoryAuthority {
            institution_type: "school".to_string(),
            ministry_name: "Ministry of Education".to_string(),
            ministry_name_ar: "وزارة التعليم".to_string(),
        },
        RegulatoryAuthority {
            institution_type: "university".to_string(),
            ministry_name: "Ministry of Education - Higher Education".to_string(),
            ministry_name_ar: "وزارة التعليم - التعليم الجامعي".to_string(),
        },
        RegulatoryAuthority {
            institution_type: "institute".to_string(),
            ministry_name: "Technical and Vocational Training Corporation (TVTC)".to_string(),
            ministry_name_ar: "المؤسسة العامة للتدريب التقني والمهني".to_string(),
        },
    ];

    let grading_policy = CountryGradingPolicy {
        passing_percentage: Decimal::from(50),
        honors_percentage: Decimal::from(90),
        default_scale: "percentage".to_string(),
        minimum_final_exam_percentage: Some(Decimal::from(20)),
        grade_bands: standard_arab_grade_bands(50),
    };

    let now = Utc::now();
    CountryProfile {
        id: Uuid::nil(),
        country_code: "SA".to_string(),
        name: "Saudi Arabia".to_string(),
        name_ar: "المملكة العربية السعودية".to_string(),
        default_locale: "ar".to_string(),
        default_timezone: "Asia/Riyadh".to_string(),
        default_currency: "SAR".to_string(),
        default_calendar: "gregorian".to_string(),
        is_active: true,
        version: 3,
        stages,
        grading_policy: Some(grading_policy),
        authorities,
        default_subjects: {
            let mut s = vec![
                super::generic::subj(
                    "ISL-01",
                    "Islamic Studies",
                    "الدراسات الإسلامية",
                    true,
                    4,
                    "school",
                ),
                super::generic::subj(
                    "ARB-01",
                    "Arabic Language",
                    "لغتي / اللغة العربية",
                    true,
                    5,
                    "school",
                ),
            ];
            s.extend(super::generic::standard_all_subjects());
            s
        },
        calendar_template: Some(CountryCalendarTemplate {
            code: "SA-OFFICIAL-SCHOOL".to_string(),
            name: "Saudi Arabia Official School Calendar Template".to_string(),
            name_ar: "قالب التقويم الدراسي الرسمي — المملكة العربية السعودية".to_string(),
            hijri_start_year: super::ye::current_hijri_year(),
            hijri_start_month: 2,
            hijri_start_day: 20,
            gregorian_years: String::new(),
            decision_number: None,
            decision_date_hijri: None,
            decision_date_gregorian: None,
            authority: "Ministry of Education, Kingdom of Saudi Arabia".to_string(),
            authority_ar: "وزارة التعليم — المملكة العربية السعودية".to_string(),
            school_week_days: 5,
            total_calendar_days: 365,
            total_holiday_days: 60,
            preparation_days: 5,
            supplementary_periods: vec![
                SupplementaryPeriodDef {
                    code: "SA-ADMIN-PREP".to_string(),
                    name: "Administrative & Teaching Staff Return".to_string(),
                    name_ar: "عودة الهيئتين الإدارية والتعليمية".to_string(),
                    period_type: PeriodType::Custom,
                    period_kind: PeriodKind::Preparatory,
                    start_offset_days: -7,
                    duration_days: 5,
                    sort_order: -10,
                    parent_term_code: None,
                },
                SupplementaryPeriodDef {
                    code: "SA-MIDYEAR-BREAK".to_string(),
                    name: "Mid-Year Break".to_string(),
                    name_ar: "إجازة منتصف العام الدراسي".to_string(),
                    period_type: PeriodType::Custom,
                    period_kind: PeriodKind::Break,
                    start_offset_days: 0,
                    duration_days: 10,
                    sort_order: 50,
                    parent_term_code: None,
                },
                SupplementaryPeriodDef {
                    code: "SA-FINAL-EXAMS".to_string(),
                    name: "End-of-Year Final Examinations".to_string(),
                    name_ar: "اختبارات نهاية العام الدراسي".to_string(),
                    period_type: PeriodType::Custom,
                    period_kind: PeriodKind::Examination,
                    start_offset_days: 0,
                    duration_days: 12,
                    sort_order: 200,
                    parent_term_code: None,
                },
            ],
            provenance_metadata: serde_json::json!({
                "source": "moe_sa_calendar",
                "template_code": "SA-OFFICIAL-SCHOOL"
            }),
        }),
        metadata: serde_json::json!({
            "currency_symbol": "ر.س",
            "phone_prefix": "+966",
            "default_academic_term_model": "two_semesters",
            "grading_policy_provenance": {
                "status": "incomplete",
                "source_title": "Student Assessment Regulations for General Education, 2025",
                "source_url": "https://www.moe.gov.sa/media/uploads/df/df9e53a2ecf9ddf227960ce87781df61617e1a70af1b31b68fbc9dfe9869d207.pdf",
                "issuer": "Ministry of Education, Saudi Arabia",
                "reviewed_on": "2026-12-02",
                "implemented_rule": "minimum_final_exam_percentage=20 when a final-exam score is recorded for school organizations; the comparison uses the recorded exam maximum",
                "coverage_note": "Grade records currently mark final assessments but do not persist written-versus-practical modality, so the 20% rule is applied to every recorded final mark for Saudi schools until that semantic is represented. Stage pass marks, formative-only paths, and exceptions remain incomplete; percentage bands are provisional. Institution administrators must review before issuing official results."
            }
        }),
        created_at: now,
        updated_at: now,
    }
}

/// Saudi school term assessment scheme (40 coursework + 20 midterm + 40 final exam = 100).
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
        name: "Saudi School Term Assessment (100 pts)".to_string(),
        name_ar: Some("تقييم الفصل الدراسي — النظام السعودي (100 درجة)".to_string()),
        description: Some(
            "Saudi standard school term: Coursework & Tasks(40) + Midterm/Quizzes(20) + Final Exam(40) = 100"
                .to_string(),
        ),
        max_score: Decimal::from(100),
        formula: None,
        level: AssessmentLevel::Term,
        institution_scope: InstitutionScope::School,
        components: vec![
            AssessmentComponent {
                code: "coursework".to_string(),
                name: "Coursework & Performance Tasks".to_string(),
                name_ar: Some("أعمال السنة والمهام الأدائية".to_string()),
                max_score: Decimal::from(40),
                weight: Decimal::ONE,
                sort_order: 1,
                is_required: true,
                component_type: Some(AssessmentComponentKind::Coursework),
                min_score: None,
            },
            AssessmentComponent {
                code: "midterm".to_string(),
                name: "Period / Midterm Quizzes".to_string(),
                name_ar: Some("الاختبارات الفتـرية والقصيرة".to_string()),
                max_score: Decimal::from(20),
                weight: Decimal::ONE,
                sort_order: 2,
                is_required: true,
                component_type: Some(AssessmentComponentKind::Midterm),
                min_score: None,
            },
            AssessmentComponent {
                code: "final_exam".to_string(),
                name: "Term Final Examination".to_string(),
                name_ar: Some("الاختبار النهائي للفصل".to_string()),
                max_score: Decimal::from(40),
                weight: Decimal::ONE,
                sort_order: 3,
                is_required: true,
                component_type: Some(AssessmentComponentKind::FinalExam),
                min_score: Some(Decimal::from(8)),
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
