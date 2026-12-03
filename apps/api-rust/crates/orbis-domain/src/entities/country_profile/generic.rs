use chrono::Utc;
use uuid::Uuid;

use super::{CountryProfile, DefaultSubjectDef, SetupRegion};

pub(crate) fn subj(
    code: &str,
    name: &str,
    name_ar: &str,
    is_core: bool,
    credit_hours: i32,
    institution_type: &str,
) -> DefaultSubjectDef {
    DefaultSubjectDef {
        code: code.to_string(),
        name: name.to_string(),
        name_ar: name_ar.to_string(),
        is_core,
        credit_hours,
        institution_type: institution_type.to_string(),
    }
}

pub(crate) fn default_subjects_for(inst_type: &str) -> Vec<DefaultSubjectDef> {
    match inst_type {
        "general" | "organization" | "business" | "enterprise" | "erp" => Vec::new(),
        "university" => vec![
            subj(
                "CS101",
                "Introduction to Computer Science",
                "مقدمة في علوم الحاسوب",
                true,
                3,
                "university",
            ),
            subj(
                "MATH101",
                "Calculus I",
                "تفاضل وتكامل 1",
                true,
                3,
                "university",
            ),
            subj(
                "ENG101",
                "Academic English",
                "لغة إنجليزية أكاديمية",
                true,
                2,
                "university",
            ),
            subj(
                "RES101",
                "Research Methodology",
                "مناهج البحث العلمي",
                true,
                2,
                "university",
            ),
        ],
        "institute" | "training_center" => vec![
            subj(
                "IT-101",
                "Applied Computing",
                "الحاسوب التطبيقي",
                true,
                3,
                "institute",
            ),
            subj(
                "VOC-101",
                "Professional Skills",
                "المهارات المهنية",
                true,
                3,
                "institute",
            ),
            subj(
                "ENG-101",
                "Technical English",
                "اللغة الإنجليزية المهنية",
                true,
                2,
                "institute",
            ),
        ],
        _ => vec![
            subj("MATH-01", "Mathematics", "الرياضيات", true, 5, "school"),
            subj("SCI-01", "Science", "العلوم العامة", true, 4, "school"),
            subj(
                "ENG-01",
                "English Language",
                "اللغة الإنجليزية",
                true,
                4,
                "school",
            ),
            subj(
                "SOC-01",
                "Social Studies",
                "الدراسات الاجتماعية",
                true,
                3,
                "school",
            ),
            subj(
                "COMP-01",
                "Computer & IT",
                "الحاسوب وتكنولوجيا المعلومات",
                false,
                2,
                "school",
            ),
        ],
    }
}

pub(crate) fn standard_all_subjects() -> Vec<DefaultSubjectDef> {
    let mut all = default_subjects_for("school");
    all.extend(default_subjects_for("university"));
    all.extend(default_subjects_for("institute"));
    all
}

/// Generic regional fallback builder for countries in `setup-regions.json`
/// that do not yet have a dedicated per-country module.
pub(crate) fn build(code: String, region: Option<&SetupRegion>) -> CountryProfile {
    let now = Utc::now();
    CountryProfile {
        id: Uuid::nil(),
        name: region.map_or_else(|| code.clone(), |r| r.name.clone()),
        name_ar: region.map_or_else(|| code.clone(), |r| r.name_ar.clone()),
        default_locale: region.map_or_else(|| "en".into(), |r| r.language.clone()),
        default_timezone: region.map_or_else(|| "UTC".into(), |r| r.timezone.clone()),
        default_currency: region.map_or_else(|| "USD".into(), |r| r.currency.clone()),
        default_calendar: "gregorian".into(),
        metadata: serde_json::json!({}),
        country_code: code,
        is_active: true,
        version: 1,
        stages: Vec::new(),
        grading_policy: None,
        authorities: Vec::new(),
        default_subjects: standard_all_subjects(),
        calendar_template: None,
        created_at: now,
        updated_at: now,
    }
}
