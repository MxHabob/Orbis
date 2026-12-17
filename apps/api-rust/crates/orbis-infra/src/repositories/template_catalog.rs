use orbis_domain::errors::DomainError;
use sea_orm::{ConnectionTrait, Statement};
use serde_json::json;
use tracing::info;
use uuid::Uuid;

use super::template_assets;

pub const YEMEN_PREPRINTED_CERTIFICATE: &str = "academic.student-certificate-yemeni-preprinted";

const OBSOLETE_DUPLICATE_CODES: &[&str] = &[
    "academic.primary-grade-certificate",
    "academic.general-grade-certificate",
    "academic.monthly-report-card",
    "academic.midterm-report-card",
    "academic.annual-report-card",
    "academic.gov-official-certificate",
];

fn parse_json_column(row: &sea_orm::QueryResult, column: &str) -> Option<serde_json::Value> {
    row.try_get::<Option<serde_json::Value>>("", column)
        .ok()
        .flatten()
        .or_else(|| {
            row.try_get::<Option<String>>("", column)
                .ok()
                .flatten()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        })
}

async fn resolve_country_pack<C: ConnectionTrait>(
    db: &C,
    org_id: Uuid,
) -> Result<(Option<(String, Option<i32>)>, String), DomainError> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            "SELECT institution_type, settings, metadata FROM organizations WHERE id = $1",
            vec![org_id.into()],
        ))
        .await
        .map_err(|error| {
            DomainError::Internal(format!(
                "Failed to resolve organization country pack: {error}"
            ))
        })?;
    let Some(row) = row else {
        return Ok((None, "general".to_owned()));
    };
    let settings = parse_json_column(&row, "settings");
    let entity_profile = settings
        .as_ref()
        .and_then(|value| value.get("entity_profile"));
    let metadata = parse_json_column(&row, "metadata");

    let read_str = |obj: Option<&serde_json::Value>, key: &str| -> Option<String> {
        obj.and_then(|value| value.get(key))
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
    };
    let read_i32 = |obj: Option<&serde_json::Value>, key: &str| -> Option<i32> {
        obj.and_then(|value| value.get(key)).and_then(|value| {
            value
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .or_else(|| value.as_str().and_then(|s| s.trim().parse::<i32>().ok()))
        })
    };

    let institution_type = row
        .try_get::<Option<String>>("", "institution_type")
        .ok()
        .flatten()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .or_else(|| read_str(entity_profile, "institution_type"))
        .or_else(|| read_str(metadata.as_ref(), "institution_type"))
        .unwrap_or_else(|| "general".to_owned());

    let country_pack = read_str(entity_profile, "country_code")
        .or_else(|| read_str(metadata.as_ref(), "country_code"))
        .map(|code| {
            let version = read_i32(entity_profile, "country_profile_version")
                .or_else(|| read_i32(metadata.as_ref(), "country_profile_version"));
            (code.to_ascii_uppercase(), version)
        });
    Ok((country_pack, institution_type))
}

fn template_is_enabled_for_org(entity_type: &str, institution_type: &str) -> bool {
    if orbis_domain::entities::organization::InstitutionType::from_str_loose(institution_type)
        != orbis_domain::entities::organization::InstitutionType::General
    {
        return true;
    }
    matches!(
        entity_type.trim().to_ascii_lowercase().as_str(),
        "finance"
            | "organization"
            | "employee"
            | "hr"
            | "document"
            | "user"
            | "department"
            | "general"
    )
}

fn template_is_enabled_for_country(
    asset_country: Option<&str>,
    org_country_pack: &Option<(String, Option<i32>)>,
) -> bool {
    let Some(required_country) = asset_country else {
        return true;
    };
    org_country_pack
        .as_ref()
        .is_some_and(|(code, _)| code.eq_ignore_ascii_case(required_country))
}

