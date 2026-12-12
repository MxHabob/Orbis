use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateAssetFile {
    pub code: String,
    #[serde(default)]
    pub country_code: Option<String>,
    pub name: String,
    pub name_ar: String,
    pub entity_type: String,
    pub document_type: String,
    pub page_size: String,
    pub orientation: String,
    pub document: Value,
}

pub struct LoadedTemplateAsset {
    pub code: &'static str,
    pub country_code: Option<&'static str>,
    pub name: &'static str,
    pub name_ar: &'static str,
    pub entity_type: &'static str,
    pub document_type: &'static str,
    pub page_size: &'static str,
    pub orientation: &'static str,
    pub document: Value,
}

const COMMON_ASSETS: &[&str] = &[
    include_str!("../../assets/templates/common/administration.student-id-card.json"),
    include_str!("../../assets/templates/common/administration.staff-id-card.json"),
    include_str!("../../assets/templates/common/administration.enrollment-certificate.json"),
    include_str!("../../assets/templates/common/administration.organization-letterhead.json"),
    include_str!("../../assets/templates/common/academic.student-term-report-card.json"),
    include_str!("../../assets/templates/common/academic.official-transcript.json"),
    include_str!("../../assets/templates/common/academic.teacher-manual-grade-sheet.json"),
    include_str!("../../assets/templates/common/academic.student-manual-attendance-sheet.json"),
    include_str!("../../assets/templates/common/academic.class-schedule.json"),
    include_str!("../../assets/templates/common/examinations.student-exam-card.json"),
    include_str!("../../assets/templates/common/exam.envelope-opening-form.json"),
    include_str!("../../assets/templates/common/exam.envelope-closing-form.json"),
    include_str!("../../assets/templates/common/students.registration-form.json"),
    include_str!("../../assets/templates/common/students.transfer-form.json"),
    include_str!("../../assets/templates/common/students.withdrawal-form.json"),
    include_str!("../../assets/templates/common/finance.payment-receipt.json"),
    include_str!("../../assets/templates/common/finance.disbursement-voucher.json"),
    include_str!("../../assets/templates/common/finance.journal-voucher.json"),
    include_str!("../../assets/templates/common/finance.accounting-report.json"),
    include_str!("../../assets/templates/common/finance.account-statement.json"),
];

const COUNTRY_ASSETS: &[(&str, &str)] = &[
    (
        "YE",
        include_str!(
            "../../assets/templates/countries/YE/academic.student-certificate-yemeni.json"
        ),
    ),
    (
        "SA",
        include_str!("../../assets/templates/countries/SA/academic.student-certificate-saudi.json"),
    ),
    (
        "EG",
        include_str!("../../assets/templates/countries/EG/academic.student-certificate-egypt.json"),
    ),
];

fn leak_str(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

pub fn load_asset_templates() -> Vec<LoadedTemplateAsset> {
    let mut out = Vec::with_capacity(COMMON_ASSETS.len() + COUNTRY_ASSETS.len());

    for raw in COMMON_ASSETS {
        let parsed: TemplateAssetFile =
            serde_json::from_str(raw).expect("embedded common template asset JSON must be valid");
        out.push(LoadedTemplateAsset {
            code: leak_str(parsed.code),
            country_code: parsed.country_code.map(leak_str),
            name: leak_str(parsed.name),
            name_ar: leak_str(parsed.name_ar),
            entity_type: leak_str(parsed.entity_type),
            document_type: leak_str(parsed.document_type),
            page_size: leak_str(parsed.page_size),
            orientation: leak_str(parsed.orientation),
            document: parsed.document,
        });
    }

    for (country, raw) in COUNTRY_ASSETS {
        let parsed: TemplateAssetFile =
            serde_json::from_str(raw).expect("embedded country template asset JSON must be valid");
        out.push(LoadedTemplateAsset {
            code: leak_str(parsed.code),
            country_code: Some(*country),
            name: leak_str(parsed.name),
            name_ar: leak_str(parsed.name_ar),
            entity_type: leak_str(parsed.entity_type),
            document_type: leak_str(parsed.document_type),
            page_size: leak_str(parsed.page_size),
            orientation: leak_str(parsed.orientation),
            document: parsed.document,
        });
    }

    out
}
