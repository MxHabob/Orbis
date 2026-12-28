use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::Value;
use std::sync::OnceLock;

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
    include_str!("../../assets/templates/common/examinations.hall-register.json"),
    include_str!("../../assets/templates/common/examinations.committee-door-sign.json"),
    include_str!("../../assets/templates/common/examinations.committee-door-roster.json"),
    include_str!("../../assets/templates/common/examinations.secret-grade-sheet.json"),
    include_str!("../../assets/templates/common/examinations.control-grade-sheet.json"),
    include_str!("../../assets/templates/common/examinations.exam-schedule.json"),
    include_str!("../../assets/templates/common/examinations.secret-handover.json"),
    include_str!("../../assets/templates/common/examinations.control-reconciliation-audit.json"),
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

// Registers share the schedule's print geometry, branding and sign-off area.
fn exam_registers() -> Vec<LoadedTemplateAsset> {
    let base: TemplateAssetFile = serde_json::from_str(include_str!(
        "../../assets/templates/common/examinations.exam-schedule.json"
    ))
    .expect("invalid exam schedule template");
    let mut registers = Vec::new();
    type Register = (
        &'static str,
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str, &'static str, u8)],
    );
    let definitions: &[Register] = &[
        (
            "examinations.seating-distribution",
            "Exam Hall Seating Distribution Matrix",
            "جدول توزيع المقاعد وأرقام الجلوس باللجان",
            &[
                ("seq", "Seq", "م", 5),
                ("seating_number", "Seating Number", "رقم الجلوس", 16),
                ("student_number", "Student Number", "رقم الطالب", 16),
                ("student_name", "Student Name", "اسم الطالب", 31),
                ("section_name", "Section Name", "الشعبة", 16),
                ("room_name", "Room Name", "القاعة", 16),
            ],
        ),
        (
            "examinations.proctor-roster",
            "Exam Proctors & Invigilators Duty Roster",
            "جدول مواعيد وتوزيع المراقبين والمشرفين على اللجان",
            &[
                ("seq", "Seq", "م", 4),
                ("date", "Date", "التاريخ", 11),
                ("start_time", "Start Time", "من", 8),
                ("end_time", "End Time", "إلى", 8),
                ("subject", "Subject", "المادة", 14),
                ("section", "Section", "الشعبة", 11),
                ("room", "Room", "القاعة", 11),
                ("person_name", "Proctor", "المراقب", 21),
                ("is_chief", "Is Chief", "رئيس اللجنة", 12),
            ],
        ),
        (
            "examinations.secret-mapping",
            "Control Secret Numbers Mapping Matrix",
            "كشف مطابقة الأرقام السرية للكنترول المركزي",
            &[
                ("sequence", "Sequence", "م", 5),
                ("secret_number", "Secret Number", "الرقم السري", 16),
                ("seating_number", "Seating Number", "رقم الجلوس", 16),
                ("student_name", "Student Name", "اسم الطالب", 31),
                ("room_name", "Room Name", "القاعة", 16),
                ("subject_name", "Subject Name", "المادة", 16),
            ],
        ),
        (
            "examinations.secret-marking-roster",
            "Secret Number Exam Marking Roster",
            "كشف رصد الاختبار بالرقم السري دون أسماء",
            &[
                ("sequence", "Sequence", "م", 10),
                ("secret_number", "Secret Number", "الرقم السري", 30),
                ("subject_name", "Subject Name", "المادة", 30),
                ("score", "Score", "الدرجة", 30),
            ],
        ),
        (
            "examinations.unattended-log",
            "Recorded Grade Absences for Scheduled Subjects",
            "سجل الغياب المرصود في درجات المواد المجدولة",
            &[
                ("seq", "Seq", "م", 4),
                ("date", "Date", "التاريخ", 13),
                ("subject", "Subject", "المادة", 16),
                ("section", "Section", "الشعبة", 13),
                ("person_number", "Person Number", "رقم الطالب", 13),
                ("person_name", "Student", "اسم الطالب", 23),
                ("notes", "Notes", "ملاحظات", 18),
            ],
        ),
        (
            "examinations.committee-distribution",
            "Committee Distribution Master Roster",
            "كشف توزيع الطلاب على اللجان",
            &[
                ("seq", "Seq", "م", 5),
                ("committee_code", "Committee Code", "اللجنة", 16),
                ("subgroup_label", "Subgroup Label", "المجموعة", 16),
                ("seating_number", "Seating Number", "رقم الجلوس", 16),
                ("student_name", "Student Name", "اسم الطالب", 31),
                ("section_name", "Section Name", "الشعبة", 16),
            ],
        ),
        (
            "examinations.seating-numbers",
            "Exam Seating Numbers Roster",
            "كشف أرقام الجلوس للطلاب",
            &[
                ("seq", "Seq", "م", 6),
                ("seating_number", "Seating Number", "رقم الجلوس", 19),
                ("student_number", "Student Number", "رقم الطالب", 19),
                ("student_name", "Student Name", "اسم الطالب", 37),
                ("section_name", "Section Name", "الشعبة", 19),
            ],
        ),
    ];
    for &(code, name, name_ar, fields) in definitions {
        let mut document = base.document.clone();
        document["variables"] = serde_json::json!({
            "rows":{"source":"rows","type":"array","label":"Register rows","labelAr":"صفوف الكشف"}
        });
        document["meta"]["name"] = name.into();
        document["meta"]["nameAr"] = name_ar.into();
        let is_portrait = matches!(
            code,
            "examinations.committee-distribution"
                | "examinations.seating-distribution"
                | "examinations.seating-numbers"
        );
        let orientation = if is_portrait { "portrait" } else { "landscape" };
        if is_portrait {
            document["meta"]["pageSetup"]["orientation"] = "portrait".into();
        }
        let children = document["pages"][0]["children"]
            .as_array_mut()
            .expect("exam page");
        children.retain(|node| node["id"] != "schedule-period");
        for node in children {
            if is_portrait {
                node["position"]["width"] = 186.into();
            }
            if node["id"] == "signatures" {
                node["props"]["content"]="إعداد  ...............................                 الاعتماد  ...............................".into();
                if is_portrait {
                    node["position"]["y"] = 268.into();
                    node["position"]["height"] = 15.into();
                }
            } else if node["id"] == "title" {
                let suffix = match code {
                    "examinations.seating-distribution" => " — {{room_name}}",
                    "examinations.committee-distribution" => " — {{committee_name}}",
                    _ => "",
                };
                node["props"]["content"] =
                    format!("{{{{$org.name_ar}}}}\n{name_ar}{suffix}").into();
            } else if node["type"] == "Table" {
                node["props"]["style"]
                    .as_object_mut()
                    .expect("table style")
                    .remove("autoShrink");
                if is_portrait {
                    node["position"]["y"] = 34.into();
                    node["position"]["height"] = 230.into();
                    node["props"]["style"]["fontSize"] = 10.into();
                    node["props"]["style"]["rowHeight"] = 25.into();
                    node["props"]["style"]["autoShrink"] = true.into();
                }
                node["props"]
                    .as_object_mut()
                    .expect("table props")
                    .remove("columnsSource");
                node["props"]["columns"] = fields.iter().map(|(field, header, ar, width)| serde_json::json!({
                    "field": field, "header": header, "headerAr": ar, "width": format!("{width}%"),
                    "alignment":"center", "headerAlignment":"center"
                })).collect::<Vec<_>>().into();
            }
        }
        registers.push(LoadedTemplateAsset {
            code,
            name,
            name_ar,
            country_code: None,
            entity_type: "exam_session",
            document_type: "REPORT",
            page_size: "A4",
            orientation,
            document,
        });
    }
    registers
}