async fn archive_ineligible_country_and_obsolete_templates<C: ConnectionTrait>(
    db: &C,
    org_id: Uuid,
    country_pack: &Option<(String, Option<i32>)>,
    asset_countries: &[(String, Option<String>)],
) -> Result<u64, DomainError> {
    let mut codes_to_remove: Vec<String> = OBSOLETE_DUPLICATE_CODES
        .iter()
        .map(|c| (*c).to_string())
        .collect();

    for (code, req_country) in asset_countries {
        if !template_is_enabled_for_country(req_country.as_deref(), country_pack) {
            codes_to_remove.push(code.clone());
        }
    }

    if codes_to_remove.is_empty() {
        return Ok(0);
    }

    let placeholders: Vec<String> = (2..=codes_to_remove.len() + 1)
        .map(|i| format!("${i}"))
        .collect();
    let sql = format!(
        "DELETE FROM report_templates \
         WHERE org_id = $1 AND code IN ({}) \
           AND is_system = TRUE \
           AND version = 1 AND published_version = 1 AND updated_at = created_at",
        placeholders.join(", ")
    );
    let mut values: Vec<sea_orm::Value> = Vec::with_capacity(codes_to_remove.len() + 1);
    values.push(org_id.into());
    for code in codes_to_remove {
        values.push(code.into());
    }

    let result = db
        .execute(Statement::from_sql_and_values(
            db.get_database_backend(),
            &sql,
            values,
        ))
        .await
        .map_err(|error| {
            DomainError::Internal(format!(
                "Failed to clean ineligible/obsolete templates: {error}"
            ))
        })?;
    Ok(result.rows_affected())
}

async fn archive_ineligible_general_templates<C: ConnectionTrait>(
    db: &C,
    org_id: Uuid,
    institution_type: &str,
) -> Result<u64, DomainError> {
    if orbis_domain::entities::organization::InstitutionType::from_str_loose(institution_type)
        != orbis_domain::entities::organization::InstitutionType::General
    {
        return Ok(0);
    }
    let result = db
        .execute(Statement::from_sql_and_values(
            db.get_database_backend(),
            "DELETE FROM report_templates \
             WHERE org_id = $1 AND is_system = TRUE \
               AND entity_type NOT IN ('finance', 'organization', 'employee', 'hr', 'document', 'user', 'department', 'general') \
               AND version = 1 AND published_version = 1 AND updated_at = created_at",
            vec![org_id.into()],
        ))
        .await
        .map_err(|error| {
            DomainError::Internal(format!(
                "Failed to archive education templates for general ERP organization: {error}"
            ))
        })?;
    Ok(result.rows_affected())
}

