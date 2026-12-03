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
        calendar_template: None,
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