pub(super) fn stock_exam_layout(code: &str) -> Option<&'static LoadedTemplateAsset> {
    if !matches!(
        code,
        "examinations.seating-distribution"
            | "examinations.seating-numbers"
            | "examinations.committee-distribution"
            | "examinations.committee-door-roster"
            | "examinations.exam-schedule"
    ) {
        return None;
    }
    static DESIGNS: OnceLock<Vec<LoadedTemplateAsset>> = OnceLock::new();
    DESIGNS
        .get_or_init(|| {
            load_asset_templates()
                .into_iter()
                .filter(|entry| entry.code.starts_with("examinations."))
                .collect()
        })
        .iter()
        .find(|entry| entry.code == code)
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

    out.extend(exam_registers());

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

/// Returns the embedded Orbis brand logo as a `data:image/png;base64,...` URI.
pub fn orbis_logo_data_uri() -> &'static str {
    static LOGO: OnceLock<String> = OnceLock::new();
    LOGO.get_or_init(|| {
        let encoded = STANDARD.encode(include_bytes!("../../assets/branding/orbis-logo.png"));
        format!("data:image/png;base64,{encoded}")
    })
}

/// Resolves a country emblem `data:image/png;base64,...` URI by country code or name.
/// Returns `None` for countries that do not have a bundled emblem asset so one
/// country's emblem is never shown on another country's documents.
pub fn country_emblem_data_uri(country_hint: Option<&str>) -> Option<&'static str> {
    let hint = country_hint?.trim();
    if hint.eq_ignore_ascii_case("YE")
        || hint.to_ascii_lowercase().contains("yemen")
        || hint.contains("اليمن")
    {
        static YE_EMBLEM: OnceLock<String> = OnceLock::new();
        return Some(YE_EMBLEM.get_or_init(|| {
            let encoded = STANDARD.encode(include_bytes!(
                "../../assets/templates/countries/YE/emblem.png"
            ));
            format!("data:image/png;base64,{encoded}")
        }));
    }
    None
}