fn link_template_to_country_pack(
    document: &serde_json::Value,
    country_pack: &Option<(String, Option<i32>)>,
) -> (String, String) {
    let mut document = document.clone();
    let mut tags = vec!["templates".to_owned()];
    if let Some((code, version)) = country_pack {
        if let Some(meta) = document
            .get_mut("meta")
            .and_then(serde_json::Value::as_object_mut)
        {
            meta.insert(
                "countryPack".into(),
                json!({ "code": code, "version": version }),
            );
        }
        tags.push(format!("country:{code}"));
        if let Some(version) = version {
            tags.push(format!("country-profile:{version}"));
        }
    }
    (
        document.to_string(),
        serde_json::to_string(&tags).unwrap_or_else(|_| "[\"templates\"]".into()),
    )
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct SyncDefaultsSummary {
    pub templates_inserted: u64,
    pub templates_updated: u64,
    pub templates_skipped_customized: u64,
    pub templates_archived: u64,
}

pub async fn sync_master_templates_for_org<C: ConnectionTrait>(
    db: &C,
    org_id: Uuid,
    admin_id: Uuid,
    now: &str,
) -> Result<SyncDefaultsSummary, DomainError> {
    sync_master_templates_for_org_with_options(db, org_id, admin_id, now, false).await
}

pub async fn sync_master_templates_for_org_with_options<C: ConnectionTrait>(
    db: &C,
    org_id: Uuid,
    admin_id: Uuid,
    now: &str,
    force_reset: bool,
) -> Result<SyncDefaultsSummary, DomainError> {
    let entries = load_catalog_entries();
    let (country_pack, institution_type) = resolve_country_pack(db, org_id).await?;
    let now_dt = chrono::DateTime::parse_from_rfc3339(now)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now());
    let mut summary = SyncDefaultsSummary::default();
    summary.templates_archived =
        archive_ineligible_general_templates(db, org_id, &institution_type).await?;
    let country_pairs: Vec<(String, Option<String>)> = entries
        .iter()
        .map(|e| (e.code.to_string(), e.country_code.map(ToOwned::to_owned)))
        .collect();
    summary.templates_archived += archive_ineligible_country_and_obsolete_templates(
        db,
        org_id,
        &country_pack,
        &country_pairs,
    )
    .await?;

    for entry in &entries {
        if !template_is_enabled_for_org(entry.entity_type, &institution_type)
            || !template_is_enabled_for_country(entry.country_code, &country_pack)
        {
            continue;
        }
        let (doc_str, tags) = link_template_to_country_pack(&entry.document, &country_pack);
        let margins = entry.document["meta"]["pageSetup"]["margins"].to_string();

        let existing = db
            .query_one(Statement::from_sql_and_values(
                db.get_database_backend(),
                "SELECT id, is_system, status, version, published_version, (updated_at = created_at) AS is_untouched, (deleted_at IS NOT NULL) AS is_deleted \
                 FROM report_templates WHERE org_id = $1 AND code = $2 LIMIT 1",
                vec![org_id.into(), entry.code.into()],
            ))
            .await
            .map_err(|error| DomainError::Internal(format!("Failed to check template {}: {error}", entry.code)))?;

        match existing {
            None => {
                let tid = Uuid::new_v4();
                db.execute(Statement::from_sql_and_values(
                    db.get_database_backend(),
                    "INSERT INTO report_templates (id, org_id, code, name, name_ar, description, description_ar, document_type, entity_type, master_template_id, status, version, published_version, published_at, published_by, page_size, orientation, margins_json, document_json, locale, tags, is_system, is_default, created_by, deleted_at, created_at, updated_at) \
                     SELECT $1, $2, $3, $4, $5, $4, $5, $6, $7, NULL, 'published', 1, 1, $8, $9, $10, $11, $12, $13, 'ar', $14, TRUE, \
                     ($3 <> 'academic.student-certificate-yemeni-preprinted' AND NOT EXISTS (SELECT 1 FROM report_templates WHERE org_id = $2 AND document_type = $6 AND entity_type = $7 AND is_default = TRUE AND deleted_at IS NULL)), \
                     $9, NULL, $8, $8",
                    vec![
                        tid.into(), org_id.into(), entry.code.into(),
                        entry.name.into(), entry.name_ar.into(),
                        entry.document_type.into(), entry.entity_type.into(),
                        now_dt.into(), admin_id.into(),
                        entry.page_size.into(), entry.orientation.into(),
                        margins.into(), doc_str.into(), tags.into(),
                    ],
                ))
                .await
                .map_err(|error| DomainError::Internal(format!("Failed to insert template {}: {error}", entry.code)))?;
                summary.templates_inserted += 1;
            }
            Some(row) => {
                let is_system: bool = row.try_get("", "is_system").unwrap_or(false);
                let status: String = row.try_get("", "status").unwrap_or_default();
                let version: i32 = row.try_get("", "version").unwrap_or(0);
                let published_version: Option<i32> =
                    row.try_get("", "published_version").ok().flatten();
                let is_untouched: bool = row.try_get("", "is_untouched").unwrap_or(false);
                let is_deleted: bool = row.try_get("", "is_deleted").unwrap_or(false);

                if is_system && force_reset {
                    db.execute(Statement::from_sql_and_values(
                        db.get_database_backend(),
                        "UPDATE report_templates \
                         SET name = $3, name_ar = $4, page_size = $5, orientation = $6, margins_json = $7, document_json = $8, tags = $9, \
                             document_type = $10, entity_type = $11, \
                             status = 'published', version = 1, published_version = 1, deleted_at = NULL, updated_at = created_at \
                         WHERE org_id = $1 AND code = $2 AND is_system = TRUE",
                        vec![
                            org_id.into(), entry.code.into(),
                            entry.name.into(), entry.name_ar.into(),
                            entry.page_size.into(), entry.orientation.into(),
                            margins.into(), doc_str.into(), tags.into(),
                            entry.document_type.into(), entry.entity_type.into(),
                        ],
                    ))
                    .await
                    .map_err(|error| DomainError::Internal(format!("Failed to reset template {}: {error}", entry.code)))?;
                    summary.templates_updated += 1;
                } else if is_system
                    && !is_deleted
                    && status == "published"
                    && version == 1
                    && published_version == Some(1)
                    && is_untouched
                {
                    db.execute(Statement::from_sql_and_values(
                        db.get_database_backend(),
                        "UPDATE report_templates \
                         SET name = $3, name_ar = $4, page_size = $5, orientation = $6, margins_json = $7, document_json = $8, tags = $9, \
                             document_type = $10, entity_type = $11 \
                         WHERE org_id = $1 AND code = $2 AND is_system = TRUE AND status = 'published' AND version = 1 AND published_version = 1 AND updated_at = created_at AND deleted_at IS NULL",
                        vec![
                            org_id.into(), entry.code.into(),
                            entry.name.into(), entry.name_ar.into(),
                            entry.page_size.into(), entry.orientation.into(),
                            margins.into(), doc_str.into(), tags.into(),
                            entry.document_type.into(), entry.entity_type.into(),
                        ],
                    ))
                    .await
                    .map_err(|error| DomainError::Internal(format!("Failed to update template {}: {error}", entry.code)))?;
                    summary.templates_updated += 1;
                } else {
                    summary.templates_skipped_customized += 1;
                }
            }
        }
    }

    Ok(summary)
}

