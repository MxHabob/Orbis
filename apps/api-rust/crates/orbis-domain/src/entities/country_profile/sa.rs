use chrono::Utc;
use rust_decimal::Decimal;
use uuid::Uuid;

use super::{
    CountryGradingPolicy, CountryProfile, EducationLevel, EducationStage, RegulatoryAuthority,
    standard_arab_grade_bands,
};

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
        version: 1,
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
        calendar_template: None,
        metadata: serde_json::json!({
            "currency_symbol": "ر.س",
            "phone_prefix": "+966",
            "default_academic_term_model": "two_semesters"
        }),
        created_at: now,
        updated_at: now,
    }
}
