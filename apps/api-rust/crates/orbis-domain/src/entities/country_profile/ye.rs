use chrono::{Datelike, Utc};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::super::academic_period::{PeriodKind, PeriodType};
use super::generic::{default_subjects_for, subj};
use super::{
    CountryCalendarTemplate, CountryGradingPolicy, CountryProfile, EducationLevel, EducationStage,
    RegulatoryAuthority, SupplementaryPeriodDef, standard_arab_grade_bands,
};

/// Compute the approximate current Hijri year from a Gregorian year (for default UI/onboarding).
pub fn current_hijri_year() -> i32 {
    let g_year = Utc::now().year();
    ((g_year as f64 - 622.0) * 33.0 / 32.0).round() as i32
}

fn level(code: &str, name: &str, name_ar: &str, order: u32, track: Option<&str>) -> EducationLevel {
    EducationLevel {
        code: code.to_string(),
        name: name.to_string(),
        name_ar: name_ar.to_string(),
        order,
        track: track.map(str::to_string),
    }
}

/// Official Republic of Yemen (YE) educational, regulatory, and certificate profile.
pub fn build() -> CountryProfile {
    let basic_levels = vec![
        level("G01", "First Grade Basic", "الصف الأول الأساسي", 1, None),
        level("G02", "Second Grade Basic", "الصف الثاني الأساسي", 2, None),
        level("G03", "Third Grade Basic", "الصف الثالث الأساسي", 3, None),
        level("G04", "Fourth Grade Basic", "الصف الرابع الأساسي", 4, None),
        level("G05", "Fifth Grade Basic", "الصف الخامس الأساسي", 5, None),
        level("G06", "Sixth Grade Basic", "الصف السادس الأساسي", 6, None),
        level("G07", "Seventh Grade Basic", "الصف السابع الأساسي", 7, None),
        level("G08", "Eighth Grade Basic", "الصف الثامن الأساسي", 8, None),
        level(
            "G09",
            "Ninth Grade Basic",
            "الصف التاسع الأساسي (الشهادة الأساسية)",
            9,
            None,
        ),
    ];

    let secondary_levels = vec![
        level(
            "G10",
            "First Secondary (General)",
            "الصف الأول الثانوي (عام)",
            10,
            Some("general"),
        ),
        level(
            "G11_SCI",
            "Second Secondary (Scientific)",
            "الصف الثاني الثانوي (علمي)",
            11,
            Some("scientific"),
        ),
        level(
            "G11_LIT",
            "Second Secondary (Literary)",
            "الصف الثاني الثانوي (أدبي)",
            12,
            Some("literary"),
        ),
        level(
            "G12_SCI",
            "Third Secondary (Scientific)",
            "الصف الثالث الثانوي (علمي - الشهادة الثانوية)",
            13,
            Some("scientific"),
        ),
        level(
            "G12_LIT",
            "Third Secondary (Literary)",
            "الصف الثالث الثانوي (أدبي - الشهادة الثانوية)",
            14,
            Some("literary"),
        ),
    ];

    let higher_ed_levels = vec![
        level(
            "UG_Y1",
            "First Academic Year",
            "السنة الجامعية الأولى",
            1,
            None,
        ),
        level(
            "UG_Y2",
            "Second Academic Year",
            "السنة الجامعية الثانية",
            2,
            None,
        ),
        level(
            "UG_Y3",
            "Third Academic Year",
            "السنة الجامعية الثالثة",
            3,
            None,
        ),
        level(
            "UG_Y4",
            "Fourth Academic Year (Graduation)",
            "السنة الجامعية الرابعة (التخرج)",
            4,
            None,
        ),
    ];

    let vocational_levels = vec![
        level(
            "VOC_Y1",
            "First Training Year",
            "السنة التدريبية الأولى",
            1,
            None,
        ),
        level(
            "VOC_Y2",
            "Second Training Year (Diploma)",
            "السنة التدريبية الثانية (دبلوم تقني)",
            2,
            None,
        ),
    ];

    let stages = vec![
        EducationStage {
            code: "BASIC".to_string(),
            name: "Basic Education (Grades 1-9)".to_string(),
            name_ar: "التعليم الأساسي (الصفوف 1-9)".to_string(),
            order: 1,
            levels: basic_levels,
        },
        EducationStage {
            code: "SECONDARY".to_string(),
            name: "Secondary Education (Grades 10-12)".to_string(),
            name_ar: "التعليم الثانوي (الصفوف 10-12)".to_string(),
            order: 2,
            levels: secondary_levels,
        },
        EducationStage {
            code: "HIGHER_ED".to_string(),
            name: "Higher Education / University".to_string(),
            name_ar: "التعليم الجامعي والعالي".to_string(),
            order: 3,
            levels: higher_ed_levels,
        },
        EducationStage {
            code: "VOCATIONAL".to_string(),
            name: "Technical & Vocational Training".to_string(),
            name_ar: "التعليم الفني والتدريب المهني".to_string(),
            order: 4,
            levels: vocational_levels,
        },
    ];

    let authorities = vec![
        RegulatoryAuthority {
            institution_type: "school".to_string(),
            ministry_name: "Ministry of Education".to_string(),
            ministry_name_ar: "وزارة التربية والتعليم".to_string(),
        },
        RegulatoryAuthority {
            institution_type: "university".to_string(),
            ministry_name: "Ministry of Higher Education and Scientific Research".to_string(),
            ministry_name_ar: "وزارة التعليم العالي والبحث العلمي".to_string(),
        },
        RegulatoryAuthority {
            institution_type: "institute".to_string(),
            ministry_name: "Ministry of Technical Education and Vocational Training".to_string(),
            ministry_name_ar: "وزارة التعليم الفني والتدريب المهني".to_string(),
        },
    ];

    let grading_policy = CountryGradingPolicy {
        passing_percentage: Decimal::from(50),
        honors_percentage: Decimal::from(85),
        default_scale: "percentage".to_string(),
        minimum_final_exam_percentage: None,
        grade_bands: standard_arab_grade_bands(50),
    };

    let default_hijri_year = current_hijri_year();
    let calendar_template = CountryCalendarTemplate {
        code: "YE-OFFICIAL-SCHOOL".to_string(),
        name: "Yemen Official School Calendar Template".to_string(),
        name_ar: "قالب التقويم المدرسي الرسمي — الجمهورية اليمنية".to_string(),
        hijri_start_year: default_hijri_year,
        hijri_start_month: 1,
        hijri_start_day: 9,
        gregorian_years: String::new(),
        decision_number: Some("100".to_string()),
        decision_date_hijri: None,
        decision_date_gregorian: None,
        authority: "Ministry of Education and Scientific Research, Republic of Yemen".to_string(),
        authority_ar: "وزارة التربية والتعليم والبحث العلمي".to_string(),
        school_week_days: 5,
        total_calendar_days: 368,
        total_holiday_days: 81,
        preparation_days: 5,
        supplementary_periods: vec![
            SupplementaryPeriodDef {
                code: "YE-ADMIN-OPEN".to_string(),
                name: "School Administration Opening".to_string(),
                name_ar: "افتتاح الإدارات المدرسية وبدء عملية القيد والتسجيل".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Registration,
                start_offset_days: -32,
                duration_days: 28,
                sort_order: -20,
                parent_term_code: None,
            },
            SupplementaryPeriodDef {
                code: "YE-TEACHER-PREP".to_string(),
                name: "Teaching Staff Preparation".to_string(),
                name_ar: "استئناف دوام هيئة التدريس".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Preparatory,
                start_offset_days: -4,
                duration_days: 4,
                sort_order: -10,
                parent_term_code: None,
            },
            SupplementaryPeriodDef {
                code: "YE-MIDYEAR-BREAK".to_string(),
                name: "Mid-Year Vacation".to_string(),
                name_ar: "إجازة منتصف العام الدراسي".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Break,
                start_offset_days: 0,
                duration_days: 14,
                sort_order: 50,
                parent_term_code: None,
            },
            SupplementaryPeriodDef {
                code: "YE-EXAM-SECONDARY".to_string(),
                name: "General Secondary Certificate Examinations (Science & Arts)".to_string(),
                name_ar: "اختبارات الشهادة الثانوية العامة (العلمي والأدبي)".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Examination,
                start_offset_days: 0,
                duration_days: 14,
                sort_order: 200,
                parent_term_code: None,
            },
            SupplementaryPeriodDef {
                code: "YE-EXAM-BASIC".to_string(),
                name: "Basic General Certificate Examinations (9th Grade)".to_string(),
                name_ar: "اختبارات الشهادة الأساسية العامة (الصف التاسع)".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Examination,
                start_offset_days: 0,
                duration_days: 14,
                sort_order: 210,
                parent_term_code: None,
            },
        ],
        provenance_metadata: serde_json::json!({
            "source": "ministerial_decision",
            "template_code": "YE-OFFICIAL-SCHOOL",
            "decision_number": "100",
            "authority": "Ministry of Education and Scientific Research, Republic of Yemen",
            "school_week": {
                "days": 5,
                "start_day": "Saturday",
                "end_day": "Wednesday"
            },
            "totals": {
                "calendar_days": 368,
                "holiday_days": 81,
                "preparation_days": 5
            }
        }),
    };

    let mut default_subjects = vec![
        subj("QUR-01", "Holy Qur'an", "القرآن الكريم", true, 4, "school"),
        subj(
            "ISL-01",
            "Islamic Education",
            "التربية الإسلامية",
            true,
            4,
            "school",
        ),
        subj(
            "ARB-01",
            "Arabic Language",
            "اللغة العربية",
            true,
            6,
            "school",
        ),
        subj("MATH-01", "Mathematics", "الرياضيات", true, 5, "school"),
        subj("SCI-01", "Science", "العلوم", true, 4, "school"),
        subj(
            "ENG-01",
            "English Language",
            "اللغة الإنجليزية",
            true,
            4,
            "school",
        ),
        subj("SOC-01", "Social Studies", "الاجتماعيات", true, 3, "school"),
        subj(
            "BEH-01",
            "Behavior & Conduct",
            "السلوك والمواظبة",
            true,
            2,
            "school",
        ),
    ];
    default_subjects.extend(default_subjects_for("university"));
    default_subjects.extend(default_subjects_for("institute"));

    let now = Utc::now();
    CountryProfile {
        id: Uuid::nil(),
        country_code: "YE".to_string(),
        name: "Yemen".to_string(),
        name_ar: "الجمهورية اليمنية".to_string(),
        default_locale: "ar".to_string(),
        default_timezone: "Asia/Aden".to_string(),
        default_currency: "YER".to_string(),
        default_calendar: "gregorian".to_string(),
        is_active: true,
        version: 2,
        stages,
        grading_policy: Some(grading_policy),
        authorities,
        default_subjects,
        calendar_template: Some(calendar_template),
        metadata: serde_json::json!({
            "currency_symbol": "ر.ي",
            "phone_prefix": "+967",
            "default_academic_term_model": "two_semesters",
            "default_calendar_template": "YE-OFFICIAL-SCHOOL",
            "grading_policy_provenance": {
                "status": "incomplete",
                "source_title": "Ministry explanation of the cumulative general-secondary result calculation",
                "source_url": "https://moe-ye.net/22965",
                "issuer": "Ministry of Education, Republic of Yemen (Aden) — information page, not the underlying ministerial decision",
                "reviewed_on": "2026-12-02",
                "coverage_note": "This source describes a 50% cumulative / 50% final-exam formula for general secondary. It does not substantiate every current grade band, institution type, or the configured 50% passing threshold. The defaults remain provisional pending the applicable current ministry decisions."
            },
            "certificate_templates": {
                "school_monthly": "academic.monthly-report-card",
                "school_midterm": "academic.midterm-report-card",
                "school_annual": "academic.annual-report-card",
                "school_official": "academic.official-gov-transcript"
            }
        }),
        created_at: now,
        updated_at: now,
    }
}