pub async fn provision_master_templates<C: ConnectionTrait>(
    db: &C,
    org_id: Uuid,
    admin_id: Uuid,
    now: &str,
) -> Result<(), DomainError> {
    info!(
        "Provisioning country-aware ERP document templates for org_id={}",
        org_id
    );
    sync_master_templates_for_org(db, org_id, admin_id, now).await?;
    Ok(())
}

/// Resolve the stock layout for a roster source without materializing the full catalog.
pub fn stock_roster_layout(code: &str) -> Option<serde_json::Value> {
    load_catalog_entries()
        .into_iter()
        .find(|e| e.code == code)
        .map(|e| e.document)
}

pub fn default_teacher_manual_grade_sheet_template() -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    serde_json::Value,
) {
    get_master_template_definitions()
        .into_iter()
        .find(|t| t.0 == "academic.teacher-manual-grade-sheet")
        .expect("academic.teacher-manual-grade-sheet asset must exist")
}

pub fn default_student_manual_attendance_sheet_template() -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    serde_json::Value,
) {
    get_master_template_definitions()
        .into_iter()
        .find(|t| t.0 == "academic.student-manual-attendance-sheet")
        .expect("academic.student-manual-attendance-sheet asset must exist")
}

fn load_catalog_entries() -> Vec<template_assets::LoadedTemplateAsset> {
    let mut entries = template_assets::load_asset_templates();
    let (code, name, name_ar, entity_type, document_type, page_size, orientation, document) =
        default_yemen_preprinted_certificate();
    entries.push(template_assets::LoadedTemplateAsset {
        code,
        country_code: Some("YE"),
        name,
        name_ar,
        entity_type,
        document_type,
        page_size,
        orientation,
        document,
    });
    entries
}

pub fn get_master_template_definitions() -> Vec<(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    serde_json::Value,
)> {
    load_catalog_entries()
        .into_iter()
        .map(|e| {
            (
                e.code,
                e.name,
                e.name_ar,
                e.entity_type,
                e.document_type,
                e.page_size,
                e.orientation,
                e.document,
            )
        })
        .collect()
}

pub(crate) fn default_yemen_preprinted_certificate() -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    serde_json::Value,
) {
    let name = "Yemen Certificate — Preprinted A4 (Data Only)";
    let name_ar = "شهادة اليمن — تعبئة ورقة الوزارة (A4)";
    let mut children = Vec::new();
    let mut variables = serde_json::Map::new();
    let mut field = |key: &str, x: f64, y: f64, width: f64, rtl: bool, align: &str| {
        variables.insert(key.to_string(), json!({ "source": key, "type": "string" }));
        children.push(json!({
            "type": "Text", "id": key.replace('.', "-"),
            "props": {
                "content": format!("{{{{{key}}}}}"), "fontSize": 8,
                "fontFamily": "Noto Sans Arabic", "color": "#000000",
                "textAlign": align, "direction": if rtl { "rtl" } else { "ltr" }
            },
            "position": { "x": x * 210.0 / 902.0, "y": y * 297.0 / 1280.0,
                          "width": width * 210.0 / 902.0, "height": 6.0 }
        }));
    };
    for (key, x, y, width, rtl, align) in [
        ("AcademicCalendar.name", 386., 250., 130., true, "center"),
        ("org.name_ar", 652., 269., 163., true, "start"),
        ("org.name", 99., 269., 140., false, "start"),
        ("student.grade_level", 648., 293., 172., true, "start"),
        ("student.grade_level", 92., 291., 146., false, "start"),
        ("student.section_name_ar", 503., 292., 92., true, "start"),
        ("student.section_name_en", 315., 291., 100., false, "start"),
        ("student.name_ar", 516., 326., 296., true, "start"),
        ("student.name_en", 188., 326., 304., false, "start"),
        ("student.sex_ar", 705., 355., 70., true, "center"),
        ("student.sex_en", 253., 355., 62., false, "center"),
        ("student.nationality", 507., 355., 96., true, "center"),
        ("student.birth_date", 701., 382., 76., false, "center"),
        ("student.birth_date", 251., 382., 64., false, "center"),
        ("student.birth_place", 701., 411., 76., true, "center"),
        ("student.section_name_ar", 507., 411., 96., true, "center"),
        ("student.section_name_en", 414., 409., 84., false, "center"),
        ("student.student_number", 253., 442., 154., false, "center"),
        ("student.school_number", 595., 442., 179., false, "center"),
        ("summary.total_score", 158., 931., 79., false, "center"),
        ("summary.total_score", 672., 933., 60., false, "center"),
        ("summary.totalInWords", 461., 932., 201., true, "center"),
        ("summary.totalInWordsEn", 247., 931., 201., false, "start"),
        ("summary.resultText", 621., 962., 154., true, "center"),
        ("summary.resultTextEn", 126., 960., 125., false, "center"),
        ("summary.appreciation", 621., 989., 154., true, "center"),
        ("summary.appreciationEn", 126., 988., 125., false, "center"),
        ("summary.percentage", 359., 962., 150., false, "center"),
        ("summary.rank", 359., 988., 150., false, "center"),
    ] {
        field(key, x, y, width, rtl, align);
    }
    for (row, y) in [582., 608., 635., 662., 689., 716., 743., 770.]
        .into_iter()
        .enumerate()
    {
        for (key, x, width) in [
            ("annual", 168., 70.),
            ("term2Total", 248., 72.),
            ("term2Exam", 330., 70.),
            ("term2Coursework", 410., 70.),
            ("term1Total", 490., 74.),
            ("term1Exam", 574., 69.),
            ("term1Coursework", 654., 79.),
        ] {
            field(
                &format!("subjectSlots.row{row}.{key}"),
                x,
                y + 3.0 * (x / 902.0),
                width,
                false,
                "center",
            );
        }
    }
    for (index, child) in children.iter_mut().enumerate() {
        child["id"] = json!(format!("ministry-field-{index}"));
    }
    (
        YEMEN_PREPRINTED_CERTIFICATE,
        name,
        name_ar,
        "student",
        "ANNUAL_CERTIFICATE",
        "A4",
        "portrait",
        json!({
            "version": "2.0",
            "meta": {
                "name": name, "nameAr": name_ar,
                "documentType": "ANNUAL_CERTIFICATE", "entityType": "student", "locale": "ar",
                "pageSetup": { "size": "A4", "orientation": "portrait", "unit": "mm",
                               "margins": { "top": 0, "bottom": 0, "left": 0, "right": 0 } }
            },
            "variables": variables,
            "pages": [{ "type": "Page", "id": "p1", "children": children }]
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_template_catalog_layout_and_pdf_smoke() {
        use docforge_engine::{
            layout::LayoutEngine,
            model::document::TemplateDocument,
            render::{
                font_cache::FontCache,
                pdf_renderer::{PdfRenderConfig, render_to_pdf},
            },
        };

        let fonts = FontCache::with_system_fonts();
        let engine = LayoutEngine::new(&fonts);
        let templates = get_master_template_definitions();
        assert!(!templates.is_empty());
        for (code, _, _, _, _, _, _, design) in &templates {
            let template: TemplateDocument = serde_json::from_value(design.clone())
                .unwrap_or_else(|error| panic!("{code}: {error}"));
            let layout = engine
                .layout(&template, &serde_json::json!({}))
                .unwrap_or_else(|error| panic!("{code}: {error}"));
            let pdf = render_to_pdf(&layout, &fonts, &PdfRenderConfig::default())
                .unwrap_or_else(|error| panic!("{code}: {error}"));
            assert!(pdf.bytes.starts_with(b"%PDF-"), "{code}");
        }
    }

    #[test]
    fn country_packs_are_isolated_by_country_code() {
        let entries = load_catalog_entries();
        let ye_pack = Some(("YE".to_string(), Some(1)));
        let sa_pack = Some(("SA".to_string(), Some(1)));

        let sa_cert = entries
            .iter()
            .find(|e| e.code == "academic.student-certificate-saudi")
            .unwrap();
        assert!(template_is_enabled_for_country(
            sa_cert.country_code,
            &sa_pack
        ));
        assert!(!template_is_enabled_for_country(
            sa_cert.country_code,
            &ye_pack
        ));

        let ye_cert = entries
            .iter()
            .find(|e| e.code == "academic.student-certificate-yemeni")
            .unwrap();
        assert!(template_is_enabled_for_country(
            ye_cert.country_code,
            &ye_pack
        ));
        assert!(!template_is_enabled_for_country(
            ye_cert.country_code,
            &sa_pack
        ));
    }
}
