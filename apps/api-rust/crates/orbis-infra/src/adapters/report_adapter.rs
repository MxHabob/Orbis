//! Report infrastructure adapters — renderers, registries, and org context.
//!
//! The application layer selects an exporter through the DocumentRenderer port.
//! This adapter uses Tera for HTML and DocForge for PDF layout and rendering.

use async_trait::async_trait;
use orbis_app::ports::reporting::*;
use orbis_app::services::OrgContextResolver;
use orbis_domain::entities::report::*;
use orbis_domain::errors::DomainError;
use sea_orm::DatabaseConnection;
use std::collections::HashMap;
use std::io::{Cursor, Write};
use tera::{Context, Tera};
use uuid::Uuid;
use zip::write::FileOptions;
use zip::{CompressionMethod, ZipWriter};

const MAX_REPORT_ROWS: usize = 5_000;

fn push_period_tree_filter(
    sql: &mut String,
    values: &mut Vec<sea_orm::Value>,
    column_expr: &str,
    period_id: Uuid,
) {
    values.push(period_id.into());
    let idx = values.len();
    sql.push_str(&format!(
        " AND {column_expr} IN (\
            WITH RECURSIVE period_tree AS (\
                SELECT id FROM academic_periods WHERE id = ${idx} AND org_id = $1 \
                UNION ALL \
                SELECT ap.id FROM academic_periods ap \
                INNER JOIN period_tree pt ON ap.parent_id = pt.id \
                WHERE ap.org_id = $1\
            ) SELECT id FROM period_tree\
        )"
    ));
}

async fn resolve_default_period_id(
    calendar_repo: &CalendarRepoImpl,
    org_id: Uuid,
) -> Result<Uuid, DomainError> {
    let periods = AcademicPeriodRepository::find_by_org(calendar_repo, org_id).await?;
    let active = periods
        .iter()
        .find(|p| {
            matches!(
                p.state,
                orbis_domain::entities::academic_period::AcademicPeriodState::ActiveTeaching
                    | orbis_domain::entities::academic_period::AcademicPeriodState::FinalExams
                    | orbis_domain::entities::academic_period::AcademicPeriodState::GradeSubmission
            )
        })
        .or_else(|| periods.first());
    active
        .map(|p| p.id)
        .ok_or_else(|| DomainError::Validation("No academic period found for organization".into()))
}

fn report_row_limit_summary(returned_rows: usize) -> Vec<ParameterSummaryItem> {
    if returned_rows < MAX_REPORT_ROWS {
        return Vec::new();
    }
    vec![ParameterSummaryItem {
        label: "Row limit".into(),
        label_ar: "حد الصفوف".into(),
        value: "This report is capped at 5,000 rows; narrow the filters to confirm the result is complete".into(),
        value_ar: "هذا التقرير محدود بـ5000 صف؛ ضيّق عوامل التصفية للتحقق من اكتمال النتيجة".into(),
    }]
}

pub(crate) fn student_sort_clause(
    settings: &orbis_domain::entities::settings::StudentSortSettings,
    student_alias: &str,
) -> String {
    use orbis_domain::entities::settings::{StudentSortDirection, StudentSortField};

    let criteria = settings.criteria();
    let mut clauses = Vec::new();
    for criterion in &criteria {
        let direction = match criterion.direction {
            StudentSortDirection::Asc => "ASC",
            StudentSortDirection::Desc => "DESC",
        };
        let columns = match criterion.field {
            StudentSortField::StudentNumber => vec![
                format!("LENGTH({student_alias}.student_number)"),
                format!("{student_alias}.student_number"),
            ],
            StudentSortField::Name => vec![
                "COALESCE(p.normalized_name, LOWER(COALESCE(NULLIF(TRIM(p.first_name_ar), ''), NULLIF(TRIM(p.first_name), ''), '')))".to_string(),
            ],
            StudentSortField::CreatedAt => vec![format!("{student_alias}.created_at")],
            StudentSortField::AdmittedAt => vec![format!("{student_alias}.admitted_at")],
            StudentSortField::Status => vec![format!("{student_alias}.status")],
            StudentSortField::BirthDate => vec!["p.birth_date".to_string()],
            StudentSortField::Gender => vec!["p.gender".to_string()],
            StudentSortField::Section => vec![format!(
                "COALESCE((SELECT COALESCE(NULLIF(TRIM(sec.name_ar), ''), NULLIF(TRIM(sec.name), ''), sec.code, '') FROM enrollments e JOIN sections sec ON sec.id = e.section_id WHERE e.student_id = {student_alias}.id AND e.org_id = {student_alias}.org_id AND e.status IN ('active', 'pending_approval') ORDER BY e.created_at DESC LIMIT 1), '')"
            )],
        };
        clauses.extend(
            columns
                .into_iter()
                .map(|column| format!("{column} {direction}")),
        );
    }
    if !criteria
        .iter()
        .any(|criterion| criterion.field == StudentSortField::StudentNumber)
    {
        clauses.push(format!("LENGTH({student_alias}.student_number) ASC"));
        clauses.push(format!("{student_alias}.student_number ASC"));
    }
    clauses.push(format!("{student_alias}.id ASC"));
    clauses.join(", ")
}

// ═══════════════════════════════════════════════════════════════
// DATA PROVIDER REGISTRY
// ═══════════════════════════════════════════════════════════════

/// In-memory registry for data providers. Providers are registered
/// at startup; no central match dispatch.
pub struct InMemoryDataProviderRegistry {
    providers: HashMap<String, Box<dyn ReportDataProvider>>,
}

impl InMemoryDataProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
        }
    }
}

impl DataProviderRegistry for InMemoryDataProviderRegistry {
    fn get_provider(&self, key: &str) -> Option<&dyn ReportDataProvider> {
        self.providers.get(key).map(|p| p.as_ref())
    }

    fn register_provider(&mut self, provider: Box<dyn ReportDataProvider>) {
        let key = provider.provider_key().to_string();
        self.providers.insert(key, provider);
    }

    fn list_provider_keys(&self) -> Vec<&str> {
        self.providers.keys().map(|k| k.as_str()).collect()
    }
}

// ═══════════════════════════════════════════════════════════════
// RENDERER REGISTRY
// ═══════════════════════════════════════════════════════════════

pub struct InMemoryRendererRegistry {
    renderers: Vec<Box<dyn DocumentRenderer>>,
}

impl InMemoryRendererRegistry {
    pub fn new() -> Self {
        Self {
            renderers: Vec::new(),
        }
    }
}

impl RendererRegistry for InMemoryRendererRegistry {
    fn get_renderer(&self, format: &OutputFormat) -> Option<&dyn DocumentRenderer> {
        self.renderers
            .iter()
            .find(|r| r.supported_format() == *format)
            .map(|r| r.as_ref())
    }

    fn register_renderer(&mut self, renderer: Box<dyn DocumentRenderer>) {
        self.renderers.push(renderer);
    }
}

// ═══════════════════════════════════════════════════════════════
// JSON RENDERER
// ═══════════════════════════════════════════════════════════════

pub struct JsonRenderer;

#[async_trait]
impl DocumentRenderer for JsonRenderer {
    fn supported_format(&self) -> OutputFormat {
        OutputFormat::Json
    }

    async fn render(
        &self,
        dataset: &ReportDataset,
        _locale: &ReportLocale,
        _template: Option<&ReportTemplate>,
        _master: Option<&ReportTemplate>,
    ) -> Result<ExportResult, DomainError> {
        let json = serde_json::to_vec_pretty(dataset)
            .map_err(|e| DomainError::Internal(format!("JSON serialization failed: {}", e)))?;
        let size = json.len() as u64;
        let filename = format!("{}.json", dataset.report_code.replace('.', "_"));
        Ok(ExportResult {
            format: OutputFormat::Json,
            mime_type: "application/json".into(),
            filename,
            data: json,
            size,
        })
    }
}

/// DataOnly uses the same JSON format.
pub struct DataOnlyRenderer;

#[async_trait]
impl DocumentRenderer for DataOnlyRenderer {
    fn supported_format(&self) -> OutputFormat {
        OutputFormat::DataOnly
    }

    async fn render(
        &self,
        dataset: &ReportDataset,
        _locale: &ReportLocale,
        _template: Option<&ReportTemplate>,
        _master: Option<&ReportTemplate>,
    ) -> Result<ExportResult, DomainError> {
        let json = serde_json::to_vec(dataset)
            .map_err(|e| DomainError::Internal(format!("JSON serialization failed: {}", e)))?;
        let size = json.len() as u64;
        Ok(ExportResult {
            format: OutputFormat::DataOnly,
            mime_type: "application/json".into(),
            filename: format!("{}.json", dataset.report_code.replace('.', "_")),
            data: json,
            size,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// CSV RENDERER
// ═══════════════════════════════════════════════════════════════

pub struct CsvRenderer;

fn csv_text_field(value: &str) -> String {
    // Spreadsheet applications may evaluate untrusted text as a formula when
    // it starts with a formula marker (possibly after whitespace/control chars).
    let formula_like = value
        .trim_start_matches(|character: char| character.is_whitespace() || character.is_control())
        .chars()
        .next()
        .is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'));
    let safe_value = if formula_like {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    if safe_value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe_value.replace('"', "\"\""))
    } else {
        safe_value
    }
}

#[async_trait]
impl DocumentRenderer for CsvRenderer {
    fn supported_format(&self) -> OutputFormat {
        OutputFormat::Csv
    }

    async fn render(
        &self,
        dataset: &ReportDataset,
        locale: &ReportLocale,
        _template: Option<&ReportTemplate>,
        _master: Option<&ReportTemplate>,
    ) -> Result<ExportResult, DomainError> {
        let mut csv_data = String::new();

        // Header row
        let headers: Vec<&str> = dataset
            .columns
            .iter()
            .filter(|c| c.visible)
            .map(|c| {
                if matches!(locale, ReportLocale::Ar) && !c.header_ar.is_empty() {
                    c.header_ar.as_str()
                } else {
                    c.header.as_str()
                }
            })
            .collect();
        csv_data.push_str(
            &headers
                .iter()
                .map(|header| csv_text_field(header))
                .collect::<Vec<_>>()
                .join(","),
        );
        csv_data.push('\n');

        // Data rows
        let visible_keys: Vec<&str> = dataset
            .columns
            .iter()
            .filter(|c| c.visible)
            .map(|c| c.key.as_str())
            .collect();

        for row in &dataset.rows {
            let values: Vec<String> = visible_keys
                .iter()
                .map(|key| {
                    let val = row.get(*key).cloned().unwrap_or(serde_json::Value::Null);
                    match val {
                        serde_json::Value::String(s) => csv_text_field(&s),
                        serde_json::Value::Number(n) => n.to_string(),
                        serde_json::Value::Bool(b) => b.to_string(),
                        serde_json::Value::Null => String::new(),
                        _ => val.to_string(),
                    }
                })
                .collect();
            csv_data.push_str(&values.join(","));
            csv_data.push('\n');
        }

        let bytes = csv_data.into_bytes();
        // Prepend BOM for Excel Arabic support
        let mut bom_bytes = vec![0xEF, 0xBB, 0xBF];
        bom_bytes.extend_from_slice(&bytes);
        let size = bom_bytes.len() as u64;

        Ok(ExportResult {
            format: OutputFormat::Csv,
            mime_type: "text/csv; charset=utf-8".into(),
            filename: format!("{}.csv", dataset.report_code.replace('.', "_")),
            data: bom_bytes,
            size,
        })
    }
}

pub struct XlsxRenderer;

#[async_trait]
impl DocumentRenderer for XlsxRenderer {
    fn supported_format(&self) -> OutputFormat {
        OutputFormat::Xlsx
    }

    async fn render(
        &self,
        dataset: &ReportDataset,
        locale: &ReportLocale,
        _template: Option<&ReportTemplate>,
        _master: Option<&ReportTemplate>,
    ) -> Result<ExportResult, DomainError> {
        let visible_columns: Vec<_> = dataset
            .columns
            .iter()
            .filter(|column| column.visible)
            .collect();
        let mut worksheet = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
        );
        if matches!(locale, ReportLocale::Ar) {
            worksheet.push_str(r#"<sheetViews><sheetView rightToLeft="1" workbookViewId="0"><pane ySplit="1" topLeftCell="A2" state="frozen"/></sheetView></sheetViews>"#);
        }
        let arabic = matches!(locale, ReportLocale::Ar);
        if dataset.report_code.starts_with("rep.exam.") {
            worksheet.push_str("<cols>");
            for (index, column) in visible_columns.iter().enumerate() {
                let number = index + 1;
                let content_width = dataset
                    .rows
                    .iter()
                    .take(120)
                    .filter_map(|row| row.get(&column.key).and_then(serde_json::Value::as_str))
                    .map(|v| v.chars().count())
                    .max()
                    .unwrap_or(0);
                let label = if arabic {
                    &column.header_ar
                } else {
                    &column.header
                };
                let width = (label.chars().count().max(content_width) + 4).clamp(10, 48);
                worksheet.push_str(&format!(
                    r#"<col min="{number}" max="{number}" width="{width}" customWidth="1"/>"#
                ));
            }
            worksheet.push_str("</cols>");
        }
        worksheet.push_str("<sheetData>");
        worksheet.push_str("<row r=\"1\">");
        for (index, column) in visible_columns.iter().enumerate() {
            worksheet.push_str(&xlsx_cell(
                index + 1,
                1,
                &serde_json::Value::String(if arabic && !column.header_ar.is_empty() {
                    column.header_ar.clone()
                } else {
                    column.header.clone()
                }),
            ));
        }
        worksheet.push_str("</row>");

        for (row_index, row) in dataset.rows.iter().enumerate() {
            let excel_row = row_index + 2;
            worksheet.push_str(&format!("<row r=\"{excel_row}\">"));
            for (column_index, column) in visible_columns.iter().enumerate() {
                let value = row.get(&column.key).unwrap_or(&serde_json::Value::Null);
                worksheet.push_str(&xlsx_cell(column_index + 1, excel_row, value));
            }
            worksheet.push_str("</row>");
        }
        worksheet.push_str("</sheetData>");
        if !visible_columns.is_empty() && dataset.report_code.starts_with("rep.exam.") {
            let last_column = xlsx_column_name(visible_columns.len());
            let last_row = dataset.rows.len() + 1;
            worksheet.push_str(&format!(
                r#"<autoFilter ref="A1:{last_column}{last_row}"/>"#
            ));
        }
        worksheet.push_str("</worksheet>");

        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        let options =
            FileOptions::<'_, '_, ()>::default().compression_method(CompressionMethod::Deflated);
        let parts = [
            (
                "[Content_Types].xml",
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
            ),
            (
                "_rels/.rels",
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
            ),
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Report" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
        ];
        for (name, contents) in parts {
            archive.start_file(name, options).map_err(|error| {
                DomainError::Internal(format!("XLSX package write failed: {error}"))
            })?;
            archive.write_all(contents.as_bytes()).map_err(|error| {
                DomainError::Internal(format!("XLSX package write failed: {error}"))
            })?;
        }
        archive
            .start_file("xl/worksheets/sheet1.xml", options)
            .map_err(|error| {
                DomainError::Internal(format!("XLSX worksheet write failed: {error}"))
            })?;
        archive.write_all(worksheet.as_bytes()).map_err(|error| {
            DomainError::Internal(format!("XLSX worksheet write failed: {error}"))
        })?;
        let bytes = archive
            .finish()
            .map_err(|error| {
                DomainError::Internal(format!("XLSX package finalization failed: {error}"))
            })?
            .into_inner();
        let size = bytes.len() as u64;
        Ok(ExportResult {
            format: OutputFormat::Xlsx,
            mime_type: OutputFormat::Xlsx.mime_type().into(),
            filename: format!("{}.xlsx", dataset.report_code.replace('.', "_")),
            data: bytes,
            size,
        })
    }
}

fn xlsx_cell(column: usize, row: usize, value: &serde_json::Value) -> String {
    let cell = format!("{}{}", xlsx_column_name(column), row);
    match value {
        serde_json::Value::Null => format!("<c r=\"{cell}\"/>"),
        serde_json::Value::Number(number) => {
            format!("<c r=\"{cell}\"><v>{number}</v></c>")
        }
        serde_json::Value::Bool(boolean) => {
            format!("<c r=\"{cell}\" t=\"b\"><v>{}</v></c>", u8::from(*boolean))
        }
        _ => {
            let text = match value {
                serde_json::Value::String(text) => text.clone(),
                _ => value.to_string(),
            };
            format!(
                "<c r=\"{cell}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                escape_xml(&text)
            )
        }
    }
}

fn xlsx_column_name(mut column: usize) -> String {
    let mut name = String::new();
    while column > 0 {
        let remainder = (column - 1) % 26;
        name.insert(0, (b'A' + remainder as u8) as char);
        column = (column - 1) / 26;
    }
    name
}

fn escape_xml(value: &str) -> String {
    let valid_xml = value
        .chars()
        .filter(|character| {
            matches!(
                *character,
                '\u{9}'
                    | '\u{A}'
                    | '\u{D}'
                    | '\u{20}'..='\u{D7FF}'
                    | '\u{E000}'..='\u{FFFD}'
                    | '\u{10000}'..='\u{10FFFF}'
            )
        })
        .collect::<String>();
    valid_xml
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod xlsx_tests {
    use super::*;
    use chrono::Utc;
    use orbis_domain::entities::settings::{
        StudentSortDirection, StudentSortField, StudentSortSettings,
    };
    use std::io::Read;
    use zip::ZipArchive;

    #[tokio::test]
    async fn general_ledger_keeps_the_original_and_the_reversal() {
        use sea_orm::{ConnectionTrait, Database, DbBackend, Statement};

        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE accounts (id TEXT, org_id BLOB, code TEXT, name_ar TEXT, name TEXT);
             CREATE TABLE journal_entries (id TEXT, org_id BLOB, accounting_date TEXT, description TEXT,
                 currency_code TEXT, status TEXT, is_reversed BOOLEAN, reference_number TEXT);
             CREATE TABLE journal_entry_lines (id INTEGER, journal_entry_id TEXT, account_id TEXT,
                 debit_amount NUMERIC, credit_amount NUMERIC);",
        ).await.unwrap();
        let org_id = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO accounts VALUES ('cash', ?, '101', NULL, 'Cash')",
            [org_id.into()],
        ))
        .await
        .unwrap();
        db.execute(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO journal_entries VALUES
               ('original', ?, '2026-01-01', 'Original', 'YER', 'posted', TRUE, 'D-1'),
               ('reversal', ?, '2026-01-02', 'Reversal', 'YER', 'posted', FALSE, 'REV-D-1')",
            [org_id.into(), org_id.into()],
        ))
        .await
        .unwrap();
        db.execute_unprepared(
            "INSERT INTO journal_entry_lines VALUES
                (1, 'original', 'cash', 0, 150), (2, 'reversal', 'cash', 150, 0)",
        )
        .await
        .unwrap();

        let provider = FinanceReportDataProvider {
            db,
            key: "finance.general_ledger",
        };
        let org = OrgReportContext {
            id: org_id,
            ..Default::default()
        };
        let report = provider
            .fetch_data(org_id, &org, &HashMap::new(), &ReportLocale::default())
            .await
            .unwrap();
        assert_eq!(report.rows.len(), 2);
        assert!(
            report
                .rows
                .iter()
                .any(|row| row["status"] == "reversed" && row["credit"].as_f64() == Some(150.0))
        );
        assert_eq!(
            report
                .rows
                .iter()
                .map(|row| row["debit"].as_f64().unwrap() - row["credit"].as_f64().unwrap())
                .sum::<f64>(),
            0.0
        );
    }

    #[test]
    fn preprinted_ministry_certificate_fills_fixed_subject_rows_with_data_only() {
        use crate::repositories::template_catalog::default_yemen_preprinted_certificate;
        use docforge_engine::{
            layout::LayoutEngine,
            model::document::TemplateDocument,
            render::{
                font_cache::FontCache,
                pdf_renderer::{PdfRenderConfig, render_to_pdf},
                types::{PositionedElement, mm_to_pt},
            },
        };
        use serde_json::json;

        let first = uuid::Uuid::new_v4();
        let second = uuid::Uuid::new_v4();
        let duplicate = uuid::Uuid::new_v4();
        let source = json!({
            "org": { "name_ar": "مدرسة التجربة", "name": "Test School" },
            "AcademicCalendar": { "name": "2025/2026" },
            "student": { "name_ar": "طالب تجريبي", "name_en": "Test Student" },
            "summary": { "total_score": 159, "resultText": "ناجح", "resultTextEn": "PASS" },
            "subjects": [
                { "subject_id": second, "term1_coursework": 18, "term1_exam": 29,
                  "term1_total": 47, "term2_exam": 0, "annual_total": 95 },
                { "subjectId": first, "hasTerm1": true, "hasTerm1Exam": false,
                  "term1Coursework": 16, "term1Exam": 0, "term1Score": 16, "annual_total": 64 },
                { "subjectId": duplicate, "hasTerm1": true, "term1Score": 40 },
                { "subjectId": duplicate, "hasTerm1": true, "term1Score": 45 },
                { "hasTerm1": true, "term1Score": 999 },
            ],
        });
        let mut context = source.clone();
        let mut document: TemplateDocument =
            serde_json::from_value(default_yemen_preprinted_certificate().7).unwrap();
        assert!(bind_certificate_rows(&document, std::slice::from_mut(&mut context)).is_err());
        for (slot, id) in [(0, first), (4, second), (7, duplicate)] {
            document.variables.insert(
                format!("subjectSlots.row{slot}"),
                serde_json::from_value(json!({ "source": id, "type": "string" })).unwrap(),
            );
        }
        bind_certificate_rows(&document, std::slice::from_mut(&mut context)).unwrap();
        assert_eq!(context["subjectSlots"]["row0"]["annual"], 64);
        assert_eq!(context["subjectSlots"]["row4"]["term1Exam"], 29);
        assert!(context["subjectSlots"]["row0"]["term1Exam"].is_null());
        assert_eq!(context["subjectSlots"]["row4"]["term2Exam"], 0);
        assert!(context["subjectSlots"]["row7"]["term1Total"].is_null());

        let old_document: TemplateDocument = serde_json::from_str(
            &serde_json::to_string(&document)
                .unwrap()
                .replace("subjectSlots.row", "ministry.row")
                .replace("student.name_en", "ministry.nameEn"),
        )
        .unwrap();
        let mut old_context = source;
        bind_certificate_rows(&old_document, std::slice::from_mut(&mut old_context)).unwrap();
        assert_eq!(
            old_context["ministry"]["row0"],
            context["subjectSlots"]["row0"]
        );
        assert_eq!(
            old_context["ministry"]["row4"],
            context["subjectSlots"]["row4"]
        );
        assert_eq!(old_context["ministry"]["nameEn"], "Test Student");

        let fonts = FontCache::with_system_fonts();
        let layout = LayoutEngine::new(&fonts)
            .layout(&document, &context)
            .unwrap();
        assert_eq!(layout.pages.len(), 1);
        let page = &layout.pages[0];
        assert!((page.width_pt - mm_to_pt(210.0)).abs() < 0.01);
        assert!((page.height_pt - mm_to_pt(297.0)).abs() < 0.01);
        let mut maths_exam = false;
        for element in &page.elements {
            let PositionedElement::Text(text) = element else {
                panic!("The preprinted form should contain only text");
            };
            assert!(!text.content.contains("{{"));
            assert!(!text.content.contains("999"));
            if text.content == "29" {
                maths_exam = (text.x - mm_to_pt(574.0 * 210.0 / 902.0)).abs() < 0.1
                    && (text.y - mm_to_pt(691.0 * 297.0 / 1280.0)).abs() < 0.5;
            }
        }
        assert!(
            maths_exam,
            "Mathematics exam score must stay in its fixed cell"
        );
        let pdf = render_to_pdf(&layout, &fonts, &PdfRenderConfig::default()).unwrap();
        assert_eq!(pdf.page_count, 1);
        if let Some(path) = std::env::var_os("ORBIS_MINISTRY_PDF_TEST_PATH") {
            std::fs::write(path, pdf.bytes).unwrap();
        }
    }

    #[test]
    fn student_report_sort_uses_configured_field_and_stable_tie_breaker() {
        let settings = StudentSortSettings {
            field: StudentSortField::Name,
            direction: StudentSortDirection::Desc,
            then_by: vec![orbis_domain::entities::settings::StudentSortCriterion {
                field: StudentSortField::CreatedAt,
                direction: StudentSortDirection::Asc,
            }],
        };

        assert_eq!(
            student_sort_clause(&settings, "st"),
            "COALESCE(p.normalized_name, LOWER(COALESCE(NULLIF(TRIM(p.first_name_ar), ''), NULLIF(TRIM(p.first_name), ''), ''))) DESC, st.created_at ASC, LENGTH(st.student_number) ASC, st.student_number ASC, st.id ASC"
        );
    }

    #[test]
    fn docforge_context_exposes_organization_branding_as_template_variables() {
        let context = docforge_org_context(&OrgReportContext {
            name_ar: "مدرسة أوربس".into(),
            phone: Some("+967 123456".into()),
            website: Some("https://orbis.example".into()),
            ..OrgReportContext::default()
        })
        .expect("organization context should serialize");

        assert_eq!(context["name_ar"], "مدرسة أوربس");
        assert_eq!(context["phone"], "+967 123456");
        assert_eq!(context["website"], "https://orbis.example");
    }

    fn empty_dataset() -> ReportDataset {
        ReportDataset {
            report_code: "students.overview".into(),
            report_name: "Student overview".into(),
            report_name_ar: "ملخص الطلاب".into(),
            org: OrgReportContext {
                name: "North Campus".into(),
                ..OrgReportContext::default()
            },
            parameter_summary: Vec::new(),
            columns: Vec::new(),
            rows: Vec::new(),
            groups: None,
            aggregations: None,
            total_count: 0,
            generated_at: Utc::now(),
            generated_by: None,
        }
    }

    #[tokio::test]
    async fn html_renderer_wraps_default_reports_with_organization_branding() {
        let dataset = empty_dataset();
        let export = HtmlRenderer
            .render(&dataset, &ReportLocale::En, None, None)
            .await
            .expect("HTML rendering should succeed with default master");
        let html = String::from_utf8(export.data).expect("HTML output should be utf-8");

        assert!(html.contains("North Campus"));
        assert!(html.contains("Student overview"));
        assert!(html.contains("No data to display"));
        assert!(html.contains("lang=\"en\" dir=\"ltr\""));
    }

    #[tokio::test]
    async fn pdf_renderer_exports_real_pdf_without_a_bound_template() {
        let result = PdfRenderer::default()
            .render(&empty_dataset(), &ReportLocale::En, None, None)
            .await
            .expect("default DocForge PDF");
        assert_eq!(result.mime_type, "application/pdf");
        assert!(result.data.starts_with(b"%PDF"));
    }

    #[test]
    fn default_pdf_repeats_headers_and_keeps_wide_report_pages_within_a4() {
        use docforge_engine::{
            layout::engine::LayoutEngine, render::font_cache::FontCache,
            render::types::PositionedElement,
        };

        let mut dataset = empty_dataset();
        dataset.columns = (0..11)
            .map(|column| ColumnDef {
                key: format!("c{column}"),
                header: format!("Column {column}"),
                header_ar: String::new(),
                data_type: ColumnDataType::Text,
                width: None,
                align: None,
                format: None,
                visible: true,
                total_type: None,
            })
            .collect();
        dataset.rows = (0..14)
            .map(|row| {
                serde_json::Value::Object(
                    (0..11)
                        .map(|column| {
                            (
                                format!("c{column}"),
                                serde_json::json!(format!("Record {row}-{column}")),
                            )
                        })
                        .collect(),
                )
            })
            .collect();
        dataset.rows[0]["c1"] = serde_json::json!(824.57);
        dataset.total_count = 14;

        let (document, context) =
            super::super::tabular_pdf::build(&dataset, &ReportLocale::En).unwrap();
        let fonts = FontCache::with_system_fonts();
        let layout = LayoutEngine::new(&fonts)
            .layout(&document, &context)
            .unwrap();
        if let Some(directory) = std::env::var_os("ORBIS_PRINT_PREVIEW") {
            let pdf = docforge_engine::render::pdf_renderer::render_to_pdf(
                &layout,
                &fonts,
                &Default::default(),
            )
            .unwrap();
            std::fs::write(
                std::path::Path::new(&directory).join("report.pdf"),
                pdf.bytes,
            )
            .unwrap();
        }
        assert_eq!(layout.pages.len(), 4);
        assert!(layout.pages[0].elements.iter().any(
            |element| matches!(element, PositionedElement::Text(text) if text.content == "824.57")
        ));
        for page in &layout.pages {
            assert!((page.width_pt - 841.89).abs() < 0.2);
            assert!((page.height_pt - 595.28).abs() < 0.2);
            assert!(page.elements.iter().any(
                |element| matches!(element, PositionedElement::Text(text) if text.content == "Column 0")
            ));
        }
        assert!(layout.pages[3].elements.iter().any(
            |element| matches!(element, PositionedElement::Text(text) if text.content == "Record 13-10")
        ));
    }

    #[tokio::test]
    async fn xlsx_renderer_creates_a_valid_workbook_with_escaped_cell_content() {
        let dataset = ReportDataset {
            report_code: "rep.exam.control-grade-sheet".into(),
            report_name: "Fee collection".into(),
            report_name_ar: "تحصيل الرسوم".into(),
            org: OrgReportContext::default(),
            parameter_summary: Vec::new(),
            columns: vec![
                ColumnDef {
                    key: "student_name".into(),
                    header: "Student".into(),
                    header_ar: "الطالب".into(),
                    data_type: ColumnDataType::Text,
                    width: None,
                    align: None,
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "balance".into(),
                    header: "Balance".into(),
                    header_ar: "الرصيد".into(),
                    data_type: ColumnDataType::Currency,
                    width: None,
                    align: None,
                    format: None,
                    visible: true,
                    total_type: None,
                },
            ],
            rows: vec![serde_json::json!({
                "student_name": "A&B <Student>",
                "balance": 125.50
            })],
            groups: None,
            aggregations: None,
            total_count: 1,
            generated_at: Utc::now(),
            generated_by: None,
        };

        let export = XlsxRenderer
            .render(&dataset, &ReportLocale::Ar, None, None)
            .await
            .expect("xlsx rendering should succeed");
        let mut archive = ZipArchive::new(Cursor::new(export.data))
            .expect("renderer must produce a readable zip archive");
        let mut sheet = String::new();
        archive
            .by_name("xl/worksheets/sheet1.xml")
            .expect("worksheet must be present")
            .read_to_string(&mut sheet)
            .expect("worksheet xml should be readable");

        assert!(sheet.contains("rightToLeft=\"1\""));
        assert!(sheet.contains(r#"<autoFilter ref="A1:B2"/>"#));
        assert!(sheet.contains("الطالب"));
        assert!(sheet.contains("A&amp;B &lt;Student&gt;"));
        assert!(sheet.contains("<c r=\"B2\"><v>125.5</v></c>"));
    }
}

// ═══════════════════════════════════════════════════════════════
// HTML RENDERER (also serves as PDF source)
// ═══════════════════════════════════════════════════════════════

pub struct HtmlRenderer;

#[async_trait]
impl DocumentRenderer for HtmlRenderer {
    fn supported_format(&self) -> OutputFormat {
        OutputFormat::Html
    }

    async fn render(
        &self,
        dataset: &ReportDataset,
        locale: &ReportLocale,
        template: Option<&ReportTemplate>,
        master: Option<&ReportTemplate>,
    ) -> Result<ExportResult, DomainError> {
        let is_rtl = locale.is_rtl();

        let mut context = Context::new();
        context.insert("is_rtl", &is_rtl);
        context.insert("org_name", &dataset.org.name);
        context.insert("org_name_ar", &dataset.org.name_ar);
        context.insert("country_name", &dataset.org.country_name);
        context.insert("ministry_name", &dataset.org.ministry_name);
        context.insert("region_name", &dataset.org.region_name);
        let emblem_uri = crate::repositories::template_assets::country_emblem_data_uri(
            dataset.org.country_name.as_deref(),
        )
        .unwrap_or("");
        context.insert("state_emblem_uri", &emblem_uri);
        context.insert(
            "orbis_logo_uri",
            &crate::repositories::template_assets::orbis_logo_data_uri(),
        );
        context.insert("total_count", &dataset.total_count);
        context.insert("org_type", &"");
        context.insert("org_type_ar", &"");
        context.insert("currency", &dataset.org.currency_code);
        context.insert("primary_color", &dataset.org.primary_color);
        let brand_color = dataset
            .org
            .primary_color
            .as_deref()
            .filter(|value| {
                value.len() == 7
                    && value.starts_with('#')
                    && value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            })
            .unwrap_or("#334155");
        context.insert("brand_color", brand_color);
        context.insert("org_website", &dataset.org.website);
        context.insert("report_name", &dataset.report_name);
        context.insert("report_name_ar", &dataset.report_name_ar);
        context.insert(
            "generated_at",
            &dataset.generated_at.format("%Y-%m-%d %H:%M").to_string(),
        );

        // generated_by is Option<Uuid>, use System if None
        let printed_by = dataset
            .generated_by
            .map(|u| u.to_string())
            .unwrap_or_else(|| "System".to_string());
        context.insert("printed_by", &printed_by);

        let parameters: Vec<_> = dataset
            .parameter_summary
            .iter()
            .map(|item| {
                let (label, value) = if is_rtl {
                    (&item.label_ar, &item.value_ar)
                } else {
                    (&item.label, &item.value)
                };
                serde_json::json!({ "label": label, "value": value })
            })
            .collect();
        let parameter_map: HashMap<_, _> = dataset
            .parameter_summary
            .iter()
            .map(|item| {
                if is_rtl {
                    (&item.label_ar, &item.value_ar)
                } else {
                    (&item.label, &item.value)
                }
            })
            .collect();
        context.insert("parameters", &parameter_map);
        context.insert("parameter_items", &parameters);
        context.insert("current_page", &1);
        context.insert("total_pages", &1);
        context.insert("has_parameters", &!parameters.is_empty());
        let column_count = dataset
            .columns
            .iter()
            .filter(|column| column.visible)
            .count();
        context.insert("column_count", &column_count);
        context.insert(
            "paper_orientation",
            if column_count > 6 {
                "landscape"
            } else {
                "portrait"
            },
        );
        context.insert("columns", &dataset.columns);
        context.insert("rows", &dataset.rows);

        if let Some(aggs) = &dataset.aggregations {
            context.insert("totals", &aggs.totals);
        }

        let mut tera = Tera::default();
        tera.autoescape_on(vec![".html"]);

        let inner_template_str = template
            .and_then(|t| t.document_json.clone().into())
            .unwrap_or_else(|| crate::adapters::report_defaults::TABULAR_REPORT_HTML.to_string());

        tera.add_raw_template("inner.html", &inner_template_str)
            .map_err(|e| DomainError::Internal(format!("Tera inner parse error: {}", e)))?;

        let inner_html = tera
            .render("inner.html", &context)
            .map_err(|e| DomainError::Internal(format!("Tera inner render error: {}", e)))?;

        context.insert("inner_content", &inner_html);
        let master_str = master.map_or(
            crate::adapters::report_defaults::MASTER_TEMPLATE_HTML,
            |template| template.document_json.as_str(),
        );
        tera.add_raw_template("master.html", master_str)
            .map_err(|e| DomainError::Internal(format!("Tera master parse error: {}", e)))?;
        let final_html = tera
            .render("master.html", &context)
            .map_err(|e| DomainError::Internal(format!("Tera master render error: {}", e)))?;

        let bytes = final_html.into_bytes();
        let size = bytes.len() as u64;
        Ok(ExportResult {
            format: OutputFormat::Html,
            mime_type: "text/html; charset=utf-8".into(),
            filename: format!("{}.html", dataset.report_code.replace('.', "_")),
            data: bytes,
            size,
        })
    }
}

fn docforge_org_context(org_context: &OrgReportContext) -> Result<serde_json::Value, DomainError> {
    let mut value = serde_json::to_value(org_context).map_err(|error| {
        DomainError::Internal(format!(
            "Organization report context serialization failed: {error}"
        ))
    })?;
    if let serde_json::Value::Object(org) = &mut value {
        for (snake_case, camel_case) in [
            ("name_ar", "nameAr"),
            ("logo_url", "logoUrl"),
            ("address_ar", "addressAr"),
            ("primary_color", "primaryColor"),
            ("currency_code", "currencyCode"),
            ("currency", "currencyCode"),
            ("country_name", "countryName"),
            ("ministry_name", "ministryName"),
            ("region_name", "regionName"),
            ("tax_id", "taxId"),
            ("license_number", "licenseNumber"),
        ] {
            if let Some(value) = org.get(camel_case).cloned() {
                org.insert(snake_case.to_string(), value);
            }
        }
        if let Some(emblem_uri) = crate::repositories::template_assets::country_emblem_data_uri(
            org_context.country_name.as_deref(),
        ) {
            org.insert(
                "emblem_url".into(),
                serde_json::Value::String(emblem_uri.to_string()),
            );
        }
    }
    Ok(value)
}

/// Renders a published DocForge template or the built-in tabular document.
#[derive(Default)]
pub struct PdfRenderer {
    pub file_storage_service: Option<std::sync::Arc<orbis_app::services::FileStorageService>>,
}

impl PdfRenderer {
    pub fn with_storage(
        file_storage_service: std::sync::Arc<orbis_app::services::FileStorageService>,
    ) -> Self {
        Self {
            file_storage_service: Some(file_storage_service),
        }
    }
}

fn extract_storage_uuid_from_src(src: &str) -> Option<Uuid> {
    let trimmed = src.trim();
    if trimmed.is_empty() || trimmed.starts_with("data:") {
        return None;
    }
    if let Ok(id) = Uuid::parse_str(trimmed) {
        return Some(id);
    }
    // Match /api/v1/storage/documents/{uuid}/... or /api/v1/storage/files/{uuid}
    for segment in trimmed.split(&['/', '?', '#'][..]) {
        if let Ok(id) = Uuid::parse_str(segment) {
            return Some(id);
        }
    }
    None
}

/// Resolve `asset_ref` and storage URL `src` references inside a `TemplateDocument`
/// into inline base64 data URIs so `docforge-engine` can embed them in PDFs.
pub async fn resolve_template_image_assets(
    ctx: &orbis_app::context::RequestContext,
    storage: &orbis_app::services::FileStorageService,
    doc: &mut docforge_engine::model::document::TemplateDocument,
) {
    use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
    use docforge_engine::model::nodes::TemplateNode;
    use std::collections::{HashMap, HashSet};

    fn resolve_node_doc_id(
        img: &docforge_engine::model::nodes::ImageNode,
        assets: &HashMap<String, docforge_engine::model::document::AssetReference>,
    ) -> Option<Uuid> {
        if img
            .props
            .src
            .as_deref()
            .is_some_and(|s| s.starts_with("data:"))
        {
            return None;
        }
        if let Some(id) = img
            .props
            .asset_ref
            .as_deref()
            .and_then(|r| assets.get(r).map(|a| a.asset_id.as_str()).or(Some(r)))
            .and_then(|s| Uuid::parse_str(s.trim()).ok())
        {
            return Some(id);
        }
        img.props
            .src
            .as_deref()
            .and_then(extract_storage_uuid_from_src)
    }

    fn collect_asset_refs(
        node: &TemplateNode,
        assets: &HashMap<String, docforge_engine::model::document::AssetReference>,
        out: &mut Vec<Uuid>,
    ) {
        match node {
            TemplateNode::Image(img) => {
                if let Some(id) = resolve_node_doc_id(img, assets) {
                    out.push(id);
                }
            }
            TemplateNode::Page(n) => {
                for child in &n.children {
                    collect_asset_refs(child, assets, out);
                }
            }
            TemplateNode::Frame(n) => {
                for child in &n.children {
                    collect_asset_refs(child, assets, out);
                }
            }
            TemplateNode::Grid(n) => {
                for child in &n.children {
                    collect_asset_refs(child, assets, out);
                }
            }
            TemplateNode::Repeater(n) => {
                for child in &n.children {
                    collect_asset_refs(child, assets, out);
                }
            }
            TemplateNode::Conditional(n) => {
                for child in &n.children {
                    collect_asset_refs(child, assets, out);
                }
                if let Some(ref else_children) = n.else_children {
                    for child in else_children {
                        collect_asset_refs(child, assets, out);
                    }
                }
            }
            TemplateNode::Header(n) => {
                for child in &n.children {
                    collect_asset_refs(child, assets, out);
                }
            }
            TemplateNode::Footer(n) => {
                for child in &n.children {
                    collect_asset_refs(child, assets, out);
                }
            }
            _ => {}
        }
    }

    fn apply_resolved_assets(
        node: &mut TemplateNode,
        assets: &HashMap<String, docforge_engine::model::document::AssetReference>,
        resolved: &HashMap<Uuid, String>,
    ) {
        match node {
            TemplateNode::Image(img) => {
                if let Some(id) = resolve_node_doc_id(img, assets) {
                    if let Some(data_uri) = resolved.get(&id) {
                        img.props.src = Some(data_uri.clone());
                    }
                }
            }
            TemplateNode::Page(n) => {
                for child in &mut n.children {
                    apply_resolved_assets(child, assets, resolved);
                }
            }
            TemplateNode::Frame(n) => {
                for child in &mut n.children {
                    apply_resolved_assets(child, assets, resolved);
                }
            }
            TemplateNode::Grid(n) => {
                for child in &mut n.children {
                    apply_resolved_assets(child, assets, resolved);
                }
            }
            TemplateNode::Repeater(n) => {
                for child in &mut n.children {
                    apply_resolved_assets(child, assets, resolved);
                }
            }
            TemplateNode::Conditional(n) => {
                for child in &mut n.children {
                    apply_resolved_assets(child, assets, resolved);
                }
                if let Some(ref mut else_children) = n.else_children {
                    for child in else_children {
                        apply_resolved_assets(child, assets, resolved);
                    }
                }
            }
            TemplateNode::Header(n) => {
                for child in &mut n.children {
                    apply_resolved_assets(child, assets, resolved);
                }
            }
            TemplateNode::Footer(n) => {
                for child in &mut n.children {
                    apply_resolved_assets(child, assets, resolved);
                }
            }
            _ => {}
        }
    }

    let mut needed_ids = Vec::new();
    collect_asset_refs(&doc.root, &doc.assets, &mut needed_ids);
    for page in &doc.pages {
        for child in &page.children {
            collect_asset_refs(child, &doc.assets, &mut needed_ids);
        }
    }

    if needed_ids.is_empty() {
        return;
    }

    let unique_ids: HashSet<Uuid> = needed_ids.into_iter().collect();
    let mut resolved: HashMap<Uuid, String> = HashMap::with_capacity(unique_ids.len());
    for id in unique_ids {
        if let Ok((doc_meta, bytes)) = storage.download_file_bytes(ctx, id).await {
            let mime = doc_meta
                .mime_type
                .unwrap_or_else(|| "image/png".to_string());
            if mime.starts_with("image/") && !bytes.is_empty() {
                resolved.insert(
                    id,
                    format!("data:{};base64,{}", mime, BASE64_STANDARD.encode(&bytes)),
                );
            }
        }
    }

    if resolved.is_empty() {
        return;
    }

    apply_resolved_assets(&mut doc.root, &doc.assets, &resolved);
    for page in &mut doc.pages {
        for child in &mut page.children {
            apply_resolved_assets(child, &doc.assets, &resolved);
        }
    }
}

/// Resolve storage document UUIDs / URLs in report/print context objects (e.g. `org.logo_url`,
/// `student.avatarUrl`) into inline base64 data URIs for `docforge-engine`.
pub async fn resolve_context_image_urls(
    ctx: &orbis_app::context::RequestContext,
    storage: &orbis_app::services::FileStorageService,
    contexts: &mut [serde_json::Value],
) {
    use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
    use futures_util::{StreamExt, stream};
    use std::collections::HashSet;

    const IMAGE_OBJECTS: [&str; 3] = ["org", "$org", "student"];
    const IMAGE_FIELDS: [&str; 6] = [
        "logo_url",
        "logoUrl",
        "photo_url",
        "photoUrl",
        "avatar_url",
        "avatarUrl",
    ];
    let mut ids = HashSet::new();
    for item in contexts.iter() {
        for key in IMAGE_OBJECTS {
            for field in IMAGE_FIELDS {
                if let Some(id) = item[key][field]
                    .as_str()
                    .and_then(extract_storage_uuid_from_src)
                {
                    ids.insert(id);
                }
            }
        }
    }
    if ids.is_empty() {
        return;
    }

    // Resolve each distinct asset once per request, including missing assets.
    let images: HashMap<_, _> = stream::iter(ids)
        .map(|id| async move {
            let (doc, bytes) = storage.download_file_bytes(ctx, id).await.ok()?;
            let mime = doc.mime_type.as_deref().unwrap_or("image/png");
            if !mime.starts_with("image/") || bytes.is_empty() {
                return None;
            }
            Some((
                id,
                format!("data:{mime};base64,{}", BASE64_STANDARD.encode(bytes)),
            ))
        })
        .buffer_unordered(8)
        .filter_map(std::future::ready)
        .collect()
        .await;

    for item in contexts {
        let Some(obj) = item.as_object_mut() else {
            continue;
        };
        for key in IMAGE_OBJECTS {
            let Some(sub) = obj.get_mut(key).and_then(serde_json::Value::as_object_mut) else {
                continue;
            };
            for field in IMAGE_FIELDS {
                if let Some(value) = sub.get_mut(field)
                    && let Some(image) = value
                        .as_str()
                        .and_then(extract_storage_uuid_from_src)
                        .and_then(|id| images.get(&id))
                {
                    *value = serde_json::Value::String(image.clone());
                }
            }
        }
    }
}

#[async_trait]
impl DocumentRenderer for PdfRenderer {
    fn supported_format(&self) -> OutputFormat {
        OutputFormat::Pdf
    }

    async fn render(
        &self,
        dataset: &ReportDataset,
        locale: &ReportLocale,
        template: Option<&ReportTemplate>,
        _master: Option<&ReportTemplate>,
    ) -> Result<ExportResult, DomainError> {
        let (doc, mut context_val) = if let Some(template) = template {
            let mut doc =
                serde_json::from_str::<docforge_engine::model::document::TemplateDocument>(
                    &template.document_json,
                )
                .map_err(|error| {
                    DomainError::Validation(format!("Invalid DocForge report template: {error}"))
                })?;
            if let Some(ref storage) = self.file_storage_service {
                let sys_ctx = orbis_app::context::RequestContext {
                    tenant_id: dataset.org.id,
                    actor: orbis_domain::iam::actor::Actor::System,
                    request_id: Uuid::new_v4().to_string(),
                    source: orbis_app::context::ActionSource::System,
                    org_unit_path: None,
                };
                resolve_template_image_assets(&sys_ctx, storage, &mut doc).await;
            }
            let mut ctx_obj = serde_json::Map::new();
            let branding = docforge_org_context(&dataset.org)?;
            ctx_obj.insert("org".into(), branding.clone());
            ctx_obj.insert("$org".into(), branding);
            ctx_obj.insert(
                "columns".into(),
                serde_json::to_value(&dataset.columns).unwrap_or_default(),
            );
            if dataset.report_code == "rep.exam.schedule-sheet"
                || dataset.report_code == "control.exam_schedule"
            {
                let detailed = dataset
                    .rows
                    .first()
                    .and_then(|r| r["detailed"].as_bool())
                    .unwrap_or(false);
                ctx_obj.insert(
                    "scheduleColumns".into(),
                    super::control_report_provider::schedule_table_columns(
                        detailed,
                        dataset.columns.iter().any(|c| c.key == "room_name"),
                    ),
                );
            }
            ctx_obj.insert(
                "rows".into(),
                serde_json::Value::Array(dataset.rows.clone()),
            );
            if !dataset.report_code.starts_with("rep.exam.") {
                ctx_obj.insert(
                    "subjects".into(),
                    serde_json::Value::Array(dataset.rows.clone()),
                );
            }
            if let Some(aggs) = &dataset.aggregations {
                ctx_obj.insert("totals".into(), aggs.totals.clone());
                ctx_obj.insert("summary".into(), aggs.totals.clone());

                if let serde_json::Value::Object(map) = &aggs.totals {
                    for (k, v) in map {
                        ctx_obj.insert(k.clone(), v.clone());
                    }
                }
            }

            if let Some(first_row) = dataset.rows.first() {
                if let serde_json::Value::Object(map) = first_row {
                    for (k, v) in map {
                        if !ctx_obj.contains_key(k) {
                            ctx_obj.insert(k.clone(), v.clone());
                        }
                    }
                }
            }

            let mut context_val = serde_json::Value::Object(ctx_obj);
            if let Some(ref storage) = self.file_storage_service {
                let sys_ctx = orbis_app::context::RequestContext {
                    tenant_id: dataset.org.id,
                    actor: orbis_domain::iam::actor::Actor::System,
                    request_id: Uuid::new_v4().to_string(),
                    source: orbis_app::context::ActionSource::System,
                    org_unit_path: None,
                };
                resolve_context_image_urls(
                    &sys_ctx,
                    storage,
                    std::slice::from_mut(&mut context_val),
                )
                .await;
            }

            (doc, context_val)
        } else {
            crate::adapters::tabular_pdf::build(dataset, locale)?
        };

        let fonts = docforge_engine::render::font_cache::FontCache::with_system_fonts();
        let engine = docforge_engine::layout::engine::LayoutEngine::new(&fonts);
        let mut layout = docforge_engine::render::types::LayoutResult { pages: Vec::new() };
        let mut append = |context: &serde_json::Value| -> Result<(), DomainError> {
            let result = engine.layout(&doc, context).map_err(|error| {
                DomainError::Internal(format!("DocForge layout error: {error:?}"))
            })?;
            layout.pages.extend(result.pages);
            Ok(())
        };
        let stock_code = template.and_then(|t| t.code.as_deref());
        let is_door_roster = stock_code == Some("examinations.committee-door-roster")
            || dataset.report_code == "rep.exam.committee-door-roster";
        if is_door_roster && dataset.rows.is_empty() {
            return Err(DomainError::Validation(if locale.is_rtl() {
                "لا يوجد طلاب موزعون على اللجان ضمن هذا الاختيار. تحقق من توزيع الطلاب واختيار اللجنة."
            } else {
                "No students assigned to committees for this selection. Check the committee assignments."
            }.into()));
        }
        let page_size = if template
            .is_some_and(|t| t.document_type.eq_ignore_ascii_case("EXAM_CARD"))
        {
            1
        } else if is_door_roster {
            docforge_engine::layout::engine::table_rows_per_page(&doc).unwrap_or(20)
        } else {
            match stock_code {
                Some("examinations.student-exam-card" | "examinations.committee-door-sign") => 1,
                Some("examinations.secret-grade-sheet") => 35,
                Some(
                    "examinations.hall-register"
                    | "examinations.committee-distribution"
                    | "examinations.seating-distribution",
                ) => usize::MAX,
                _ => 0,
            }
        };
        if page_size == 0 || dataset.rows.is_empty() {
            append(&context_val)?;
        } else {
            // Use the resolved images, and keep each student's and committee's context isolated.
            let rows = context_val["rows"].take();
            let rows = rows
                .as_array()
                .ok_or_else(|| DomainError::Internal("Expected exam report rows".into()))?;
            let context = serde_json::json!({"$org":context_val["$org"],"org":context_val["org"],"columns":context_val["columns"]});
            for group in rows.chunk_by(|a, b| a["r_committee_id"] == b["r_committee_id"]) {
                let repacked;
                let effective_group: &[serde_json::Value] = if is_door_roster {
                    repacked = repack_door_roster_group(group, page_size);
                    &repacked
                } else {
                    group
                };
                for (chunk_idx, chunk) in effective_group.chunks(page_size).enumerate() {
                    let mut page = context.clone();
                    if let Some(fields) = chunk[0].as_object() {
                        page.as_object_mut()
                            .expect("page object")
                            .extend(fields.clone());
                    }
                    let mut chunk_rows = chunk.to_vec();
                    if page_size == usize::MAX {
                        for (idx, row) in chunk_rows.iter_mut().enumerate() {
                            if let Some(obj) = row.as_object_mut()
                                && obj.contains_key("seq")
                            {
                                obj.insert(
                                    "seq".into(),
                                    serde_json::json!(chunk_idx * page_size + idx + 1),
                                );
                            }
                        }
                    }
                    page["rows"] = serde_json::Value::Array(chunk_rows);
                    append(&page)?;
                }
            }
        }
        let config = docforge_engine::render::pdf_renderer::PdfRenderConfig {
            title: Some(doc.meta.name.clone()),
            ..Default::default()
        };
        let bytes = docforge_engine::render::pdf_renderer::render_to_pdf(&layout, &fonts, &config)
            .map_err(|error| {
                DomainError::Internal(format!("DocForge PDF render error: {error:?}"))
            })?
            .bytes;
        Ok(ExportResult {
            format: OutputFormat::Pdf,
            mime_type: "application/pdf".into(),
            filename: format!("{}.pdf", dataset.report_code.replace('.', "_")),
            size: bytes.len() as u64,
            data: bytes,
        })
    }
}

/// Re-pairs side-by-side committee door roster rows using the template's actual `per_half` row capacity.
fn repack_door_roster_group(
    group: &[serde_json::Value],
    per_half: usize,
) -> Vec<serde_json::Value> {
    if per_half == 0 || per_half == 20 {
        return group.to_vec();
    }
    struct Entry<'a> {
        seq: &'a serde_json::Value,
        name: &'a serde_json::Value,
        seat: &'a serde_json::Value,
        grade: &'a serde_json::Value,
        committee: &'a serde_json::Value,
        committee_id: &'a serde_json::Value,
        committee_name: &'a serde_json::Value,
    }
    let mut entries = Vec::with_capacity(group.len() * 2);
    for chunk in group.chunks(20) {
        for row in chunk {
            if !row["r_seq"].is_null() {
                entries.push(Entry {
                    seq: &row["r_seq"],
                    name: &row["r_name"],
                    seat: &row["r_seat"],
                    grade: &row["r_grade"],
                    committee: &row["r_committee"],
                    committee_id: &row["r_committee_id"],
                    committee_name: &row["r_committee_name"],
                });
            }
        }
        for row in chunk {
            if !row["l_seq"].is_null() {
                entries.push(Entry {
                    seq: &row["l_seq"],
                    name: &row["l_name"],
                    seat: &row["l_seat"],
                    grade: &row["l_grade"],
                    committee: &row["l_committee"],
                    committee_id: &row["r_committee_id"],
                    committee_name: &row["r_committee_name"],
                });
            }
        }
    }
    let mut paired = Vec::new();
    let empty_str = serde_json::Value::String(String::new());
    for page_chunk in entries.chunks(per_half * 2) {
        for row_idx in 0..per_half.min(page_chunk.len()) {
            let right = page_chunk.get(row_idx);
            let left = page_chunk.get(per_half + row_idx);
            paired.push(serde_json::json!({
                "r_committee_id": right.map(|x| x.committee_id).unwrap_or(&serde_json::Value::Null),
                "r_committee_name": right.map(|x| x.committee_name).unwrap_or(&empty_str),
                "r_seq": right.map(|x| x.seq).unwrap_or(&serde_json::Value::Null),
                "r_name": right.map(|x| x.name).unwrap_or(&empty_str),
                "r_seat": right.map(|x| x.seat).unwrap_or(&empty_str),
                "r_grade": right.map(|x| x.grade).unwrap_or(&empty_str),
                "r_committee": right.map(|x| x.committee).unwrap_or(&empty_str),
                "l_seq": left.map(|x| x.seq).unwrap_or(&serde_json::Value::Null),
                "l_name": left.map(|x| x.name).unwrap_or(&empty_str),
                "l_seat": left.map(|x| x.seat).unwrap_or(&empty_str),
                "l_grade": left.map(|x| x.grade).unwrap_or(&empty_str),
                "l_committee": left.map(|x| x.committee).unwrap_or(&empty_str),
            }));
        }
    }
    paired
}

// ═══════════════════════════════════════════════════════════════
// ORG CONTEXT RESOLVER
// ═══════════════════════════════════════════════════════════════

pub struct DbOrgContextResolver {
    pub db: DatabaseConnection,
}

fn organization_metadata_text(metadata: &Option<serde_json::Value>, field: &str) -> Option<String> {
    metadata
        .as_ref()
        .and_then(serde_json::Value::as_object)
        .and_then(|values| values.get(field))
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

#[async_trait]
impl OrgContextResolver for DbOrgContextResolver {
    async fn resolve(&self, org_id: Uuid) -> Result<OrgReportContext, DomainError> {
        use crate::models::organization;
        use sea_orm::EntityTrait;

        let org = organization::Entity::find_by_id(org_id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        let student_sort = org
            .settings
            .as_ref()
            .and_then(|settings| settings.get("student_sort"))
            .and_then(|settings| serde_json::from_value(settings.clone()).ok())
            .unwrap_or_default();

        Ok(OrgReportContext {
            id: org.id,
            name: org.name.clone(),
            name_ar: org.name_ar.clone().unwrap_or_default(),
            timezone: Some(org.timezone.clone()),
            currency_code: org.base_currency_code.clone(),
            code: org.code.clone(),
            logo_url: org.logo.clone(),
            logo_data: None,
            address: organization_metadata_text(&org.metadata, "address"),
            address_ar: organization_metadata_text(&org.metadata, "address_ar"),
            phone: organization_metadata_text(&org.metadata, "phone"),
            email: None,
            website: organization_metadata_text(&org.metadata, "website"),
            primary_color: org.primary_color.clone(),
            country_name: organization_metadata_text(&org.metadata, "country_name_ar")
                .or_else(|| organization_metadata_text(&org.metadata, "country_name"))
                .or_else(|| organization_metadata_text(&org.metadata, "country"))
                .or_else(|| {
                    organization_metadata_text(&org.metadata, "country_code").map(|code| {
                        orbis_domain::entities::country_profile::CountryProfile::resolve(Some(
                            &code,
                        ))
                        .name_ar
                    })
                }),
            ministry_name: organization_metadata_text(&org.metadata, "ministry_name_ar")
                .or_else(|| organization_metadata_text(&org.metadata, "ministry_name"))
                .or_else(|| {
                    let country_code = organization_metadata_text(&org.metadata, "country_code");
                    orbis_domain::entities::country_profile::CountryProfile::resolve(
                        country_code.as_deref(),
                    )
                    .authority_for(&org.institution_type)
                    .map(|authority| authority.ministry_name_ar.clone())
                }),
            region_name: organization_metadata_text(&org.metadata, "region_name"),
            city: organization_metadata_text(&org.metadata, "city"),
            tax_id: organization_metadata_text(&org.metadata, "tax_id"),
            license_number: organization_metadata_text(&org.metadata, "license_number"),
            institution_type: Some(org.institution_type.clone()),
            student_sort,
        })
    }
}

/// Enrich batch print data contexts on the backend from the database:
fn number_to_arabic_words(n: i64) -> String {
    if n < 0 {
        return format!("سالب {}", number_to_arabic_words(-n));
    }
    if n == 0 {
        return "صفر".to_string();
    }

    const ONES: [&str; 20] = [
        "",
        "واحد",
        "اثنان",
        "ثلاثة",
        "أربعة",
        "خمسة",
        "ستة",
        "سبعة",
        "ثمانية",
        "تسعة",
        "عشرة",
        "أحد عشر",
        "اثنا عشر",
        "ثلاثة عشر",
        "أربعة عشر",
        "خمسة عشر",
        "ستة عشر",
        "سبعة عشر",
        "ثمانية عشر",
        "تسعة عشر",
    ];
    const TENS: [&str; 10] = [
        "",
        "",
        "عشرون",
        "ثلاثون",
        "أربعون",
        "خمسون",
        "ستون",
        "سبعون",
        "ثمانون",
        "تسعون",
    ];
    const HUNDREDS: [&str; 10] = [
        "",
        "مائة",
        "مائتان",
        "ثلاثمائة",
        "أربعمائة",
        "خمسمائة",
        "ستمائة",
        "سبعمائة",
        "ثمانمائة",
        "تسعمائة",
    ];

    fn below_thousand(v: i64) -> String {
        let mut parts: Vec<String> = Vec::new();
        let h = (v / 100) as usize;
        let rem = v % 100;
        if h > 0 {
            parts.push(HUNDREDS[h].to_string());
        }
        if rem > 0 {
            if rem < 20 {
                parts.push(ONES[rem as usize].to_string());
            } else {
                let t = (rem / 10) as usize;
                let o = (rem % 10) as usize;
                if o > 0 {
                    parts.push(format!("{} و{}", ONES[o], TENS[t]));
                } else {
                    parts.push(TENS[t].to_string());
                }
            }
        }
        parts.join(" و")
    }

    let mut groups: Vec<String> = Vec::new();
    let millions = n / 1_000_000;
    let thousands = (n % 1_000_000) / 1_000;
    let rest = n % 1_000;

    if millions > 0 {
        match millions {
            1 => groups.push("مليون".to_string()),
            2 => groups.push("مليونان".to_string()),
            3..=10 => groups.push(format!("{} ملايين", below_thousand(millions))),
            _ => groups.push(format!("{} مليون", below_thousand(millions))),
        }
    }
    if thousands > 0 {
        match thousands {
            1 => groups.push("ألف".to_string()),
            2 => groups.push("ألفان".to_string()),
            3..=10 => groups.push(format!("{} آلاف", below_thousand(thousands))),
            _ => groups.push(format!("{} ألف", below_thousand(thousands))),
        }
    }
    if rest > 0 {
        groups.push(below_thousand(rest));
    }

    groups.join(" و")
}

fn number_to_english_words(n: i64) -> String {
    if n < 0 {
        return format!("minus {}", number_to_english_words(-n));
    }
    if n == 0 {
        return "zero".to_string();
    }

    const ONES: [&str; 20] = [
        "",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];

    fn below_thousand(v: i64) -> String {
        let mut parts: Vec<String> = Vec::new();
        let h = (v / 100) as usize;
        let rem = v % 100;
        if h > 0 {
            parts.push(format!("{} hundred", ONES[h]));
        }
        if rem > 0 {
            if rem < 20 {
                parts.push(ONES[rem as usize].to_string());
            } else {
                let t = (rem / 10) as usize;
                let o = (rem % 10) as usize;
                if o > 0 {
                    parts.push(format!("{}-{}", TENS[t], ONES[o]));
                } else {
                    parts.push(TENS[t].to_string());
                }
            }
        }
        parts.join(" ")
    }

    let mut groups: Vec<String> = Vec::new();
    let millions = n / 1_000_000;
    let thousands = (n % 1_000_000) / 1_000;
    let rest = n % 1_000;

    if millions > 0 {
        groups.push(format!("{} million", below_thousand(millions)));
    }
    if thousands > 0 {
        groups.push(format!("{} thousand", below_thousand(thousands)));
    }
    if rest > 0 {
        groups.push(below_thousand(rest));
    }

    groups.join(" ")
}

fn arabic_ordinal_rank(rank: u64) -> String {
    match rank {
        1 => "الأول".into(),
        2 => "الثاني".into(),
        3 => "الثالث".into(),
        4 => "الرابع".into(),
        5 => "الخامس".into(),
        6 => "السادس".into(),
        7 => "السابع".into(),
        8 => "الثامن".into(),
        9 => "التاسع".into(),
        10 => "العاشر".into(),
        n => format!("المركز {n}"),
    }
}

fn format_total_in_words_ar(score: f64) -> String {
    let rounded = (score * 100.0).round() as i64;
    let whole = rounded / 100;
    let frac = rounded % 100;
    if frac == 0 {
        number_to_arabic_words(whole)
    } else {
        format!(
            "{} فاصلة {}",
            number_to_arabic_words(whole),
            number_to_arabic_words(frac)
        )
    }
}

fn format_total_in_words_en(score: f64) -> String {
    let whole = score.round() as i64;
    number_to_english_words(whole)
}

fn round_score_f64(
    value: f64,
    mode: orbis_domain::entities::academic_policy::RoundingMode,
    dp: u32,
) -> f64 {
    use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
    let Some(dec) = rust_decimal::Decimal::from_f64(value) else {
        return value;
    };
    let rounded = orbis_app::services::calculation_engine::apply_rounding(dec, mode, dp);
    rounded.to_f64().unwrap_or(value)
}

fn json_clean_number(value: f64) -> serde_json::Value {
    if (value - value.round()).abs() < 1e-9 {
        serde_json::json!(value.round() as i64)
    } else {
        serde_json::json!(value)
    }
}

fn round_row_scores(
    rows: &mut [serde_json::Value],
    mode: orbis_domain::entities::academic_policy::RoundingMode,
    dp: u32,
) {
    const NON_SCORE_KEYS: &[&str] = &["seq", "creditHours", "credits"];
    for row in rows {
        let Some(map) = row.as_object_mut() else {
            continue;
        };
        for (key, val) in map.iter_mut() {
            if NON_SCORE_KEYS.contains(&key.as_str()) {
                continue;
            }
            if let Some(num) = val.as_f64() {
                let rounded = if key == "percentage" {
                    round_score_f64(num, mode, dp.min(2))
                } else {
                    round_score_f64(num, mode, dp)
                };
                *val = json_clean_number(rounded);
            }
        }
    }
}

fn fill_missing_row_grade_labels(
    rows: &mut [serde_json::Value],
    academic: &orbis_domain::entities::settings::AcademicSettings,
) {
    use rust_decimal::prelude::FromPrimitive;
    if academic.grade_bands.is_empty() {
        return;
    }
    let prefer_band_words = !academic.default_grading_system.eq_ignore_ascii_case("gpa");
    for row in rows {
        let Some(map) = row.as_object_mut() else {
            continue;
        };
        let is_placeholder_or_code = |s: &str| {
            let trimmed = s.trim();
            matches!(trimmed, "" | "-" | "—")
                || (prefer_band_words
                    && academic
                        .grade_bands
                        .iter()
                        .any(|b| b.code.eq_ignore_ascii_case(trimmed)))
        };
        let needs_label = ["gradeLetter", "appreciation"].iter().any(|k| {
            map.get(*k)
                .and_then(|v| v.as_str())
                .is_some_and(is_placeholder_or_code)
        });
        if !needs_label {
            continue;
        }
        let pct = map.get("percentage").and_then(|v| v.as_f64()).or_else(|| {
            let total = map.get("totalScore").and_then(|v| v.as_f64())?;
            let max = map.get("maxScore").and_then(|v| v.as_f64())?;
            if max > 0.0 {
                Some((total / max) * 100.0)
            } else {
                None
            }
        });
        let Some(pct) = pct else { continue };
        let Some(pct_dec) = rust_decimal::Decimal::from_f64(pct) else {
            continue;
        };
        let row_failed = map.get("status").and_then(|v| v.as_str()).is_some_and(|s| {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "failed" | "fail" | "deprived" | "absent" | "repeated" | "راسب" | "محروم"
            )
        });
        let policy = academic.to_academic_policy(Uuid::nil());
        let eval = policy.evaluate_percentage_with_threshold(
            pct_dec,
            policy.passing_threshold_percentage,
            row_failed,
        );
        let label = if eval.letter_grade_ar.trim().is_empty() {
            eval.letter_grade
        } else {
            eval.letter_grade_ar
        };
        for key in ["gradeLetter", "appreciation"] {
            if map
                .get(key)
                .and_then(|v| v.as_str())
                .is_some_and(is_placeholder_or_code)
            {
                map.insert(key.into(), serde_json::json!(label));
            }
        }
    }
}

fn enrich_summary_fields(
    obj: &mut serde_json::Map<String, serde_json::Value>,
    academic: &orbis_domain::entities::settings::AcademicSettings,
    batch_rank_is_tied: bool,
) {
    use rust_decimal::prelude::FromPrimitive;

    let report_total = obj
        .get("report")
        .and_then(|r| r.get("totalScore").or_else(|| r.get("total_score")))
        .and_then(|v| v.as_f64());
    let report_max = obj
        .get("report")
        .and_then(|r| {
            r.get("maxPossibleScore")
                .or_else(|| r.get("max_possible_score"))
        })
        .and_then(|v| v.as_f64());
    let report_pct = obj
        .get("report")
        .and_then(|r| {
            r.get("overallPercentage")
                .or_else(|| r.get("overall_percentage"))
        })
        .and_then(|v| v.as_f64());
    let report_status = obj
        .get("report")
        .and_then(|r| r.get("status"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let student_rank = obj
        .get("student")
        .and_then(|s| s.get("rankInClass").or_else(|| s.get("rank_in_class")))
        .cloned();
    let student_rank_tied = obj
        .get("student")
        .and_then(|s| s.get("rankIsTied").or_else(|| s.get("rank_is_tied")))
        .and_then(|v| v.as_bool())
        .unwrap_or(batch_rank_is_tied);

    let summary_val = obj
        .entry("summary")
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(summary) = summary_val.as_object_mut() else {
        return;
    };

    let raw_total = report_total.or_else(|| {
        summary
            .get("totalScore")
            .or_else(|| summary.get("total_score"))
            .and_then(|v| v.as_f64())
    });

    if let Some(total) = raw_total {
        let rounded_total = round_score_f64(total, academic.rounding_mode, academic.decimal_places);
        let clean_total = json_clean_number(rounded_total);
        summary.insert("totalScore".into(), clean_total.clone());
        summary.insert("total_score".into(), clean_total);
        summary
            .entry("totalInWords")
            .or_insert_with(|| serde_json::json!(format_total_in_words_ar(rounded_total)));
        summary
            .entry("totalInWordsEn")
            .or_insert_with(|| serde_json::json!(format_total_in_words_en(rounded_total)));
    }

    if let Some(max) = report_max {
        let rounded_max = round_score_f64(max, academic.rounding_mode, academic.decimal_places);
        summary
            .entry("maxPossibleScore")
            .or_insert_with(|| json_clean_number(rounded_max));
    }

    if let Some(pct) = report_pct {
        let rounded_pct =
            round_score_f64(pct, academic.rounding_mode, academic.decimal_places.min(1));
        summary
            .entry("percentage")
            .or_insert_with(|| serde_json::json!(format!("{rounded_pct:.1}%")));

        let policy = academic.to_academic_policy(Uuid::nil());
        let (app_ar, app_en) = if let Some(pct_dec) = rust_decimal::Decimal::from_f64(pct) {
            let eval = policy.evaluate_percentage(pct_dec);
            let ar = if eval.letter_grade_ar.trim().is_empty() {
                eval.letter_grade.clone()
            } else {
                eval.letter_grade_ar.clone()
            };
            let en = policy
                .grade_bands
                .iter()
                .find(|b| b.code == eval.letter_grade)
                .map(|b| b.label.clone())
                .unwrap_or_else(|| {
                    if eval.is_passed {
                        "Pass".into()
                    } else {
                        "Fail".into()
                    }
                });
            (ar, en)
        } else {
            ("راسب".into(), "Fail".into())
        };
        summary
            .entry("appreciation")
            .or_insert_with(|| serde_json::json!(app_ar));
        summary
            .entry("appreciationEn")
            .or_insert_with(|| serde_json::json!(app_en));
    }

    let rank_num = student_rank.as_ref().and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
    });
    let allowed_rank = if academic.ranking_enabled {
        rank_num.filter(|r| {
            academic
                .max_displayed_rank
                .is_none_or(|max_r| *r <= max_r as u64)
        })
    } else {
        None
    };

    if let Some(r) = allowed_rank {
        let ordinal = arabic_ordinal_rank(r);
        let rank_text = if academic.show_tied_rank_label && student_rank_tied {
            format!("{ordinal} مكرر")
        } else {
            ordinal
        };
        summary
            .entry("rank")
            .or_insert_with(|| serde_json::json!(r));
        summary
            .entry("rankInClass")
            .or_insert_with(|| serde_json::json!(r));
        summary
            .entry("rankText")
            .or_insert_with(|| serde_json::json!(rank_text));
    } else {
        summary
            .entry("rankInClass")
            .or_insert_with(|| serde_json::json!("—"));
        summary
            .entry("rankText")
            .or_insert_with(|| serde_json::json!("—"));
    }

    let raw_status = report_status.or_else(|| {
        summary
            .get("status")
            .and_then(|value| value.as_str())
            .map(str::to_owned)
    });
    if let Some(status) = raw_status
        .as_deref()
        .filter(|status| !status.trim().is_empty())
    {
        let (res_ar, res_en) = match status.to_lowercase().as_str() {
            "passed" | "pass" | "passed_with_honors" | "promoted" | "ناجح" => ("ناجح", "PASS"),
            "failed" | "fail" | "repeated" | "راسب" => ("راسب", "FAIL"),
            "incomplete" | "غير مكتمل" => ("غير مكتمل", "INCOMPLETE"),
            "resit_eligible" | "supplementary" | "دور ثانٍ" | "دور ثان" | "مكمل" => {
                ("دور ثانٍ", "SECOND ROUND")
            }
            "exempt" | "معفى" => ("معفى", "EXEMPT"),
            "conditional_pass" => ("نجاح مشروط", "CONDITIONAL PASS"),
            "deprived" => ("محروم", "DEPRIVED"),
            "absent" => ("غائب", "ABSENT"),
            "probation" => ("تحت المراقبة", "PROBATION"),
            "withdrawn" => ("منسحب", "WITHDRAWN"),
            _ => (status, status),
        };
        summary
            .entry("status")
            .or_insert_with(|| serde_json::json!(res_ar));
        summary
            .entry("resultText")
            .or_insert_with(|| serde_json::json!(res_ar));
        summary
            .entry("resultTextEn")
            .or_insert_with(|| serde_json::json!(res_en));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum DynamicTableShape {
    TermGrades,
    AnnualGrades,
    CertificateSubjects,
    Transcript,
}

struct DynamicColSpec {
    id: String,
    header: String,
    header_ar: String,
    field: String,
    alignment: &'static str,
    total_type: Option<&'static str>,
    total_label: Option<&'static str>,
    fixed_pct: Option<f64>,
}

fn detect_table_shape(
    obj: &serde_json::Map<String, serde_json::Value>,
    sample_row: Option<&serde_json::Map<String, serde_json::Value>>,
) -> DynamicTableShape {
    if obj
        .get("transcriptCourses")
        .and_then(|v| v.as_array())
        .is_some()
        || sample_row.is_some_and(|r| r.contains_key("courseCode") || r.contains_key("courseName"))
    {
        return DynamicTableShape::Transcript;
    }
    if sample_row.is_some_and(|r| r.contains_key("term1Score")) {
        return DynamicTableShape::AnnualGrades;
    }
    if sample_row.is_some_and(|r| r.contains_key("subject_name") || r.contains_key("t1_coursework"))
    {
        return DynamicTableShape::CertificateSubjects;
    }
    DynamicTableShape::TermGrades
}

fn extract_report_str<'a>(
    obj: &'a serde_json::Map<String, serde_json::Value>,
    camel: &str,
    snake: &str,
) -> Option<&'a str> {
    obj.get("report")
        .and_then(|r| r.as_object())
        .and_then(|r| {
            r.get(camel)
                .or_else(|| r.get(snake))
                .and_then(|v| v.as_str())
        })
        .or_else(|| {
            obj.get(camel)
                .or_else(|| obj.get(snake))
                .and_then(|v| v.as_str())
        })
}

fn is_monthly_print_context(
    obj: &serde_json::Map<String, serde_json::Value>,
    sample_row: Option<&serde_json::Map<String, serde_json::Value>>,
    db_schemes: &[crate::models::assessment_scheme::Model],
) -> bool {
    if let Some(role) = extract_report_str(obj, "assessmentRole", "assessment_role") {
        let r = role.to_lowercase();
        if matches!(r.as_str(), "monthly_assessment" | "monthly_exam") {
            return true;
        }
        if matches!(
            r.as_str(),
            "term_final_exam" | "midterm_exam" | "annual_final_exam"
        ) {
            return false;
        }
    }

    let period_type = extract_report_str(obj, "periodType", "period_type")
        .unwrap_or("")
        .to_lowercase();

    if matches!(
        period_type.as_str(),
        "monthly" | "month" | "monthly_period" | "periodic_monthly"
    ) {
        return true;
    }

    if matches!(
        period_type.as_str(),
        "semester" | "trimester" | "quarter" | "term" | "annual"
    ) {
        return false;
    }

    if let Some(row) = sample_row {
        use orbis_domain::entities::assessment_scheme::AssessmentComponent;
        for scheme in db_schemes {
            if scheme.level.eq_ignore_ascii_case("monthly_period") {
                if let Ok(comps) =
                    serde_json::from_str::<Vec<AssessmentComponent>>(&scheme.components_json)
                {
                    if comps.iter().any(|c| row.contains_key(&c.code)) {
                        return true;
                    }
                }
            }
        }
    }

    false
}

fn build_dynamic_table_columns(
    shape: DynamicTableShape,
    has_credits: bool,
    is_monthly: bool,
    explicit_scheme_id: Option<uuid::Uuid>,
    inst_type: &str,
    sample_row: Option<&serde_json::Map<String, serde_json::Value>>,
    db_schemes: &[crate::models::assessment_scheme::Model],
) -> serde_json::Value {
    use orbis_domain::entities::assessment_scheme::{AssessmentComponent, AssessmentComponentKind};

    let preferred_levels: &[&str] = match shape {
        DynamicTableShape::AnnualGrades => &["annual"],
        DynamicTableShape::CertificateSubjects => &["annual", "certificate"],
        DynamicTableShape::Transcript | DynamicTableShape::TermGrades if is_monthly => &[
            "monthly_period",
            "coursework",
            "term",
            "module_assessment",
            "final",
        ],
        DynamicTableShape::Transcript | DynamicTableShape::TermGrades => &[
            "term",
            "monthly_period",
            "module_assessment",
            "coursework",
            "final",
        ],
    };

    let matched_scheme = explicit_scheme_id
        .and_then(|id| db_schemes.iter().find(|s| s.id == id))
        .or_else(|| {
            preferred_levels.iter().find_map(|lvl| {
                db_schemes
                    .iter()
                    .filter(|s| {
                        s.level.eq_ignore_ascii_case(lvl)
                            && (s.institution_scope.eq_ignore_ascii_case(inst_type)
                                || s.institution_scope.eq_ignore_ascii_case("all"))
                    })
                    .max_by_key(|s| {
                        (
                            s.is_default,
                            s.institution_scope.eq_ignore_ascii_case(inst_type),
                        )
                    })
            })
        });

    let mut eval_cols: Vec<(String, String, String, String)> = Vec::new();
    if let Some(scheme) = matched_scheme {
        let is_monthly_scheme = scheme.level.eq_ignore_ascii_case("monthly_period");
        if let Ok(mut comps) =
            serde_json::from_str::<Vec<AssessmentComponent>>(&scheme.components_json)
        {
            comps.sort_by_key(|c| c.sort_order);
            for comp in comps {
                let field = if is_monthly_scheme
                    || sample_row.is_some_and(|r| r.contains_key(&comp.code))
                {
                    comp.code.clone()
                } else if shape == DynamicTableShape::CertificateSubjects {
                    continue;
                } else if matches!(
                    comp.component_type,
                    Some(
                        AssessmentComponentKind::FinalExam
                            | AssessmentComponentKind::Practical
                            | AssessmentComponentKind::Lab
                    )
                ) {
                    "examScore".to_string()
                } else {
                    "courseworkScore".to_string()
                };
                if !eval_cols.iter().any(|(_, _, _, f)| f == &field) {
                    let header_ar = comp
                        .name_ar
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(&comp.name)
                        .to_string();
                    eval_cols.push((comp.code, comp.name, header_ar, field));
                }
            }
        }
    }

    if eval_cols.is_empty() {
        match shape {
            DynamicTableShape::AnnualGrades => {
                if sample_row.is_some_and(|r| r.contains_key("term1Coursework")) {
                    eval_cols.push((
                        "term1Coursework".into(),
                        "S1 Resultant".into(),
                        "المحصلة الأولى".into(),
                        "term1Coursework".into(),
                    ));
                    eval_cols.push((
                        "term1Exam".into(),
                        "S1 Exam".into(),
                        "نصف العام".into(),
                        "term1Exam".into(),
                    ));
                    eval_cols.push((
                        "term1Score".into(),
                        "S1 Total".into(),
                        "مجموع ف1".into(),
                        "term1Score".into(),
                    ));
                    eval_cols.push((
                        "term2Coursework".into(),
                        "S2 Resultant".into(),
                        "المحصلة الثانية".into(),
                        "term2Coursework".into(),
                    ));
                    eval_cols.push((
                        "term2Exam".into(),
                        "S2 Exam".into(),
                        "نهاية العام".into(),
                        "term2Exam".into(),
                    ));
                    eval_cols.push((
                        "term2Score".into(),
                        "S2 Total".into(),
                        "مجموع ف2".into(),
                        "term2Score".into(),
                    ));
                } else {
                    eval_cols.push((
                        "term1Score".into(),
                        "Term 1".into(),
                        "الفصل الأول".into(),
                        "term1Score".into(),
                    ));
                    eval_cols.push((
                        "term2Score".into(),
                        "Term 2".into(),
                        "الفصل الثاني".into(),
                        "term2Score".into(),
                    ));
                }
            }
            DynamicTableShape::CertificateSubjects => {
                eval_cols.push((
                    "t1_coursework".into(),
                    "S1 Resultant".into(),
                    "محصلة ف1".into(),
                    "t1_coursework".into(),
                ));
                eval_cols.push((
                    "t1_exam".into(),
                    "S1 Exam".into(),
                    "اختبار ف1".into(),
                    "t1_exam".into(),
                ));
                eval_cols.push((
                    "t1_total".into(),
                    "S1 Total".into(),
                    "مجموع ف1".into(),
                    "t1_total".into(),
                ));
                eval_cols.push((
                    "t2_coursework".into(),
                    "S2 Resultant".into(),
                    "محصلة ف2".into(),
                    "t2_coursework".into(),
                ));
                eval_cols.push((
                    "t2_exam".into(),
                    "S2 Exam".into(),
                    "اختبار ف2".into(),
                    "t2_exam".into(),
                ));
                eval_cols.push((
                    "t2_total".into(),
                    "S2 Total".into(),
                    "مجموع ف2".into(),
                    "t2_total".into(),
                ));
            }
            DynamicTableShape::Transcript => {
                eval_cols.push((
                    "gradeScore".into(),
                    "Grade".into(),
                    "الدرجة".into(),
                    "gradeScore".into(),
                ));
            }
            DynamicTableShape::TermGrades => {
                eval_cols.push((
                    "courseworkScore".into(),
                    "Continuous Assessment".into(),
                    "التقييم المستمر".into(),
                    "courseworkScore".into(),
                ));
                eval_cols.push((
                    "examScore".into(),
                    "Final Exam".into(),
                    "الاختبار النهائي".into(),
                    "examScore".into(),
                ));
            }
        }
    }

    let mut specs: Vec<DynamicColSpec> = Vec::new();
    match shape {
        DynamicTableShape::Transcript => {
            specs.push(DynamicColSpec {
                id: "courseCode".into(),
                header: "Course Code".into(),
                header_ar: "رمز المقرر".into(),
                field: "courseCode".into(),
                alignment: "center",
                total_type: None,
                total_label: None,
                fixed_pct: Some(15.0),
            });
            specs.push(DynamicColSpec {
                id: "courseName".into(),
                header: "Course Title".into(),
                header_ar: "اسم المقرر الدراسي".into(),
                field: "courseName".into(),
                alignment: "start",
                total_type: Some("label"),
                total_label: Some("إجمالي الساعات المعتمدة"),
                fixed_pct: Some(36.0),
            });
            if has_credits || sample_row.is_some_and(|r| r.contains_key("creditHours")) {
                specs.push(DynamicColSpec {
                    id: "creditHours".into(),
                    header: "Credits".into(),
                    header_ar: "الساعات".into(),
                    field: "creditHours".into(),
                    alignment: "center",
                    total_type: Some("sum"),
                    total_label: None,
                    fixed_pct: None,
                });
            }
            for (id, header, header_ar, field) in eval_cols {
                specs.push(DynamicColSpec {
                    id,
                    header,
                    header_ar,
                    field,
                    alignment: "center",
                    total_type: None,
                    total_label: None,
                    fixed_pct: None,
                });
            }
            specs.push(DynamicColSpec {
                id: "gradeLetter".into(),
                header: "Letter".into(),
                header_ar: "الرمز".into(),
                field: "gradeLetter".into(),
                alignment: "center",
                total_type: None,
                total_label: None,
                fixed_pct: None,
            });
        }
        DynamicTableShape::CertificateSubjects => {
            specs.push(DynamicColSpec {
                id: "seq".into(),
                header: "No".into(),
                header_ar: "م".into(),
                field: "seq".into(),
                alignment: "center",
                total_type: None,
                total_label: None,
                fixed_pct: Some(4.0),
            });
            specs.push(DynamicColSpec {
                id: "subject_name".into(),
                header: "Subject".into(),
                header_ar: "المادة الدراسية".into(),
                field: "subject_name".into(),
                alignment: "start",
                total_type: Some("label"),
                total_label: Some("المجموع العام / Total"),
                fixed_pct: Some(20.0),
            });
            specs.push(DynamicColSpec {
                id: "max_score".into(),
                header: "Max".into(),
                header_ar: "الكبرى".into(),
                field: "max_score".into(),
                alignment: "center",
                total_type: Some("sum"),
                total_label: None,
                fixed_pct: None,
            });
            specs.push(DynamicColSpec {
                id: "min_score".into(),
                header: "Min".into(),
                header_ar: "الصغرى".into(),
                field: "min_score".into(),
                alignment: "center",
                total_type: Some("sum"),
                total_label: None,
                fixed_pct: None,
            });
            for (id, header, header_ar, field) in eval_cols {
                specs.push(DynamicColSpec {
                    id,
                    header,
                    header_ar,
                    field,
                    alignment: "center",
                    total_type: Some("sum"),
                    total_label: None,
                    fixed_pct: None,
                });
            }
            specs.push(DynamicColSpec {
                id: "annual_total".into(),
                header: "Total".into(),
                header_ar: "المجموع".into(),
                field: "annual_total".into(),
                alignment: "center",
                total_type: Some("sum"),
                total_label: None,
                fixed_pct: None,
            });
            specs.push(DynamicColSpec {
                id: "appreciation".into(),
                header: "Grade".into(),
                header_ar: "التقدير".into(),
                field: "appreciation".into(),
                alignment: "center",
                total_type: None,
                total_label: None,
                fixed_pct: None,
            });
        }
        DynamicTableShape::TermGrades | DynamicTableShape::AnnualGrades => {
            specs.push(DynamicColSpec {
                id: "subjectName".into(),
                header: "Subject".into(),
                header_ar: "المادة".into(),
                field: "subjectName".into(),
                alignment: "start",
                total_type: Some("label"),
                total_label: Some("المجموع الكلي"),
                fixed_pct: Some(if is_monthly { 24.0 } else { 30.0 }),
            });
            if has_credits {
                specs.push(DynamicColSpec {
                    id: "creditHours".into(),
                    header: "Credits".into(),
                    header_ar: "الساعات".into(),
                    field: "creditHours".into(),
                    alignment: "center",
                    total_type: Some("sum"),
                    total_label: None,
                    fixed_pct: None,
                });
            }
            for (id, header, header_ar, field) in eval_cols {
                specs.push(DynamicColSpec {
                    id,
                    header,
                    header_ar,
                    field,
                    alignment: "center",
                    total_type: Some("sum"),
                    total_label: None,
                    fixed_pct: None,
                });
            }
            specs.push(DynamicColSpec {
                id: "totalScore".into(),
                header: "Total".into(),
                header_ar: "المجموع".into(),
                field: "totalScore".into(),
                alignment: "center",
                total_type: Some("sum"),
                total_label: None,
                fixed_pct: None,
            });
            specs.push(DynamicColSpec {
                id: "gradeLetter".into(),
                header: "Grade".into(),
                header_ar: "التقدير".into(),
                field: "gradeLetter".into(),
                alignment: "center",
                total_type: None,
                total_label: None,
                fixed_pct: None,
            });
        }
    }

    let fixed_total: f64 = specs.iter().filter_map(|s| s.fixed_pct).sum();
    let flex_count = specs
        .iter()
        .filter(|s| s.fixed_pct.is_none())
        .count()
        .max(1) as f64;
    let flex_pct = (100.0 - fixed_total).max(10.0) / flex_count;

    let cols_json: Vec<serde_json::Value> = specs
        .into_iter()
        .map(|spec| {
            let pct = spec.fixed_pct.unwrap_or(flex_pct);
            let mut col = serde_json::json!({
                "id": spec.id,
                "header": spec.header,
                "headerAr": spec.header_ar,
                "field": spec.field,
                "width": format!("{pct:.1}%"),
                "alignment": spec.alignment,
            });
            if let Some(tt) = spec.total_type {
                col["total"] = serde_json::json!(tt);
                col["totalType"] = serde_json::json!(tt);
            }
            if let Some(tl) = spec.total_label {
                col["totalLabel"] = serde_json::json!(tl);
            }
            col
        })
        .collect();

    serde_json::Value::Array(cols_json)
}

#[derive(Clone)]
struct CachedPrintOrgConfig {
    academic_settings: orbis_domain::entities::settings::AcademicSettings,
    db_schemes: Vec<crate::models::assessment_scheme::Model>,
    cached_at: std::time::Instant,
}

fn print_config_cache() -> &'static std::sync::RwLock<HashMap<uuid::Uuid, CachedPrintOrgConfig>> {
    static CACHE: std::sync::OnceLock<
        std::sync::RwLock<HashMap<uuid::Uuid, CachedPrintOrgConfig>>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::RwLock::new(HashMap::new()))
}

pub fn invalidate_print_config_cache(org_id: uuid::Uuid) {
    if let Ok(mut guard) = print_config_cache().write() {
        guard.remove(&org_id);
    }
}

/// Enriches all print contexts in a batch before passing them to `docforge-engine`:
/// - Injects full organization branding (`$org` and `org`).
/// - Generates `tableColumns` once per distinct table shape from the organization's active `assessment_schemes` in DB.
struct StudentIdentityPrintProvider {
    db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for StudentIdentityPrintProvider {
    fn provider_key(&self) -> &str {
        "org.id_and_badges"
    }
    fn supports_report_code(&self, _code: &str) -> bool {
        false
    }

    async fn fetch_data(
        &self,
        _org_id: Uuid,
        _org: &OrgReportContext,
        _params: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        Err(DomainError::Validation(
            "Use document printing for student identity templates".into(),
        ))
    }

    async fn fetch_documents(
        &self,
        _ctx: &orbis_app::context::RequestContext,
        scope: &ResolvedScope,
        _org: &OrgReportContext,
        params: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<Vec<PrintDocumentData>, DomainError> {
        let allowed_sections = matches!(
            params.get("restrict_sections"),
            Some(ParamValue::Boolean(true))
        )
        .then_some(scope.section_ids.as_slice());
        let contexts = student_document_contexts(
            &self.db,
            scope.org_id,
            &scope.student_ids,
            locale.is_rtl(),
            allowed_sections,
        )
        .await?;
        Ok(contexts
            .into_iter()
            .map(|context| {
                let title = context
                    .pointer("/student/name")
                    .and_then(|name| name.as_str())
                    .unwrap_or_default()
                    .to_owned();
                print_context(title, context)
            })
            .collect())
    }
}

async fn student_document_contexts(
    db: &DatabaseConnection,
    org_id: Uuid,
    student_ids: &[Uuid],
    arabic: bool,
    allowed_sections: Option<&[Uuid]>,
) -> Result<Vec<serde_json::Value>, DomainError> {
    use crate::models::{enrollment, section, student};
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};

    let allowed_sections = allowed_sections.map(|ids| {
        ids.iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
    });
    let mut contexts = Vec::with_capacity(student_ids.len());
    // Keep scalar bind counts below SQLite's limit and retain the caller's ordering.
    for ids in student_ids.chunks(300) {
        let mut students: HashMap<_, _> = student::Entity::find()
            .filter(student::Column::OrgId.eq(org_id))
            .filter(student::Column::IsDeleted.eq(false))
            .filter(student::Column::Id.is_in(ids.iter().copied()))
            .find_also_related(crate::models::person::Entity)
            .all(db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .into_iter()
            .filter_map(|(student, person)| person.map(|person| (student.id, (student, person))))
            .collect();

        let mut enrollments = HashMap::new();
        for (enrollment, section) in enrollment::Entity::find()
            .filter(enrollment::Column::OrgId.eq(org_id))
            .filter(enrollment::Column::StudentId.is_in(ids.iter().copied()))
            .filter(enrollment::Column::Status.is_in(["active", "pending_approval"]))
            .order_by_asc(enrollment::Column::Status)
            .order_by_desc(enrollment::Column::EnrolledAt)
            .order_by_asc(enrollment::Column::Id)
            .find_also_related(section::Entity)
            .all(db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
        {
            if allowed_sections.as_ref().is_none_or(|allowed| {
                enrollment
                    .section_id
                    .is_some_and(|id| allowed.contains(&id))
            }) {
                enrollments.entry(enrollment.student_id).or_insert((
                    enrollment,
                    section.filter(|section| section.org_id == org_id),
                ));
            }
        }

        for id in ids {
            let Some((student, person)) = students.remove(id) else {
                continue;
            };
            let enrolled = enrollments.remove(id);
            if allowed_sections.is_some() && enrolled.is_none() {
                continue;
            }
            let (enrollment, section) = match enrolled {
                Some((enrollment, section)) => (Some(enrollment), section),
                None => (None, None),
            };
            let name = |parts: [Option<&str>; 3]| {
                parts
                    .into_iter()
                    .flatten()
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let mut full_name = name([
                Some(&person.first_name),
                person.middle_name.as_deref(),
                Some(&person.last_name),
            ]);
            if full_name.is_empty() {
                full_name = person
                    .display_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .unwrap_or(&student.student_number)
                    .to_owned();
            }
            let full_name_ar = name([
                person.first_name_ar.as_deref(),
                person.middle_name_ar.as_deref(),
                person.last_name_ar.as_deref(),
            ]);
            let full_name_ar = (!full_name_ar.is_empty()).then_some(full_name_ar);
            let section_name_ar = section
                .as_ref()
                .and_then(|section| section.name_ar.as_deref());
            let section_name = section.as_ref().map(|section| {
                if arabic {
                    section_name_ar
                        .filter(|name| !name.is_empty())
                        .unwrap_or(&section.name)
                } else {
                    &section.name
                }
            });
            let national_id = person
                .national_id
                .as_ref()
                .or(person.passport_number.as_ref());
            let localized_full_name = if arabic {
                full_name_ar.as_deref().unwrap_or(&full_name)
            } else {
                full_name.as_str()
            };
            let mut student_data = serde_json::to_value(&student)
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let aliases = serde_json::json!({
                "name": localized_full_name, "nameAr": full_name_ar.as_ref().unwrap_or(&full_name),
                "full_name": localized_full_name, "full_name_ar": full_name_ar.as_ref().unwrap_or(&full_name),
                "studentNumber": student.student_number, "nationalId": national_id, "national_id": national_id,
                "avatarUrl": person.avatar_url, "avatar_url": person.avatar_url,
                "sectionId": section.as_ref().map(|section| section.id), "sectionName": section_name,
                "sectionNameAr": section_name_ar, "section_name": section_name, "section_name_ar": section_name_ar,
                "class_code": section.as_ref().map(|section| &section.code), "level": section.as_ref().and_then(|section| section.level.as_ref())
            });
            if let (Some(data), serde_json::Value::Object(aliases)) =
                (student_data.as_object_mut(), aliases)
            {
                data.extend(aliases);
            }
            let mut person_data = serde_json::to_value(&person)
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if let Some(data) = person_data.as_object_mut() {
                data.remove("normalized_name");
                data.insert("full_name".into(), serde_json::json!(localized_full_name));
                data.insert("full_name_ar".into(), serde_json::json!(full_name_ar));
            }
            contexts.push(serde_json::json!({
                "student": student_data, "person": person_data, "enrollment": enrollment, "class": section
            }));
        }
    }
    Ok(contexts)
}

/// Bind the data-only form's printed rows to subjects selected in the persisted template.
pub fn bind_certificate_rows(
    document: &docforge_engine::model::document::TemplateDocument,
    contexts: &mut [serde_json::Value],
) -> Result<(), String> {
    use serde_json::{Value, json};

    let mut bindings = Vec::new();
    let mut assigned = std::collections::HashSet::new();
    for field in document.variables.keys() {
        let Some(row_key) = field.strip_suffix(".annual") else {
            continue;
        };
        let Some((namespace, slot)) = row_key.split_once(".row") else {
            continue;
        };
        if !matches!(namespace, "subjectSlots" | "ministry")
            || slot.is_empty()
            || !slot.bytes().all(|byte| byte.is_ascii_digit())
        {
            continue;
        }
        let Some(variable) = document.variables.get(row_key) else {
            continue;
        };
        let id = uuid::Uuid::parse_str(&variable.source)
            .map_err(|_| format!("Invalid subject binding for {row_key}"))?;
        if !assigned.insert(id) {
            return Err("A subject is assigned to more than one certificate row".into());
        }
        bindings.push((namespace, format!("row{slot}"), id.to_string()));
    }
    if bindings.is_empty() {
        return Err("اربط خانات الشهادة بالمواد من لوحة المتغيرات في القالب قبل الطباعة.".into());
    }

    let legacy = document
        .variables
        .keys()
        .any(|key| key.starts_with("ministry."));
    let mut matched_subject = false;
    for context in contexts {
        let Some(subjects) = context["subjects"].as_array() else {
            continue;
        };
        let fields: Vec<_> = bindings
            .iter()
            .map(|(namespace, field, id)| {
                let mut matches = subjects.iter().filter(|subject| {
                    subject
                        .get("subject_id")
                        .unwrap_or(&subject["subjectId"])
                        .as_str()
                        == Some(id.as_str())
                });
                let row = matches.next().filter(|_| matches.next().is_none());
                matched_subject |= row.is_some();
                let score = |canonical: &str, legacy: &str, flag: &str| {
                    row.and_then(|subject| {
                        subject
                            .get(canonical)
                            .or_else(|| (subject[flag] == true).then(|| &subject[legacy]))
                    })
                    .cloned()
                    .unwrap_or_default()
                };
                let annual = row
                    .filter(|subject| {
                        !subject["term1_total"].is_null()
                            || !subject["term2_total"].is_null()
                            || subject["hasTerm1"] == true
                            || subject["hasTerm2"] == true
                    })
                    .and_then(|subject| subject.get("annual_total"))
                    .cloned()
                    .unwrap_or_default();
                (
                    *namespace,
                    field.clone(),
                    json!({
                        "annual": annual,
                        "term1Coursework": score("term1_coursework", "term1Coursework", "hasTerm1"),
                        "term1Exam": score("term1_exam", "term1Exam", "hasTerm1Exam"),
                        "term1Total": score("term1_total", "term1Score", "hasTerm1"),
                        "term2Coursework": score("term2_coursework", "term2Coursework", "hasTerm2"),
                        "term2Exam": score("term2_exam", "term2Exam", "hasTerm2Exam"),
                        "term2Total": score("term2_total", "term2Score", "hasTerm2"),
                    }),
                )
            })
            .collect();
        if legacy {
            // Old saved layouts can keep their ministry.* tags. Project their values
            // from the same fields used by the annual and current preprinted layouts.
            let mut aliases = match context["ministry"].as_object() {
                Some(existing) => existing.clone(),
                None => serde_json::Map::new(),
            };
            for (old, canonical) in [
                ("classAr", "grade_level"),
                ("classEn", "grade_level"),
                ("sectionAr", "section_name_ar"),
                ("sectionEn", "section_name_en"),
                ("nameAr", "name_ar"),
                ("nameEn", "name_en"),
                ("sexAr", "sex_ar"),
                ("sexEn", "sex_en"),
                ("birthDate", "birth_date"),
                ("birthPlace", "birth_place"),
                ("schoolNumber", "school_number"),
                ("nationality", "nationality"),
            ] {
                if let Some(value) = context["student"].get(canonical) {
                    aliases.insert(old.into(), value.clone());
                }
            }
            context["ministry"] = Value::Object(aliases);
        }
        for (namespace, field, value) in fields {
            if let Some(Value::Object(object)) = context.get_mut(namespace) {
                object.insert(field, value);
            } else {
                context[namespace] = json!({ field: value });
            }
        }
    }
    if !matched_subject {
        return Err("المواد المرتبطة بقالب الشهادة لا تطابق مواد النتائج المحددة.".into());
    }
    Ok(())
}

pub async fn enrich_batch_print_contexts_from_db(
    db: &DatabaseConnection,
    contexts: &mut [serde_json::Value],
    org_context: &OrgReportContext,
) -> Result<(), String> {
    use crate::models::assessment_scheme;
    use crate::repositories::policy_repo::PgPolicyRepo;
    use orbis_app::ports::repositories::PolicyRepository;
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

    const CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(60);

    let org_json = docforge_org_context(org_context).map_err(|e| e.to_string())?;

    let inst_type = org_context
        .institution_type
        .as_deref()
        .unwrap_or("general")
        .to_lowercase();

    let needs_columns = contexts.iter().any(|c| {
        c.as_object().is_some_and(|obj| {
            !obj.contains_key("tableColumns")
                && (obj.get("subjects").and_then(|v| v.as_array()).is_some()
                    || obj.get("grades").and_then(|v| v.as_array()).is_some()
                    || obj
                        .get("transcriptCourses")
                        .and_then(|v| v.as_array())
                        .is_some())
        })
    });

    let (academic_settings, db_schemes) = if needs_columns {
        let cached = print_config_cache().read().ok().and_then(|guard| {
            guard.get(&org_context.id).and_then(|entry| {
                if entry.cached_at.elapsed() < CACHE_TTL {
                    Some((entry.academic_settings.clone(), entry.db_schemes.clone()))
                } else {
                    None
                }
            })
        });

        if let Some((settings, schemes)) = cached {
            (settings, schemes)
        } else {
            let settings = PgPolicyRepo::new(db.clone())
                .get_settings(org_context.id)
                .await
                .map_err(|error| format!("Failed to load report policy: {error}"))?
                .academic;
            let schemes = assessment_scheme::Entity::find()
                .filter(assessment_scheme::Column::OrgId.eq(org_context.id))
                .all(db)
                .await
                .map_err(|e| format!("Failed to load assessment schemes: {e}"))?;

            if let Ok(mut guard) = print_config_cache().write() {
                guard.insert(
                    org_context.id,
                    CachedPrintOrgConfig {
                        academic_settings: settings.clone(),
                        db_schemes: schemes.clone(),
                        cached_at: std::time::Instant::now(),
                    },
                );
            }
            (settings, schemes)
        }
    } else {
        (Default::default(), Vec::new())
    };

    let mut batch_rank_counts: HashMap<u64, usize> = HashMap::new();
    for context in contexts.iter() {
        if let Some(r) = context
            .get("student")
            .and_then(|s| s.get("rankInClass").or_else(|| s.get("rank_in_class")))
            .and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
            })
        {
            *batch_rank_counts.entry(r).or_insert(0) += 1;
        }
    }

    let mut cached_columns: HashMap<
        (DynamicTableShape, bool, bool, Option<uuid::Uuid>),
        serde_json::Value,
    > = HashMap::new();

    for (index, context) in contexts.iter_mut().enumerate() {
        let obj = context
            .as_object_mut()
            .ok_or_else(|| format!("Data context at index {index} must be a JSON object"))?;
        obj.entry("$org").or_insert_with(|| org_json.clone());
        obj.entry("org").or_insert_with(|| org_json.clone());

        if obj.contains_key("tableColumns") {
            continue;
        }
        let Some(rows) = obj
            .get("subjects")
            .or_else(|| obj.get("grades"))
            .or_else(|| obj.get("transcriptCourses"))
            .and_then(|v| v.as_array())
        else {
            continue;
        };

        let sample_row = rows.first().and_then(|r| r.as_object());
        let shape = detect_table_shape(obj, sample_row);
        let has_credits = (inst_type == "university" || shape == DynamicTableShape::Transcript)
            && sample_row.is_some_and(|r| {
                r.get("creditHours")
                    .and_then(|v| v.as_f64())
                    .is_some_and(|c| c > 0.0)
            });

        let is_monthly = is_monthly_print_context(obj, sample_row, &db_schemes);
        let explicit_scheme_id =
            extract_report_str(obj, "assessmentSchemeId", "assessment_scheme_id")
                .and_then(|s| uuid::Uuid::parse_str(s).ok());

        let cols = cached_columns
            .entry((shape, has_credits, is_monthly, explicit_scheme_id))
            .or_insert_with(|| {
                build_dynamic_table_columns(
                    shape,
                    has_credits,
                    is_monthly,
                    explicit_scheme_id,
                    &inst_type,
                    sample_row,
                    &db_schemes,
                )
            })
            .clone();

        for key in ["subjects", "grades", "transcriptCourses"] {
            if let Some(serde_json::Value::Array(arr)) = obj.get_mut(key) {
                round_row_scores(
                    arr,
                    academic_settings.rounding_mode,
                    academic_settings.decimal_places,
                );
                fill_missing_row_grade_labels(arr, &academic_settings);
            }
        }
        let batch_rank_is_tied = obj
            .get("student")
            .and_then(|s| s.get("rankInClass").or_else(|| s.get("rank_in_class")))
            .and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
            })
            .is_some_and(|r| batch_rank_counts.get(&r).copied().unwrap_or(0) > 1);
        enrich_summary_fields(obj, &academic_settings, batch_rank_is_tied);
        obj.insert("tableColumns".into(), cols);
    }

    // Enrich financial receipt contexts with ZATCA Phase-1 TLV QR when applicable
    if let Some(tax_id) = org_context
        .tax_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let is_saudi = org_context
            .currency_code
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case("SAR"))
            || org_context
                .country_name
                .as_deref()
                .is_some_and(|n| n.contains("Saudi") || n.contains("السعودية"));
        if is_saudi {
            let seller = if org_context.name_ar.trim().is_empty() {
                org_context.name.as_str()
            } else {
                org_context.name_ar.as_str()
            };
            for ctx_val in contexts.iter_mut() {
                if let Some(receipt) = ctx_val.get_mut("receipt").and_then(|v| v.as_object_mut()) {
                    let has_qr = receipt
                        .get("zatca_qr")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| !s.trim().is_empty());
                    if !has_qr {
                        let ts = receipt.get("date").and_then(|v| v.as_str()).unwrap_or("");
                        let total = receipt
                            .get("amount")
                            .map(|v| match v {
                                serde_json::Value::Number(n) => n.to_string(),
                                serde_json::Value::String(s) => s.clone(),
                                _ => "0.00".into(),
                            })
                            .unwrap_or_else(|| "0.00".into());
                        let vat = receipt
                            .get("tax_amount")
                            .or_else(|| receipt.get("taxAmount"))
                            .map(|v| match v {
                                serde_json::Value::Number(n) => n.to_string(),
                                serde_json::Value::String(s) => s.clone(),
                                _ => "0.00".into(),
                            })
                            .unwrap_or_else(|| "0.00".into());
                        let qr = orbis_domain::entities::country_profile::encode_zatca_tlv_qr(
                            seller, tax_id, ts, &total, &vat,
                        );
                        receipt.insert("zatca_qr".into(), serde_json::Value::String(qr));
                    }
                }
            }
        }
    }

    Ok(())
}

// ═══════════════════════════════════════════════════════════════
// SHARED PARAMETER & SQL HELPERS
// ═══════════════════════════════════════════════════════════════

pub(super) fn parse_uuid_param(
    parameters: &HashMap<String, ParamValue>,
    key: &str,
) -> Result<Option<Uuid>, DomainError> {
    let Some(raw) = parameters.get(key).and_then(|v| v.as_str()) else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    Uuid::parse_str(trimmed)
        .map(Some)
        .map_err(|_| DomainError::Validation(format!("Invalid UUID for parameter '{key}'")))
}

fn decimal_to_f64(row: &sea_orm::QueryResult, col: &str) -> f64 {
    use rust_decimal::prelude::ToPrimitive;
    if let Ok(Some(d)) = row.try_get::<Option<rust_decimal::Decimal>>("", col) {
        return d.to_f64().unwrap_or(0.0);
    }
    if let Ok(d) = row.try_get::<rust_decimal::Decimal>("", col) {
        return d.to_f64().unwrap_or(0.0);
    }
    if let Ok(v) = row.try_get::<f64>("", col) {
        return v;
    }
    if let Ok(v) = row.try_get::<i64>("", col) {
        return v as f64;
    }
    0.0
}

fn date_str(row: &sea_orm::QueryResult, col: &str) -> String {
    if let Ok(Some(d)) = row.try_get::<Option<chrono::NaiveDate>>("", col) {
        return d.format("%Y-%m-%d").to_string();
    }
    if let Ok(d) = row.try_get::<chrono::NaiveDate>("", col) {
        return d.format("%Y-%m-%d").to_string();
    }
    if let Ok(Some(dt)) = row.try_get::<Option<chrono::DateTime<chrono::Utc>>>("", col) {
        return dt.format("%Y-%m-%d").to_string();
    }
    if let Ok(dt) = row.try_get::<chrono::DateTime<chrono::Utc>>("", col) {
        return dt.format("%Y-%m-%d").to_string();
    }
    row.try_get::<Option<String>>("", col)
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn col_def(
    key: &str,
    header: &str,
    header_ar: &str,
    data_type: ColumnDataType,
    width: &str,
    align: Option<ColumnAlign>,
) -> ColumnDef {
    ColumnDef {
        key: key.into(),
        header: header.into(),
        header_ar: header_ar.into(),
        data_type,
        width: Some(width.into()),
        align,
        format: None,
        visible: true,
        total_type: None,
    }
}

// ═══════════════════════════════════════════════════════════════
// FINANCE REPORT PROVIDER
// ═══════════════════════════════════════════════════════════════

/// Finance reports use the fee subledger for receivables and the posted
/// journal ledger for accounting statements. A key selects a distinct query
/// contract; none of the accounting reports are backed by tuition-fee rows.
pub struct FinanceReportDataProvider {
    pub db: DatabaseConnection,
    pub key: &'static str,
}

#[async_trait]
impl ReportDataProvider for FinanceReportDataProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        matches!(
            (self.key, report_code),
            ("finance.student_ar", "rep.finance.unpaid-students-roster")
                | ("finance.aged_receivables", "rep.finance.aged-receivables")
                | (
                    "finance.installments",
                    "rep.finance.fee-installment-schedules"
                )
                | ("finance.cash_collection", "rep.finance.daily-collection")
                | ("finance.trial_balance", "rep.finance.trial-balance")
                | ("finance.income_statement", "rep.finance.income-statement")
                | ("finance.balance_sheet", "rep.finance.balance-sheet")
                | ("finance.general_ledger", "rep.finance.general-ledger")
                | ("finance.journal_entries", "rep.finance.journal-entries")
                | ("finance.expenses", "rep.finance.expenses")
                | ("finance.vat_summary", "rep.finance.vat-summary")
                | (
                    "finance.cost_center_summary",
                    "rep.finance.cost-center-summary"
                )
        )
    }

    async fn fetch_documents(
        &self,
        _ctx: &orbis_app::context::RequestContext,
        scope: &ResolvedScope,
        org: &OrgReportContext,
        params: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<Vec<PrintDocumentData>, DomainError> {
        if self.key == "finance.journal_entries"
            && let Some(ParamValue::IdList(ids)) = params.get("record_ids")
        {
            use crate::repositories::finance_repos::FinanceRepoImpl;
            use orbis_app::ports::repositories::{AccountRepository, JournalEntryRepository};
            let repo = FinanceRepoImpl {
                db: self.db.clone(),
            };
            let mut documents = Vec::with_capacity(ids.len());
            let mut account_names = HashMap::new();
            for id in ids {
                let id = Uuid::parse_str(id)
                    .map_err(|_| DomainError::Validation("Invalid journal entry ID".into()))?;
                let entry = JournalEntryRepository::find_by_id(&repo, id)
                    .await?
                    .filter(|entry| entry.org_id == scope.org_id)
                    .ok_or_else(|| DomainError::NotFound("Journal entry not found".into()))?;
                let is_disbursement =
                    params.get("voucher_kind").and_then(ParamValue::as_str) == Some("disbursement");
                if (is_disbursement || entry.source_type == "disbursement_voucher")
                    && entry.is_reversed
                {
                    return Err(DomainError::Validation(if locale.is_rtl() {
                        "لا يمكن طباعة سند صرف معكوس كسند ساري.".into()
                    } else {
                        "A reversed disbursement cannot be printed as an active voucher.".into()
                    }));
                }
                let mut beneficiaries = Vec::new();
                if is_disbursement {
                    for line in &entry.lines {
                        if line.debit_amount > rust_decimal::Decimal::ZERO
                            && !beneficiaries.contains(&line.account_id)
                        {
                            beneficiaries.push(line.account_id);
                        }
                    }
                }
                if beneficiaries.is_empty() {
                    beneficiaries.push(entry.debit_account_id);
                }
                for account_id in beneficiaries
                    .iter()
                    .copied()
                    .chain([entry.credit_account_id])
                {
                    if let std::collections::hash_map::Entry::Vacant(slot) =
                        account_names.entry(account_id)
                    {
                        let name = AccountRepository::find_by_id(&repo, account_id)
                            .await?
                            .filter(|account| account.org_id == scope.org_id)
                            .map(|account| {
                                if locale.is_rtl() {
                                    account.name_ar.unwrap_or(account.name)
                                } else {
                                    account.name
                                }
                            })
                            .unwrap_or_default();
                        slot.insert(name);
                    }
                }
                let primary = beneficiaries
                    .iter()
                    .map(|id| account_names[id].as_str())
                    .collect::<Vec<_>>()
                    .join(" / ");
                let secondary = &account_names[&entry.credit_account_id];
                let mut org_data = docforge_org_context(org)?;
                org_data["currency"] = entry.currency_code.clone().into();
                let description = if locale.is_rtl() {
                    entry.description_ar.unwrap_or(entry.description)
                } else {
                    entry.description
                };
                let cashier_name =
                    resolve_user_display_name(&self.db, entry.created_by, locale.is_rtl()).await;
                let context = serde_json::json!({
                    "$org": org_data,
                    "voucher": {
                        "number": entry.reference_number, "date": entry.accounting_date,
                        "primaryName": primary, "secondaryName": secondary, "amount": entry.amount,
                        "currency": entry.currency_code, "description": description, "status": entry.status,
                        "cashierName": cashier_name,
                    }
                });
                documents.push(print_context(entry.reference_number, context));
            }
            return Ok(documents);
        }
        Ok(project_report_documents(
            self.fetch_data(scope.org_id, org, params, locale).await?,
            locale,
        ))
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use rust_decimal::prelude::ToPrimitive;
        use sea_orm::{ConnectionTrait, Statement};

        let is_sqlite = self.db.get_database_backend() == sea_orm::DbBackend::Sqlite;
        let sql = match (self.key, is_sqlite) {
            ("finance.student_ar", true) => {
                r#"SELECT CAST(sf.id AS text) AS record_id,
                COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), s.student_number, '') AS label,
                CAST(sf.due_date AS text) AS entry_date, COALESCE(ft.name, '') AS category,
                CAST(NULL AS DECIMAL) AS debit, CAST(NULL AS DECIMAL) AS credit,
                CASE WHEN sf.net_amount - COALESCE(sf.paid_amount, 0) > 0 THEN sf.net_amount - COALESCE(sf.paid_amount, 0) ELSE 0 END AS balance,
                COALESCE(NULLIF(ft.currency_code, ''), 'UNKNOWN') AS currency,
                sf.status AS status, COALESCE(s.student_number, '') AS reference
                FROM student_fees sf JOIN students s ON s.id = sf.student_id AND s.org_id = sf.org_id
                LEFT JOIN persons p ON p.id = s.person_id
                LEFT JOIN fee_templates ft ON ft.id = sf.fee_template_id AND ft.org_id = sf.org_id
                WHERE sf.org_id = $1 AND sf.status NOT IN ('cancelled', 'refunded')
                    AND sf.net_amount > COALESCE(sf.paid_amount, 0)
                    AND sf.due_date < DATE('now')
                    AND ($2 IS NULL OR sf.due_date >= $2) AND ($3 IS NULL OR sf.due_date <= $3)
                ORDER BY sf.due_date ASC, s.student_number ASC LIMIT 5000"#
            }
            ("finance.student_ar", false) => {
                r#"SELECT CAST(sf.id AS text) AS record_id,
                COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), s.student_number, '') AS label,
                CAST(sf.due_date AS text) AS entry_date, COALESCE(ft.name, '') AS category,
                CAST(NULL AS DECIMAL) AS debit, CAST(NULL AS DECIMAL) AS credit,
                CASE WHEN sf.net_amount - COALESCE(sf.paid_amount, 0) > 0 THEN sf.net_amount - COALESCE(sf.paid_amount, 0) ELSE 0 END AS balance,
                COALESCE(NULLIF(ft.currency_code, ''), 'UNKNOWN') AS currency,
                sf.status AS status, COALESCE(s.student_number, '') AS reference
                FROM student_fees sf JOIN students s ON s.id = sf.student_id AND s.org_id = sf.org_id
                LEFT JOIN persons p ON p.id = s.person_id
                LEFT JOIN fee_templates ft ON ft.id = sf.fee_template_id AND ft.org_id = sf.org_id
                WHERE sf.org_id = $1 AND sf.status NOT IN ('cancelled', 'refunded')
                    AND sf.net_amount > COALESCE(sf.paid_amount, 0)
                    AND sf.due_date < CAST(CURRENT_TIMESTAMP AT TIME ZONE $4 AS DATE)
                    AND ($2 IS NULL OR sf.due_date >= $2) AND ($3 IS NULL OR sf.due_date <= $3)
                ORDER BY sf.due_date ASC, s.student_number ASC LIMIT 5000"#
            }
            ("finance.aged_receivables", true) => {
                r#"WITH organization_clock AS (
                    SELECT DATE('now') AS as_of_date
                ), open_fees AS (
                    SELECT sf.student_id, s.student_number,
                        COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), s.student_number, '') AS label,
                        sf.due_date,
                        sf.net_amount - COALESCE(sf.paid_amount, 0) AS balance,
                        COALESCE(NULLIF(ft.currency_code, ''), 'UNKNOWN') AS currency,
                        CASE
                            WHEN sf.due_date >= organization_clock.as_of_date THEN 'current'
                            WHEN sf.due_date >= DATE(organization_clock.as_of_date, '-30 days') THEN '1-30 days'
                            WHEN sf.due_date >= DATE(organization_clock.as_of_date, '-60 days') THEN '31-60 days'
                            WHEN sf.due_date >= DATE(organization_clock.as_of_date, '-90 days') THEN '61-90 days'
                            ELSE '90+ days'
                        END AS bucket
                    FROM student_fees sf
                    CROSS JOIN organization_clock
                    JOIN students s ON s.id = sf.student_id AND s.org_id = sf.org_id
                    LEFT JOIN persons p ON p.id = s.person_id
                    LEFT JOIN fee_templates ft ON ft.id = sf.fee_template_id AND ft.org_id = sf.org_id
                    WHERE sf.org_id = $1
                        AND sf.status NOT IN ('cancelled', 'refunded')
                        AND sf.net_amount > COALESCE(sf.paid_amount, 0)
                        AND ($2 IS NULL OR sf.due_date >= $2)
                        AND ($3 IS NULL OR sf.due_date <= $3)
                )
                SELECT CAST(student_id AS text) || ':' || currency || ':' || bucket AS record_id,
                    label, CAST(MIN(due_date) AS text) AS entry_date, bucket AS category,
                    CAST(NULL AS DECIMAL) AS debit, CAST(NULL AS DECIMAL) AS credit,
                    SUM(balance) AS balance, currency, 'open' AS status,
                    student_number AS reference
                FROM open_fees
                GROUP BY student_id, student_number, label, currency, bucket
                ORDER BY student_number, currency, bucket LIMIT 5000"#
            }
            ("finance.aged_receivables", false) => {
                r#"WITH organization_clock AS (
                    SELECT CAST(CURRENT_TIMESTAMP AT TIME ZONE $4 AS DATE) AS as_of_date
                ), open_fees AS (
                    SELECT sf.student_id, s.student_number,
                        COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), s.student_number, '') AS label,
                        sf.due_date,
                        sf.net_amount - COALESCE(sf.paid_amount, 0) AS balance,
                        COALESCE(NULLIF(ft.currency_code, ''), 'UNKNOWN') AS currency,
                        CASE
                            WHEN sf.due_date >= organization_clock.as_of_date THEN 'current'
                            WHEN sf.due_date >= organization_clock.as_of_date - 30 THEN '1-30 days'
                            WHEN sf.due_date >= organization_clock.as_of_date - 60 THEN '31-60 days'
                            WHEN sf.due_date >= organization_clock.as_of_date - 90 THEN '61-90 days'
                            ELSE '90+ days'
                        END AS bucket
                    FROM student_fees sf
                    CROSS JOIN organization_clock
                    JOIN students s ON s.id = sf.student_id AND s.org_id = sf.org_id
                    LEFT JOIN persons p ON p.id = s.person_id
                    LEFT JOIN fee_templates ft ON ft.id = sf.fee_template_id AND ft.org_id = sf.org_id
                    WHERE sf.org_id = $1
                        AND sf.status NOT IN ('cancelled', 'refunded')
                        AND sf.net_amount > COALESCE(sf.paid_amount, 0)
                        AND ($2 IS NULL OR sf.due_date >= $2)
                        AND ($3 IS NULL OR sf.due_date <= $3)
                )
                SELECT CAST(student_id AS text) || ':' || currency || ':' || bucket AS record_id,
                    label, CAST(MIN(due_date) AS text) AS entry_date, bucket AS category,
                    CAST(NULL AS DECIMAL) AS debit, CAST(NULL AS DECIMAL) AS credit,
                    SUM(balance) AS balance, currency, 'open' AS status,
                    student_number AS reference
                FROM open_fees
                GROUP BY student_id, student_number, label, currency, bucket
                ORDER BY student_number, currency, bucket LIMIT 5000"#
            }
            ("finance.installments", true) => {
                r#"SELECT CAST(sf.id AS text) AS record_id,
                COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), s.student_number, '') AS label,
                CAST(sf.due_date AS text) AS entry_date, COALESCE(ft.name, '') AS category,
                CAST(NULL AS DECIMAL) AS debit, CAST(NULL AS DECIMAL) AS credit,
                CASE WHEN sf.net_amount - COALESCE(sf.paid_amount, 0) > 0 THEN sf.net_amount - COALESCE(sf.paid_amount, 0) ELSE 0 END AS balance,
                COALESCE(NULLIF(ft.currency_code, ''), 'UNKNOWN') AS currency,
                sf.status AS status, COALESCE(s.student_number, '') AS reference
                FROM student_fees sf JOIN students s ON s.id = sf.student_id AND s.org_id = sf.org_id
                LEFT JOIN persons p ON p.id = s.person_id
                LEFT JOIN fee_templates ft ON ft.id = sf.fee_template_id AND ft.org_id = sf.org_id
                WHERE sf.org_id = $1 AND sf.installment_number IS NOT NULL
                    AND sf.status NOT IN ('cancelled', 'refunded')
                    AND sf.net_amount > COALESCE(sf.paid_amount, 0)
                    AND sf.due_date >= DATE('now')
                    AND ($2 IS NULL OR sf.due_date >= $2) AND ($3 IS NULL OR sf.due_date <= $3)
                ORDER BY sf.due_date ASC, s.student_number ASC LIMIT 5000"#
            }
            ("finance.installments", false) => {
                r#"SELECT CAST(sf.id AS text) AS record_id,
                COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), s.student_number, '') AS label,
                CAST(sf.due_date AS text) AS entry_date, COALESCE(ft.name, '') AS category,
                CAST(NULL AS DECIMAL) AS debit, CAST(NULL AS DECIMAL) AS credit,
                CASE WHEN sf.net_amount - COALESCE(sf.paid_amount, 0) > 0 THEN sf.net_amount - COALESCE(sf.paid_amount, 0) ELSE 0 END AS balance,
                COALESCE(NULLIF(ft.currency_code, ''), 'UNKNOWN') AS currency,
                sf.status AS status, COALESCE(s.student_number, '') AS reference
                FROM student_fees sf JOIN students s ON s.id = sf.student_id AND s.org_id = sf.org_id
                LEFT JOIN persons p ON p.id = s.person_id
                LEFT JOIN fee_templates ft ON ft.id = sf.fee_template_id AND ft.org_id = sf.org_id
                WHERE sf.org_id = $1 AND sf.installment_number IS NOT NULL
                    AND sf.status NOT IN ('cancelled', 'refunded')
                    AND sf.net_amount > COALESCE(sf.paid_amount, 0)
                    AND sf.due_date >= CAST(CURRENT_TIMESTAMP AT TIME ZONE $4 AS DATE)
                    AND ($2 IS NULL OR sf.due_date >= $2) AND ($3 IS NULL OR sf.due_date <= $3)
                ORDER BY sf.due_date ASC, s.student_number ASC LIMIT 5000"#
            }
            ("finance.cash_collection", true) => {
                r#"WITH cash_movements AS (
                    SELECT DATE(p.paid_at) AS movement_date,
                        p.method AS movement_type,
                        COALESCE(NULLIF(p.currency_code, ''), 'UNKNOWN') AS currency,
                        COUNT(*) AS transaction_count,
                        SUM(p.amount) AS amount
                    FROM payments p
                    WHERE p.org_id = $1
                        AND ($2 IS NULL OR DATE(p.paid_at) >= $2)
                        AND ($3 IS NULL OR DATE(p.paid_at) <= $3)
                    GROUP BY DATE(p.paid_at), p.method, COALESCE(NULLIF(p.currency_code, ''), 'UNKNOWN')
                    UNION ALL
                    SELECT j.accounting_date AS movement_date,
                        (CASE WHEN j.source_type = 'receipt_correction' THEN 'correction/' ELSE 'refund/' END) || p.method AS movement_type,
                        COALESCE(NULLIF(p.currency_code, ''), 'UNKNOWN') AS currency,
                        COUNT(*) AS transaction_count,
                        -SUM(j.amount) AS amount
                    FROM journal_entries j
                    JOIN payments p ON p.org_id = j.org_id AND (
                        (j.source_type = 'student_fee_refund' AND p.id = j.source_id)
                        OR (j.source_type = 'receipt_correction' AND p.journal_entry_id = j.source_id)
                    )
                    WHERE j.org_id = $1 AND j.source_type IN ('student_fee_refund', 'receipt_correction')
                        AND COALESCE(j.status, 'posted') = 'posted'
                        AND COALESCE(j.is_reversed, FALSE) = FALSE
                        AND ($2 IS NULL OR j.accounting_date >= $2)
                        AND ($3 IS NULL OR j.accounting_date <= $3)
                    GROUP BY j.accounting_date, j.source_type, p.method, COALESCE(NULLIF(p.currency_code, ''), 'UNKNOWN')
                )
                SELECT CAST(movement_date AS text) || ':' || movement_type || ':' || currency AS record_id,
                    CAST(movement_date AS text) AS label, CAST(movement_date AS text) AS entry_date,
                    movement_type AS category, SUM(amount) AS debit, CAST(NULL AS DECIMAL) AS credit,
                    CAST(NULL AS DECIMAL) AS balance, currency, 'received' AS status,
                    CAST(SUM(transaction_count) AS text) || ' transactions' AS reference
                FROM cash_movements
                GROUP BY movement_date, movement_type, currency
                ORDER BY movement_date DESC, movement_type, currency LIMIT 5000"#
            }
            ("finance.cash_collection", false) => {
                r#"WITH cash_movements AS (
                    SELECT CAST(p.paid_at AT TIME ZONE $4 AS DATE) AS movement_date,
                        p.method AS movement_type,
                        COALESCE(NULLIF(p.currency_code, ''), 'UNKNOWN') AS currency,
                        COUNT(*) AS transaction_count,
                        SUM(p.amount) AS amount
                    FROM payments p
                    WHERE p.org_id = $1
                        AND ($2 IS NULL OR CAST(p.paid_at AT TIME ZONE $4 AS DATE) >= $2)
                        AND ($3 IS NULL OR CAST(p.paid_at AT TIME ZONE $4 AS DATE) <= $3)
                    GROUP BY CAST(p.paid_at AT TIME ZONE $4 AS DATE), p.method, COALESCE(NULLIF(p.currency_code, ''), 'UNKNOWN')
                    UNION ALL
                    SELECT j.accounting_date AS movement_date,
                        (CASE WHEN j.source_type = 'receipt_correction' THEN 'correction/' ELSE 'refund/' END) || p.method AS movement_type,
                        COALESCE(NULLIF(p.currency_code, ''), 'UNKNOWN') AS currency,
                        COUNT(*) AS transaction_count,
                        -SUM(j.amount) AS amount
                    FROM journal_entries j
                    JOIN payments p ON p.org_id = j.org_id AND (
                        (j.source_type = 'student_fee_refund' AND p.id = j.source_id)
                        OR (j.source_type = 'receipt_correction' AND p.journal_entry_id = j.source_id)
                    )
                    WHERE j.org_id = $1 AND j.source_type IN ('student_fee_refund', 'receipt_correction')
                        AND COALESCE(j.status, 'posted') = 'posted'
                        AND COALESCE(j.is_reversed, FALSE) = FALSE
                        AND ($2 IS NULL OR j.accounting_date >= $2)
                        AND ($3 IS NULL OR j.accounting_date <= $3)
                    GROUP BY j.accounting_date, j.source_type, p.method, COALESCE(NULLIF(p.currency_code, ''), 'UNKNOWN')
                )
                SELECT CAST(movement_date AS text) || ':' || movement_type || ':' || currency AS record_id,
                    CAST(movement_date AS text) AS label, CAST(movement_date AS text) AS entry_date,
                    movement_type AS category, SUM(amount) AS debit, CAST(NULL AS DECIMAL) AS credit,
                    CAST(NULL AS DECIMAL) AS balance, currency, 'received' AS status,
                    CAST(SUM(transaction_count) AS text) || ' transactions' AS reference
                FROM cash_movements
                GROUP BY movement_date, movement_type, currency
                ORDER BY movement_date DESC, movement_type, currency LIMIT 5000"#
            }
            ("finance.trial_balance", _) => {
                r#"SELECT CAST(a.id AS text) AS record_id,
                a.code || ' — ' || COALESCE(a.name_ar, a.name) AS label, '' AS entry_date,
                a.account_type AS category,
                COALESCE((SELECT SUM(ab.base_opening_debit) FROM account_balances ab WHERE ab.org_id = a.org_id AND ab.account_id = a.id), 0)
                  + COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) ELSE 0 END), 0) AS debit,
                COALESCE((SELECT SUM(ab.base_opening_credit) FROM account_balances ab WHERE ab.org_id = a.org_id AND ab.account_id = a.id), 0)
                  + COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) ELSE 0 END), 0) AS credit,
                CAST(NULL AS DECIMAL) AS balance, COALESCE(a.currency_code, 'BASE') AS currency,
                'posted' AS status, a.code AS reference
                FROM accounts a LEFT JOIN journal_entry_lines l ON l.account_id = a.id
                LEFT JOIN journal_entries j ON j.id = l.journal_entry_id AND j.org_id = a.org_id
                    AND COALESCE(j.status, 'posted') IN ('posted', 'reconciled', 'reversed')
                    AND ($2 IS NULL OR j.accounting_date >= $2) AND ($3 IS NULL OR j.accounting_date <= $3)
                WHERE a.org_id = $1 AND a.is_active = TRUE
                GROUP BY a.id, a.org_id, a.code, a.name, a.name_ar, a.account_type, a.currency_code
                ORDER BY a.code LIMIT 5000"#
            }
            ("finance.income_statement" | "finance.balance_sheet" | "finance.expenses", _) => {
                r#"SELECT CAST(a.id AS text) AS record_id,
                a.code || ' — ' || COALESCE(a.name_ar, a.name) AS label, '' AS entry_date,
                a.account_type AS category,
                (CASE WHEN $2 = 'balance' THEN COALESCE((SELECT SUM(ab.base_opening_debit) FROM account_balances ab WHERE ab.org_id = a.org_id AND ab.account_id = a.id), 0) ELSE 0 END)
                  + COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) ELSE 0 END), 0) AS debit,
                (CASE WHEN $2 = 'balance' THEN COALESCE((SELECT SUM(ab.base_opening_credit) FROM account_balances ab WHERE ab.org_id = a.org_id AND ab.account_id = a.id), 0) ELSE 0 END)
                  + COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) ELSE 0 END), 0) AS credit,
                CASE WHEN LOWER(a.account_type) IN ('expense', 'asset')
                    THEN ((CASE WHEN $2 = 'balance' THEN COALESCE((SELECT SUM(ab.base_opening_debit - ab.base_opening_credit) FROM account_balances ab WHERE ab.org_id = a.org_id AND ab.account_id = a.id), 0) ELSE 0 END)
                          + COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) - COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) ELSE 0 END), 0))
                    ELSE ((CASE WHEN $2 = 'balance' THEN COALESCE((SELECT SUM(ab.base_opening_credit - ab.base_opening_debit) FROM account_balances ab WHERE ab.org_id = a.org_id AND ab.account_id = a.id), 0) ELSE 0 END)
                          + COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) - COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) ELSE 0 END), 0)) END AS balance,
                COALESCE(a.currency_code, 'BASE') AS currency, 'posted' AS status, a.code AS reference
                FROM accounts a
                LEFT JOIN journal_entry_lines l ON l.account_id = a.id
                LEFT JOIN journal_entries j ON j.id = l.journal_entry_id AND j.org_id = a.org_id
                    AND COALESCE(j.status, 'posted') IN ('posted', 'reconciled', 'reversed')
                    AND (( $2 = 'balance' AND ($4 IS NULL OR j.accounting_date <= $4)) OR
                         ($2 <> 'balance' AND ($3 IS NULL OR j.accounting_date >= $3) AND ($4 IS NULL OR j.accounting_date <= $4)))
                WHERE a.org_id = $1 AND a.is_active = TRUE AND (
                    ($2 = 'income' AND LOWER(a.account_type) IN ('income', 'revenue', 'expense')) OR
                    ($2 = 'expense' AND LOWER(a.account_type) = 'expense') OR
                    ($2 = 'balance' AND LOWER(a.account_type) IN ('asset', 'liability', 'equity')))
                GROUP BY a.id, a.org_id, a.code, a.name, a.name_ar, a.account_type, a.currency_code
                HAVING
                    (CASE WHEN $2 = 'balance' THEN COALESCE((SELECT SUM(ab.base_opening_debit + ab.base_opening_credit) FROM account_balances ab WHERE ab.org_id = a.org_id AND ab.account_id = a.id), 0) ELSE 0 END)
                    + COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) + COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) ELSE 0 END), 0) <> 0
                ORDER BY a.account_type, a.code LIMIT 5000"#
            }
            ("finance.vat_summary", _) => {
                r#"SELECT CAST(a.id AS text) AS record_id,
                a.code || ' — ' || COALESCE(a.name_ar, a.name) AS label, '' AS entry_date,
                CASE WHEN LOWER(a.account_type) = 'liability' THEN 'vat_output' ELSE 'vat_input' END AS category,
                COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) ELSE 0 END), 0) AS debit,
                COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) ELSE 0 END), 0) AS credit,
                CASE WHEN LOWER(a.account_type) = 'liability'
                    THEN COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) - COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) ELSE 0 END), 0)
                    ELSE COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) - COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) ELSE 0 END), 0) END AS balance,
                COALESCE(a.currency_code, 'BASE') AS currency, 'posted' AS status, a.code AS reference
                FROM accounts a
                LEFT JOIN journal_entry_lines l ON l.account_id = a.id
                LEFT JOIN journal_entries j ON j.id = l.journal_entry_id AND j.org_id = a.org_id
                    AND COALESCE(j.status, 'posted') IN ('posted', 'reconciled', 'reversed')
                    AND ($2 IS NULL OR j.accounting_date >= $2) AND ($3 IS NULL OR j.accounting_date <= $3)
                WHERE a.org_id = $1 AND a.is_active = TRUE
                    AND (a.code IN ('210501', '210506', '210401', '110401', '110501', '1108') OR a.sub_type IN ('vat_output', 'vat_input'))
                GROUP BY a.id, a.code, a.name, a.name_ar, a.account_type, a.currency_code
                ORDER BY a.code LIMIT 500"#
            }
            ("finance.cost_center_summary", _) => {
                r#"SELECT CAST(cc.id AS text) AS record_id,
                cc.code || ' — ' || COALESCE(cc.name_ar, cc.name) AS label, '' AS entry_date,
                cc.center_type AS category,
                COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) ELSE 0 END), 0) AS debit,
                COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) ELSE 0 END), 0) AS credit,
                COALESCE(SUM(CASE WHEN j.id IS NOT NULL THEN COALESCE(NULLIF(l.base_debit_amount, 0), l.debit_amount) - COALESCE(NULLIF(l.base_credit_amount, 0), l.credit_amount) ELSE 0 END), 0) AS balance,
                'BASE' AS currency,
                CASE WHEN cc.is_active THEN 'active' ELSE 'inactive' END AS status,
                cc.code AS reference
                FROM cost_centers cc
                LEFT JOIN journal_entry_lines l ON l.cost_center_id = cc.id
                LEFT JOIN journal_entries j ON j.id = l.journal_entry_id AND j.org_id = cc.org_id
                    AND COALESCE(j.status, 'posted') IN ('posted', 'reconciled', 'reversed')
                    AND ($2 IS NULL OR j.accounting_date >= $2) AND ($3 IS NULL OR j.accounting_date <= $3)
                WHERE cc.org_id = $1
                GROUP BY cc.id, cc.code, cc.name, cc.name_ar, cc.center_type, cc.is_active
                ORDER BY cc.code LIMIT 1000"#
            }
            ("finance.general_ledger" | "finance.journal_entries", _) => {
                r#"SELECT CAST(j.id AS text) AS record_id,
                a.code || ' — ' || COALESCE(NULLIF(TRIM(a.name_ar), ''), a.name) AS label,
                CAST(j.accounting_date AS text) AS entry_date,
                COALESCE(NULLIF(TRIM(j.description_ar), ''), j.description) AS category,
                l.debit_amount AS debit, l.credit_amount AS credit, CAST(NULL AS DECIMAL) AS balance,
                j.currency_code AS currency,
                CASE WHEN COALESCE(j.is_reversed, FALSE) THEN 'reversed' ELSE COALESCE(j.status, 'posted') END AS status,
                j.reference_number AS reference
                FROM journal_entries j JOIN journal_entry_lines l ON l.journal_entry_id = j.id
                JOIN accounts a ON a.id = l.account_id AND a.org_id = j.org_id
                WHERE j.org_id = $1 AND ($4 = 'journal' OR
                    COALESCE(j.status, 'posted') IN ('posted', 'reconciled', 'reversed'))
                    AND ($2 IS NULL OR j.accounting_date >= $2) AND ($3 IS NULL OR j.accounting_date <= $3)
                ORDER BY j.accounting_date DESC, j.reference_number, l.id LIMIT 5000"#
            }
            _ => {
                return Err(DomainError::Validation(format!(
                    "Unsupported finance report provider: {}",
                    self.key
                )));
            }
        };

        let date_range = parameters
            .get("date_range")
            .and_then(ParamValue::as_date_range);
        let date_from = date_range.map(|(from, _)| from.to_owned());
        let date_to = date_range.map(|(_, to)| to.to_owned());
        for value in date_from.iter().chain(date_to.iter()) {
            chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| {
                DomainError::Validation("Finance report date_range must use YYYY-MM-DD".into())
            })?;
        }
        if date_from
            .as_ref()
            .zip(date_to.as_ref())
            .is_some_and(|(from, to)| from > to)
        {
            return Err(DomainError::Validation(
                "Finance report date_range start must not be after its end".into(),
            ));
        }
        let mut values = if matches!(
            self.key,
            "finance.income_statement" | "finance.balance_sheet" | "finance.expenses"
        ) {
            let category = match self.key {
                "finance.income_statement" => "income",
                "finance.expenses" => "expense",
                _ => "balance",
            };
            vec![org_id.into(), category.to_owned().into()]
        } else {
            vec![org_id.into()]
        };
        values.push(date_from.into());
        values.push(date_to.into());
        if !is_sqlite
            && matches!(
                self.key,
                "finance.cash_collection"
                    | "finance.aged_receivables"
                    | "finance.student_ar"
                    | "finance.installments"
            )
        {
            values.push(
                org_context
                    .timezone
                    .as_deref()
                    .filter(|timezone| !timezone.trim().is_empty())
                    .unwrap_or("UTC")
                    .to_owned()
                    .into(),
            );
        }
        if matches!(
            self.key,
            "finance.general_ledger" | "finance.journal_entries"
        ) {
            values.push(
                if self.key == "finance.journal_entries" {
                    "journal"
                } else {
                    "ledger"
                }
                .to_owned()
                .into(),
            );
        }
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                sql,
                values,
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Finance report query failed: {error}"))
            })?;
        let translate_finance_label = |raw: String| -> String {
            if !locale.is_rtl() {
                return raw;
            }
            match raw.trim().to_lowercase().as_str() {
                "posted" => "مرحّل".into(),
                "reconciled" => "مطابق".into(),
                "reversed" => "معكوس".into(),
                "draft" => "مسودة".into(),
                "received" => "مستلم".into(),
                "active" => "نشط".into(),
                "inactive" => "غير نشط".into(),
                "pending" => "معلق".into(),
                "partial" => "جزئي".into(),
                "paid" => "مدفوع".into(),
                "overdue" => "متأخر".into(),
                "asset" => "أصول".into(),
                "liability" => "التزامات".into(),
                "equity" => "حقوق ملكية".into(),
                "revenue" | "income" => "إيرادات".into(),
                "expense" => "مصروفات".into(),
                "vat_output" => "ضريبة مخرجات".into(),
                "vat_input" => "ضريبة مدخلات".into(),
                _ => raw,
            }
        };
        let mut data = Vec::with_capacity(rows.len());
        for (idx, row) in rows.iter().enumerate() {
            let decimal = |column: &str| -> Result<Option<f64>, DomainError> {
                let value = match row.try_get::<Option<rust_decimal::Decimal>>("", column) {
                    Ok(value) => value,
                    Err(error) if is_sqlite => row
                        .try_get::<Option<i64>>("", column)
                        .map(|value| value.map(rust_decimal::Decimal::from))
                        .map_err(|_| {
                            DomainError::Internal(format!(
                                "Invalid finance field {column}: {error}"
                            ))
                        })?,
                    Err(error) => {
                        return Err(DomainError::Internal(format!(
                            "Invalid finance field {column}: {error}"
                        )));
                    }
                };
                value
                    .map(|number| {
                        number.to_f64().ok_or_else(|| {
                            DomainError::Internal(format!("Finance field {column} is out of range"))
                        })
                    })
                    .transpose()
            };
            let text = |column: &str| -> Result<String, DomainError> {
                match row.try_get::<Option<String>>("", column) {
                    Ok(value) => Ok(value.unwrap_or_default()),
                    Err(_) => {
                        if let Ok(Some(uuid)) = row.try_get::<Option<Uuid>>("", column) {
                            return Ok(uuid.to_string());
                        }
                        match row.try_get::<Option<Vec<u8>>>("", column) {
                            Ok(Some(bytes)) => {
                                if let Ok(uuid) = Uuid::from_slice(&bytes) {
                                    Ok(uuid.to_string())
                                } else {
                                    Ok(String::from_utf8_lossy(&bytes).into_owned())
                                }
                            }
                            Ok(None) => Ok(String::new()),
                            Err(error) => Err(DomainError::Internal(format!(
                                "Invalid finance field {column}: {error}"
                            ))),
                        }
                    }
                }
            };
            let debit = decimal("debit")?;
            let credit = decimal("credit")?;
            let balance = match decimal("balance")? {
                Some(b) => Some(b),
                None if self.key == "finance.trial_balance" => {
                    Some(debit.unwrap_or(0.0) - credit.unwrap_or(0.0))
                }
                None => None,
            };
            data.push(serde_json::json!({
                "seq": idx + 1,
                "id": text("record_id")?,
                "label": text("label")?,
                "date": text("entry_date")?,
                "category": translate_finance_label(text("category")?),
                "debit": debit,
                "credit": credit,
                "balance": balance,
                "currency": text("currency")?,
                "status": translate_finance_label(text("status")?),
                "reference": text("reference")?,
            }));
        }
        let headers: Vec<(&str, &str, &str, ColumnDataType, &str, Option<ColumnAlign>)> =
            match self.key {
                "finance.trial_balance"
                | "finance.income_statement"
                | "finance.balance_sheet"
                | "finance.expenses"
                | "finance.vat_summary"
                | "finance.cost_center_summary" => vec![
                    (
                        "seq",
                        "#",
                        "#",
                        ColumnDataType::Sequence,
                        "6%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "label",
                        "Account",
                        "الحساب",
                        ColumnDataType::Text,
                        "34%",
                        None,
                    ),
                    (
                        "category",
                        "Type",
                        "النوع",
                        ColumnDataType::Text,
                        "14%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "debit",
                        "Debit",
                        "مدين",
                        ColumnDataType::Currency,
                        "13%",
                        Some(ColumnAlign::End),
                    ),
                    (
                        "credit",
                        "Credit",
                        "دائن",
                        ColumnDataType::Currency,
                        "13%",
                        Some(ColumnAlign::End),
                    ),
                    (
                        "balance",
                        "Balance",
                        "الرصيد",
                        ColumnDataType::Currency,
                        "13%",
                        Some(ColumnAlign::End),
                    ),
                    (
                        "currency",
                        "Currency",
                        "العملة",
                        ColumnDataType::Text,
                        "7%",
                        Some(ColumnAlign::Center),
                    ),
                ],
                "finance.general_ledger" | "finance.journal_entries" => vec![
                    (
                        "seq",
                        "#",
                        "#",
                        ColumnDataType::Sequence,
                        "5%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "date",
                        "Date",
                        "التاريخ",
                        ColumnDataType::Text,
                        "11%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "reference",
                        "Ref",
                        "المرجع",
                        ColumnDataType::Text,
                        "13%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "label",
                        "Account",
                        "الحساب",
                        ColumnDataType::Text,
                        "22%",
                        None,
                    ),
                    (
                        "category",
                        "Description",
                        "البيان",
                        ColumnDataType::Text,
                        "19%",
                        None,
                    ),
                    (
                        "debit",
                        "Debit",
                        "مدين",
                        ColumnDataType::Currency,
                        "10%",
                        Some(ColumnAlign::End),
                    ),
                    (
                        "credit",
                        "Credit",
                        "دائن",
                        ColumnDataType::Currency,
                        "10%",
                        Some(ColumnAlign::End),
                    ),
                    (
                        "currency",
                        "Curr",
                        "العملة",
                        ColumnDataType::Text,
                        "5%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "status",
                        "Status",
                        "الحالة",
                        ColumnDataType::Status,
                        "5%",
                        Some(ColumnAlign::Center),
                    ),
                ],
                "finance.cash_collection" => vec![
                    (
                        "seq",
                        "#",
                        "#",
                        ColumnDataType::Sequence,
                        "6%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "date",
                        "Date",
                        "التاريخ",
                        ColumnDataType::Text,
                        "18%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "category",
                        "Method",
                        "طريقة الدفع",
                        ColumnDataType::Text,
                        "22%",
                        None,
                    ),
                    (
                        "debit",
                        "Collected",
                        "المحصل",
                        ColumnDataType::Currency,
                        "20%",
                        Some(ColumnAlign::End),
                    ),
                    (
                        "currency",
                        "Currency",
                        "العملة",
                        ColumnDataType::Text,
                        "12%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "reference",
                        "Count",
                        "عدد العمليات",
                        ColumnDataType::Text,
                        "22%",
                        Some(ColumnAlign::Center),
                    ),
                ],
                _ => vec![
                    (
                        "seq",
                        "#",
                        "#",
                        ColumnDataType::Sequence,
                        "6%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "reference",
                        "Student #",
                        "الرقم",
                        ColumnDataType::Text,
                        "13%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "label",
                        "Student",
                        "الطالب",
                        ColumnDataType::Text,
                        "23%",
                        None,
                    ),
                    (
                        "category",
                        "Fee",
                        "الرسوم",
                        ColumnDataType::Text,
                        "20%",
                        None,
                    ),
                    (
                        "date",
                        "Due Date",
                        "الاستحقاق",
                        ColumnDataType::Text,
                        "12%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "balance",
                        "Balance",
                        "المتبقي",
                        ColumnDataType::Currency,
                        "12%",
                        Some(ColumnAlign::End),
                    ),
                    (
                        "currency",
                        "Curr",
                        "العملة",
                        ColumnDataType::Text,
                        "6%",
                        Some(ColumnAlign::Center),
                    ),
                    (
                        "status",
                        "Status",
                        "الحالة",
                        ColumnDataType::Status,
                        "8%",
                        Some(ColumnAlign::Center),
                    ),
                ],
            };
        let columns = headers
            .iter()
            .map(
                |(key, header, header_ar, data_type, width, align)| ColumnDef {
                    key: (*key).into(),
                    header: (*header).into(),
                    header_ar: (*header_ar).into(),
                    data_type: data_type.clone(),
                    width: Some((*width).into()),
                    align: align.clone(),
                    format: None,
                    visible: true,
                    total_type: None,
                },
            )
            .collect();
        let parameter_summary = report_row_limit_summary(data.len());
        Ok(ReportDataset {
            report_code: self.key.into(),
            report_name: self.key.replace('.', " "),
            report_name_ar: "تقرير مالي".into(),
            org: org_context.clone(),
            parameter_summary,
            columns,
            total_count: data.len() as u64,
            rows: data,
            groups: None,
            aggregations: None,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// FEE SUBLEDGER REPORT PROVIDER (finance.fee_collection)

/// Real data provider that queries the Orbis database for fee collection data.
pub struct FeeCollectionDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for FeeCollectionDataProvider {
    fn provider_key(&self) -> &str {
        "finance.fee_collection"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.finance.fee-collection-ledger"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        _parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use rust_decimal::prelude::ToPrimitive;
        use sea_orm::{ConnectionTrait, Statement};

        let order_by = student_sort_clause(&org_context.student_sort, "s");
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &format!(r#"SELECT
                    sf.net_amount as amount,
                    COALESCE(sf.paid_amount, 0) as paid_amount,
                    sf.status,
                    COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, s.student_number, '') as student_name,
                    COALESCE(ft.name, '') as fee_name,
                    COALESCE(NULLIF(ft.currency_code, ''), 'UNKNOWN') as currency
                FROM student_fees sf
                INNER JOIN students s ON sf.student_id = s.id AND s.org_id = sf.org_id
                LEFT JOIN persons p ON s.person_id = p.id
                LEFT JOIN fee_templates ft ON sf.fee_template_id = ft.id AND ft.org_id = sf.org_id
                WHERE sf.org_id = $1 AND sf.status NOT IN ('cancelled', 'refunded')
                ORDER BY {order_by} LIMIT 5000"#),
                vec![org_id.into()],
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Fee collection query failed: {error}"))
            })?;

        let mut data_rows = Vec::new();
        let mut totals_by_currency = std::collections::BTreeMap::<
            String,
            (rust_decimal::Decimal, rust_decimal::Decimal),
        >::new();
        let mut seq = 0u64;

        for row in &rows {
            seq += 1;
            let amount_decimal: rust_decimal::Decimal = row
                .try_get("", "amount")
                .map_err(|error| DomainError::Internal(format!("Invalid fee amount: {error}")))?;
            let paid_decimal: rust_decimal::Decimal = row
                .try_get("", "paid_amount")
                .map_err(|error| DomainError::Internal(format!("Invalid paid amount: {error}")))?;
            let student_name: String = row
                .try_get("", "student_name")
                .map_err(|error| DomainError::Internal(format!("Invalid student name: {error}")))?;
            let fee_name: String = row
                .try_get("", "fee_name")
                .map_err(|error| DomainError::Internal(format!("Invalid fee name: {error}")))?;
            let status: String = row
                .try_get("", "status")
                .map_err(|error| DomainError::Internal(format!("Invalid fee status: {error}")))?;
            let currency: String = row
                .try_get("", "currency")
                .map_err(|error| DomainError::Internal(format!("Invalid fee currency: {error}")))?;
            let amount = amount_decimal.to_f64().ok_or_else(|| {
                DomainError::Internal("Fee amount could not be represented".into())
            })?;
            let paid = paid_decimal.to_f64().ok_or_else(|| {
                DomainError::Internal("Paid amount could not be represented".into())
            })?;
            let balance = amount - paid;
            let (currency_amount, currency_paid) = totals_by_currency
                .entry(currency.clone())
                .or_insert((rust_decimal::Decimal::ZERO, rust_decimal::Decimal::ZERO));
            *currency_amount += amount_decimal;
            *currency_paid += paid_decimal;

            data_rows.push(serde_json::json!({
                "seq": seq,
                "student_name": student_name,
                "fee_name": fee_name,
                "amount": amount,
                "paid_amount": paid,
                "balance": balance,
                "currency": currency,
                "status": status,
            }));
        }

        let total_count = data_rows.len() as u64;
        let currency_subtotals = totals_by_currency
            .into_iter()
            .map(|(currency, (amount, paid))| {
                let to_number = |value: rust_decimal::Decimal| value.to_f64().unwrap_or_default();
                SubtotalRow {
                    group_value: currency.clone(),
                    values: serde_json::json!({
                        "currency": currency,
                        "amount": to_number(amount),
                        "paid_amount": to_number(paid),
                        "balance": to_number(amount - paid),
                    }),
                }
            })
            .collect::<Vec<_>>();

        Ok(ReportDataset {
            report_code: "finance.fee_collection".into(),
            report_name: "Fee Collection Report".into(),
            report_name_ar: "تقرير تحصيل الرسوم".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                ColumnDef {
                    key: "seq".into(),
                    header: "#".into(),
                    header_ar: "#".into(),
                    data_type: ColumnDataType::Sequence,
                    width: Some("5%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "student_name".into(),
                    header: "Student".into(),
                    header_ar: "الطالب".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("21%".into()),
                    align: None,
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "fee_name".into(),
                    header: "Fee".into(),
                    header_ar: "الرسم".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("18%".into()),
                    align: None,
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "amount".into(),
                    header: "Amount".into(),
                    header_ar: "المبلغ".into(),
                    data_type: ColumnDataType::Currency,
                    width: Some("13%".into()),
                    align: Some(ColumnAlign::End),
                    format: Some("number:2".into()),
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "paid_amount".into(),
                    header: "Paid".into(),
                    header_ar: "المدفوع".into(),
                    data_type: ColumnDataType::Currency,
                    width: Some("13%".into()),
                    align: Some(ColumnAlign::End),
                    format: Some("number:2".into()),
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "balance".into(),
                    header: "Balance".into(),
                    header_ar: "الرصيد".into(),
                    data_type: ColumnDataType::Currency,
                    width: Some("13%".into()),
                    align: Some(ColumnAlign::End),
                    format: Some("number:2".into()),
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "status".into(),
                    header: "Status".into(),
                    header_ar: "الحالة".into(),
                    data_type: ColumnDataType::Status,
                    width: Some("8%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "currency".into(),
                    header: "Currency".into(),
                    header_ar: "العملة".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("9%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
            ],
            rows: data_rows,
            groups: Some(vec![GroupDef {
                field: "currency".into(),
                label: "Currency".into(),
                label_ar: "العملة".into(),
                show_subtotals: true,
                page_break: false,
            }]),
            aggregations: if total_count > 0 {
                Some(Aggregations {
                    totals: serde_json::json!({
                        "seq": "",
                        "student_name": "Totals are separated by currency",
                        "fee_name": "",
                        "amount": "",
                        "paid_amount": "",
                        "balance": "",
                        "currency": "",
                        "status": "",
                    }),
                    subtotals: Some(currency_subtotals),
                })
            } else {
                None
            },
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// STUDENT LIST DATA PROVIDER
// ═══════════════════════════════════════════════════════════════

pub struct StudentListDataProvider {
    pub db: DatabaseConnection,
}

/// Reports only the admission states that the current data model actually
/// records: inactive draft student profiles and pending enrollment approvals.
pub struct AdmissionPipelineReportDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for AdmissionPipelineReportDataProvider {
    fn provider_key(&self) -> &str {
        "students.admission_pipeline"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.admission.new-applicants-pipeline"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let period_id = parse_uuid_param(parameters, "period_id")?;
        let section_id = parse_uuid_param(parameters, "class_id")?;
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"WITH latest_enrollments AS (
                       SELECT e.org_id, e.student_id, e.status, e.period_id, e.section_id,
                              ROW_NUMBER() OVER (
                                  PARTITION BY e.org_id, e.student_id
                                  ORDER BY CASE WHEN e.status = 'pending_approval' THEN 0 ELSE 1 END,
                                           e.enrolled_at DESC, e.id DESC
                              ) AS rn
                       FROM enrollments e
                       WHERE e.org_id = $1
                         AND e.status = 'pending_approval'
                         AND ($2 IS NULL OR e.period_id = $2)
                         AND ($3 IS NULL OR e.section_id = $3)
                   )
                   SELECT s.student_number,
                          COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, s.student_number, '') AS student_name,
                          SUBSTR(CAST(s.created_at AS TEXT), 1, 10) AS submitted_at,
                          COALESCE(e.status, 'draft') AS admission_status,
                          COALESCE(ap.name_ar, ap.name, '') AS period_name,
                          COALESCE(sec.name_ar, sec.name, '') AS section_name
                   FROM students s
                   LEFT JOIN persons p ON p.id = s.person_id
                   LEFT JOIN latest_enrollments e ON e.org_id = s.org_id AND e.student_id = s.id AND e.rn = 1
                   LEFT JOIN academic_periods ap ON ap.id = e.period_id AND ap.org_id = s.org_id
                   LEFT JOIN sections sec ON sec.id = e.section_id AND sec.org_id = s.org_id
                   WHERE s.org_id = $1 AND s.is_deleted = FALSE AND s.status = 'inactive'
                     AND (($2 IS NULL AND $3 IS NULL) OR e.period_id IS NOT NULL)
                   ORDER BY s.admitted_at DESC, s.student_number
                   LIMIT 5000"#,
                vec![org_id.into(), period_id.into(), section_id.into()],
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Admission pipeline report query failed: {error}"))
            })?;

        let data_rows = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                serde_json::json!({
                    "seq": index + 1,
                    "student_number": row.try_get::<String>("", "student_number").unwrap_or_default(),
                    "student_name": row.try_get::<String>("", "student_name").unwrap_or_default(),
                    "submitted_at": row.try_get::<String>("", "submitted_at").unwrap_or_default(),
                    "status": row.try_get::<String>("", "admission_status").unwrap_or_default(),
                    "period_name": row.try_get::<String>("", "period_name").unwrap_or_default(),
                    "section_name": row.try_get::<String>("", "section_name").unwrap_or_default(),
                })
            })
            .collect::<Vec<_>>();
        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: "rep.admission.new-applicants-pipeline".into(),
            report_name: "Draft Registrations & Pending Enrollment Approvals".into(),
            report_name_ar: "مسودات الطلاب والتسجيلات بانتظار الاعتماد".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "5%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "student_number",
                    "Student #",
                    "رقم الطالب",
                    ColumnDataType::Text,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "student_name",
                    "Student",
                    "الطالب",
                    ColumnDataType::Text,
                    "24%",
                    None,
                ),
                col_def(
                    "submitted_at",
                    "Registered at",
                    "تاريخ التسجيل",
                    ColumnDataType::Date,
                    "17%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "status",
                    "Status",
                    "الحالة",
                    ColumnDataType::Status,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "period_name",
                    "Academic period",
                    "الفترة الدراسية",
                    ColumnDataType::Text,
                    "13%",
                    None,
                ),
                col_def(
                    "section_name",
                    "Section",
                    "الشعبة",
                    ColumnDataType::Text,
                    "13%",
                    None,
                ),
            ],
            total_count,
            rows: data_rows,
            groups: None,
            aggregations: None,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

#[async_trait]
impl ReportDataProvider for StudentListDataProvider {
    fn provider_key(&self) -> &str {
        "students.student_list"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        matches!(
            report_code,
            "rep.admission.enrolled-students" | "rep.academic.class-roster"
        )
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let class_filter = parse_uuid_param(parameters, "class_id")?
            .or(parse_uuid_param(parameters, "section_id")?);
        let period_filter = parse_uuid_param(parameters, "period_id")?;
        let order_by = student_sort_clause(&org_context.student_sort, "s");
        let mut sql = format!(
            r#"SELECT
                    e.id, e.status,
                    COALESCE(s.student_number, '') as student_number,
                    COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, s.student_number, '') as student_name,
                    COALESCE(sec.name, '') as class_name
                FROM enrollments e
                LEFT JOIN students s ON e.student_id = s.id
                LEFT JOIN persons p ON s.person_id = p.id
                LEFT JOIN sections sec ON e.section_id = sec.id
                WHERE e.org_id = $1"#
        );
        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];
        if let Some(cid) = class_filter {
            values.push(cid.into());
            sql.push_str(&format!(" AND e.section_id = ${}", values.len()));
        }
        if let Some(pid) = period_filter {
            push_period_tree_filter(&mut sql, &mut values, "e.period_id", pid);
        }
        sql.push_str(&format!(" ORDER BY sec.name, {order_by} LIMIT 5000"));

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Student list query failed: {e}")))?;

        let mut data_rows = Vec::new();
        let mut seq = 0u64;

        for row in &rows {
            seq += 1;
            data_rows.push(serde_json::json!({
                "seq": seq,
                "student_number": row.try_get::<String>("", "student_number").unwrap_or_default(),
                "student_name": row.try_get::<String>("", "student_name").unwrap_or_default(),
                "class_name": row.try_get::<String>("", "class_name").unwrap_or_default(),
                "status": row.try_get::<String>("", "status").unwrap_or_default(),
            }));
        }

        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: "students.student_list".into(),
            report_name: "Student List".into(),
            report_name_ar: "قائمة الطلاب".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "6%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "student_number",
                    "Student #",
                    "الرقم الأكاديمي",
                    ColumnDataType::Text,
                    "18%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "student_name",
                    "Student Name",
                    "اسم الطالب",
                    ColumnDataType::Text,
                    "36%",
                    None,
                ),
                col_def(
                    "class_name",
                    "Class",
                    "الصف",
                    ColumnDataType::Text,
                    "24%",
                    None,
                ),
                col_def(
                    "status",
                    "Status",
                    "الحالة",
                    ColumnDataType::Status,
                    "16%",
                    Some(ColumnAlign::Center),
                ),
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

/// Reports only lifecycle facts that are explicitly persisted on enrollments.
/// Historical section changes and clearance approvals are not inferred here.
pub struct StudentLifecycleReportDataProvider {
    pub db: DatabaseConnection,
    pub key: &'static str,
}

#[async_trait]
impl ReportDataProvider for StudentLifecycleReportDataProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        match self.key {
            "students.transfer_log" => report_code == "rep.admission.transfers-log",
            "students.withdrawal_log" => report_code == "rep.admission.withdrawal-clearance-log",
            _ => false,
        }
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let period_id = parse_uuid_param(parameters, "period_id")?;
        let class_id = parse_uuid_param(parameters, "class_id")?
            .or(parse_uuid_param(parameters, "section_id")?);
        let is_transfer = self.key == "students.transfer_log";
        let (report_code, title, title_ar, date_expr, filter) = if is_transfer {
            (
                "rep.admission.transfers-log",
                "Recorded Student Transfer Enrollments",
                "سجل تسجيلات النقل المحفوظة",
                "e.enrolled_at",
                "e.enrollment_type = 'transfer'",
            )
        } else {
            (
                "rep.admission.withdrawal-clearance-log",
                "Student Withdrawal Register",
                "سجل انسحاب الطلاب",
                "COALESCE(e.withdrawn_at, e.updated_at)",
                "(e.status = 'withdrawn' OR e.withdrawn_at IS NOT NULL)",
            )
        };
        let mut sql = format!(
            r#"SELECT
                {date_expr} AS action_at,
                e.student_number,
                COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, e.student_number, '') AS student_name,
                COALESCE(sec.name, '') AS class_name,
                e.status,
                COALESCE(e.withdrawal_reason, '') AS reason
            FROM enrollments e
            INNER JOIN students s ON s.id = e.student_id AND s.org_id = e.org_id
            LEFT JOIN persons p ON p.id = s.person_id
            LEFT JOIN sections sec ON sec.id = e.section_id
            WHERE e.org_id = $1 AND {filter}"#
        );
        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];
        if let Some(period_id) = period_id {
            push_period_tree_filter(&mut sql, &mut values, "e.period_id", period_id);
        }
        if let Some(class_id) = class_id {
            values.push(class_id.into());
            sql.push_str(&format!(" AND e.section_id = ${}", values.len()));
        }
        sql.push_str(&format!(
            " ORDER BY {date_expr} DESC, e.student_number LIMIT 5000"
        ));

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Student lifecycle report failed: {e}")))?;

        let data_rows = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let mut data = serde_json::json!({
                    "seq": index + 1,
                    "date": date_str(row, "action_at"),
                    "student_number": row.try_get::<String>("", "student_number").unwrap_or_default(),
                    "student_name": row.try_get::<String>("", "student_name").unwrap_or_default(),
                    "class_name": row.try_get::<String>("", "class_name").unwrap_or_default(),
                    "status": row.try_get::<String>("", "status").unwrap_or_default(),
                });
                if !is_transfer {
                    data["reason"] = serde_json::json!(row.try_get::<String>("", "reason").unwrap_or_default());
                }
                data
            })
            .collect::<Vec<_>>();

        let mut columns = vec![
            col_def(
                "seq",
                "#",
                "#",
                ColumnDataType::Sequence,
                "6%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "date",
                "Date",
                "التاريخ",
                ColumnDataType::Date,
                "16%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "student_number",
                "Student #",
                "الرقم الأكاديمي",
                ColumnDataType::Text,
                "16%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "student_name",
                "Student",
                "اسم الطالب",
                ColumnDataType::Text,
                "30%",
                None,
            ),
            col_def(
                "class_name",
                "Section",
                "الشعبة",
                ColumnDataType::Text,
                "18%",
                None,
            ),
            col_def(
                "status",
                "Status",
                "الحالة",
                ColumnDataType::Status,
                "14%",
                Some(ColumnAlign::Center),
            ),
        ];
        if !is_transfer {
            columns.push(col_def(
                "reason",
                "Withdrawal reason",
                "سبب الانسحاب",
                ColumnDataType::Text,
                "24%",
                None,
            ));
        }

        Ok(ReportDataset {
            report_code: report_code.into(),
            report_name: title.into(),
            report_name_ar: title_ar.into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns,
            total_count: data_rows.len() as u64,
            rows: data_rows,
            groups: None,
            aggregations: None,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

pub struct ArchivedDocumentsReportDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for ArchivedDocumentsReportDataProvider {
    fn provider_key(&self) -> &str {
        "documents.archive"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.archive.documents-register"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let period_id = parse_uuid_param(parameters, "period_id")?;
        let mut sql = String::from(
            r#"SELECT id, name, category, asset_type, entity_type,
                      archived_at, archive_reason, is_legal_hold, created_at
               FROM documents
               WHERE org_id = $1 AND is_archived = TRUE AND deleted_at IS NULL"#,
        );
        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];
        if let Some(period_id) = period_id {
            values.push(period_id.into());
            sql.push_str(&format!(" AND period_id = ${}", values.len()));
        }
        sql.push_str(" ORDER BY archived_at DESC NULLS LAST, name ASC LIMIT 5000");

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Archived documents report failed: {e}")))?;

        let data_rows = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                serde_json::json!({
                    "seq": index + 1,
                    "name": row.try_get::<String>("", "name").unwrap_or_default(),
                    "category": row.try_get::<String>("", "category").unwrap_or_default(),
                    "asset_type": row.try_get::<String>("", "asset_type").unwrap_or_default(),
                    "entity_type": row.try_get::<Option<String>>("", "entity_type").ok().flatten().unwrap_or_default(),
                    "archived_at": date_str(row, "archived_at"),
                    "archive_reason": row.try_get::<Option<String>>("", "archive_reason").ok().flatten().unwrap_or_default(),
                    "is_legal_hold": row.try_get::<bool>("", "is_legal_hold").unwrap_or(false),
                    "created_at": date_str(row, "created_at"),
                })
            })
            .collect::<Vec<_>>();

        Ok(ReportDataset {
            report_code: "rep.archive.documents-register".into(),
            report_name: "Archived Documents Register".into(),
            report_name_ar: "سجل الوثائق المؤرشفة".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "5%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "name",
                    "Document",
                    "الوثيقة",
                    ColumnDataType::Text,
                    "25%",
                    None,
                ),
                col_def(
                    "category",
                    "Category",
                    "التصنيف",
                    ColumnDataType::Text,
                    "12%",
                    None,
                ),
                col_def(
                    "asset_type",
                    "Type",
                    "النوع",
                    ColumnDataType::Text,
                    "12%",
                    None,
                ),
                col_def(
                    "entity_type",
                    "Record type",
                    "نوع السجل",
                    ColumnDataType::Text,
                    "12%",
                    None,
                ),
                col_def(
                    "archived_at",
                    "Archived at",
                    "تاريخ الأرشفة",
                    ColumnDataType::Date,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "archive_reason",
                    "Reason",
                    "السبب",
                    ColumnDataType::Text,
                    "16%",
                    None,
                ),
                col_def(
                    "is_legal_hold",
                    "Legal hold",
                    "حجز قانوني",
                    ColumnDataType::Boolean,
                    "5%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "created_at",
                    "Created",
                    "تاريخ الإنشاء",
                    ColumnDataType::Date,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
            ],
            total_count: data_rows.len() as u64,
            rows: data_rows,
            groups: None,
            aggregations: None,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// TERM RESULT / STUDENT CERTIFICATE DATA PROVIDER
// ═══════════════════════════════════════════════════════════════

pub struct TermResultDataProvider {
    pub db: DatabaseConnection,
}

async fn resolve_academic_settings(
    db: &sea_orm::DatabaseConnection,
    org_id: Uuid,
) -> orbis_domain::entities::settings::AcademicSettings {
    use crate::models::organization;
    use sea_orm::EntityTrait;

    if let Ok(Some(org)) = organization::Entity::find_by_id(org_id).one(db).await {
        if let Some(academic_val) = org.settings.as_ref().and_then(|s| s.get("academic")) {
            if let Ok(parsed) = serde_json::from_value::<
                orbis_domain::entities::settings::AcademicSettings,
            >(academic_val.clone())
            {
                return parsed;
            }
        }
    }
    orbis_domain::entities::settings::AcademicSettings::default()
}

#[async_trait]
impl ReportDataProvider for TermResultDataProvider {
    fn provider_key(&self) -> &str {
        "academic.term_result"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        matches!(
            report_code,
            "rep.academic.student-grades-summary"
                | "rep.academic.student-term-report-card"
                | "rep.academic.honor-roll"
                | "rep.academic.remedial-list"
                | "rep.exam.result-master-sheet"
        )
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let academic_settings = resolve_academic_settings(&self.db, org_id).await;
        let policy = academic_settings.to_academic_policy(org_id);
        let pass_ratio = {
            use rust_decimal::prelude::ToPrimitive;
            let pct = policy.passing_threshold_percentage.to_f64().unwrap_or(50.0);
            if pct > 0.0 && pct <= 100.0 {
                pct / 100.0
            } else {
                0.5
            }
        };

        let student_filter = parse_uuid_param(parameters, "student_id")?;
        let period_filter = parse_uuid_param(parameters, "period_id")?;
        let class_filter = parse_uuid_param(parameters, "class_id")?
            .or(parse_uuid_param(parameters, "section_id")?);
        let is_general_mode = student_filter.is_none();
        let student_order = student_sort_clause(&org_context.student_sort, "st");

        let class_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(c.name_ar), ''), c.name, '') as class_name"
        } else {
            "COALESCE(c.name, '') as class_name"
        };
        let subject_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(s.name_ar), ''), s.name, '') as subject_name"
        } else {
            "COALESCE(s.name, '') as subject_name"
        };
        let period_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(ap.name_ar), ''), ap.name, '') as period_name"
        } else {
            "COALESCE(ap.name, '') as period_name"
        };

        let mut sql = format!(
            r#"SELECT
            g.id, g.score, COALESCE(g.max_score, 100) as max_score,
            COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, st.student_number, '') as student_name,
            {subject_name_expr},
            COALESCE(s.code, '') as subject_code,
            {class_name_expr},
            {period_name_expr}
        FROM grades g
        LEFT JOIN students st ON g.student_id = st.id
        LEFT JOIN persons p ON st.person_id = p.id
        LEFT JOIN section_subjects cs ON g.section_subject_id = cs.id
        LEFT JOIN subjects s ON cs.subject_id = s.id
        LEFT JOIN sections c ON cs.section_id = c.id
        LEFT JOIN academic_periods ap ON g.period_id = ap.id
        WHERE g.org_id = $1"#
        );

        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];

        if let Some(sid) = student_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND g.student_id = ${idx}"));
            values.push(sid.into());
        }
        if let Some(pid) = period_filter {
            push_period_tree_filter(
                &mut sql,
                &mut values,
                "COALESCE(g.period_id, cs.period_id)",
                pid,
            );
        }
        if let Some(cid) = class_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND cs.section_id = ${idx}"));
            values.push(cid.into());
        }

        sql.push_str(&format!(
            " ORDER BY c.name, {student_order}, COALESCE(s.sort_order, 2147483647) ASC, s.name ASC, s.code ASC LIMIT 5000"
        ));

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Term result query failed: {e}")))?;

        let mut data_rows = Vec::new();
        let mut seq = 0u64;
        let mut total_score = 0.0f64;
        let mut max_total = 0.0f64;

        for row in &rows {
            seq += 1;
            let score = decimal_to_f64(row, "score");
            let max = decimal_to_f64(row, "max_score");
            let max = if max > 0.0 { max } else { 100.0 };
            total_score += score;
            max_total += max;

            data_rows.push(serde_json::json!({
                "seq": seq,
                "student_name": row.try_get::<String>("", "student_name").unwrap_or_default(),
                "subject_name": row.try_get::<String>("", "subject_name").unwrap_or_default(),
                "subject_code": row.try_get::<String>("", "subject_code").unwrap_or_default(),
                "class_name": row.try_get::<String>("", "class_name").unwrap_or_default(),
                "period_name": row.try_get::<String>("", "period_name").unwrap_or_default(),
                "score": score,
                "max_score": max,
                "percentage": if max > 0.0 { (score / max) * 100.0 } else { 0.0 },
                "status": if score >= (max * pass_ratio) { "Pass" } else { "Fail" },
            }));
        }

        let total_count = data_rows.len() as u64;
        let mut columns = vec![col_def(
            "seq",
            "#",
            "#",
            ColumnDataType::Sequence,
            "5%",
            Some(ColumnAlign::Center),
        )];
        if is_general_mode {
            columns.push(col_def(
                "student_name",
                "Student",
                "الطالب",
                ColumnDataType::Text,
                "24%",
                None,
            ));
            columns.push(col_def(
                "class_name",
                "Class",
                "الصف",
                ColumnDataType::Text,
                "14%",
                None,
            ));
        }
        columns.push(col_def(
            "subject_name",
            "Subject",
            "المادة",
            ColumnDataType::Text,
            if is_general_mode { "22%" } else { "35%" },
            None,
        ));
        columns.push(ColumnDef {
            key: "score".into(),
            header: "Score".into(),
            header_ar: "الدرجة".into(),
            data_type: ColumnDataType::Decimal,
            width: Some(if is_general_mode { "12%" } else { "20%" }.into()),
            align: Some(ColumnAlign::End),
            format: Some("number:2".into()),
            visible: true,
            total_type: Some(AggregationType::Sum),
        });
        columns.push(ColumnDef {
            key: "max_score".into(),
            header: "Max".into(),
            header_ar: "العظمى".into(),
            data_type: ColumnDataType::Decimal,
            width: Some(if is_general_mode { "11%" } else { "20%" }.into()),
            align: Some(ColumnAlign::End),
            format: Some("number:2".into()),
            visible: true,
            total_type: Some(AggregationType::Sum),
        });
        columns.push(col_def(
            "status",
            "Result",
            "النتيجة",
            ColumnDataType::Status,
            if is_general_mode { "12%" } else { "20%" },
            Some(ColumnAlign::Center),
        ));

        Ok(ReportDataset {
            report_code: "academic.term_result".into(),
            report_name: "Term Student Certificate".into(),
            report_name_ar: "شهادة نتائج الفصل الدراسي".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns,
            rows: data_rows,
            groups: None,
            aggregations: if total_count > 0 {
                Some(Aggregations {
                    totals: serde_json::json!({
                        "seq": "",
                        "subject_name": "Total / المجموع",
                        "score": total_score,
                        "max_score": max_total,
                        "status": if total_score >= (max_total * pass_ratio) { "Pass" } else { "Fail" },
                    }),
                    subtotals: None,
                })
            } else {
                None
            },
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// EXAM OPERATIONS REPORT DATA PROVIDER
// ═══════════════════════════════════════════════════════════════

pub struct ExamOperationsReportDataProvider {
    pub db: DatabaseConnection,
    pub key: &'static str,
}

pub struct ExamEnvelopeFormDataProvider {
    pub db: DatabaseConnection,
    pub key: &'static str,
    pub report_code: &'static str,
    pub report_name: &'static str,
    pub report_name_ar: &'static str,
    pub opening_form: bool,
}

#[async_trait]
impl ReportDataProvider for ExamEnvelopeFormDataProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == self.report_code
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let arabic = locale.is_rtl();
        let schedule_id = parse_uuid_param(parameters, "exam_schedule_id")?
            .ok_or_else(|| DomainError::Validation("exam_schedule_id is required".into()))?;
        let session_id = parse_uuid_param(parameters, "exam_session_id")?;
        let session_expr = if arabic {
            "COALESCE(NULLIF(trim(xs.name_ar), ''), xs.name, '')"
        } else {
            "COALESCE(NULLIF(trim(xs.name), ''), xs.name_ar, '')"
        };
        let section_expr = if arabic {
            "COALESCE(NULLIF(trim(sec.name_ar), ''), sec.name, '')"
        } else {
            "COALESCE(NULLIF(trim(sec.name), ''), sec.name_ar, '')"
        };
        let subject_expr = if arabic {
            "COALESCE(NULLIF(trim(sub.name_ar), ''), sub.name, '')"
        } else {
            "COALESCE(NULLIF(trim(sub.name), ''), sub.name_ar, '')"
        };
        let sql = format!(
            "SELECT {session_expr} AS session_name, CAST(sch.exam_date AS TEXT) AS exam_date, \
                    CAST(sch.start_time AS TEXT) AS start_time, CAST(sch.end_time AS TEXT) AS end_time, \
                    {section_expr} AS section_name, {subject_expr} AS subject_name \
             FROM exam_schedules sch \
             INNER JOIN exam_sessions xs ON xs.id = sch.exam_session_id \
             LEFT JOIN section_subjects ss ON ss.id = sch.section_subject_id AND ss.org_id=xs.org_id \
             LEFT JOIN sections sec ON sec.id = COALESCE(sch.section_id,ss.section_id) AND sec.org_id=xs.org_id \
             LEFT JOIN subjects sub ON sub.id = COALESCE(sch.subject_id,ss.subject_id) AND sub.org_id=xs.org_id \
             WHERE xs.org_id = $1 AND sch.id = $2 AND (sch.org_id=$1 OR sch.org_id IS NULL) AND (xs.id=$3 OR $3 IS NULL)"
        );
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                vec![org_id.into(), schedule_id.into(), session_id.into()],
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Envelope form schedule query failed: {error}"))
            })?
            .ok_or_else(|| DomainError::NotFound("Exam schedule not found".into()))?;

        let session_name = row
            .try_get::<String>("", "session_name")
            .unwrap_or_default();
        let exam_date = row.try_get::<String>("", "exam_date").unwrap_or_default();
        let start_time = row.try_get::<String>("", "start_time").unwrap_or_default();
        let end_time = row.try_get::<String>("", "end_time").unwrap_or_default();
        let exam_time = format!(
            "{} - {}",
            start_time.get(..5).unwrap_or(&start_time),
            end_time.get(..5).unwrap_or(&end_time)
        );
        let section_name = row
            .try_get::<String>("", "section_name")
            .unwrap_or_default();
        let subject_name = row
            .try_get::<String>("", "subject_name")
            .unwrap_or_default();

        let mut data = serde_json::json!({
            "seq": 1,
            "session_name": session_name,
            "exam_date": exam_date,
            "exam_time": exam_time,
            "section_name": section_name,
            "subject_name": subject_name,
            "schedule": {
                "date": exam_date,
                "time": exam_time,
                "subject": subject_name,
                "section": section_name,
                "name": session_name,
            },
        });
        let extra_fields: &[(&str, &str, &str)] = if self.opening_form {
            &[
                ("envelope_code", "Envelope number", "رقم المظروف"),
                ("seal_number", "Incoming seal", "رقم الختم الوارد"),
                ("paper_count", "Paper count", "عدد الأوراق"),
                ("opened_at", "Opening time", "وقت الفتح"),
                ("opening_condition", "Envelope condition", "حالة المظروف"),
                ("responsible_person", "Responsible person", "المسؤول"),
                ("witness", "Witness", "الشاهد"),
                ("signatures", "Signatures", "التوقيعات"),
            ]
        } else {
            &[
                ("envelope_code", "Envelope number", "رقم المظروف"),
                (
                    "answer_book_count",
                    "Returned answer books",
                    "دفاتر الإجابة المسلمة",
                ),
                (
                    "missing_book_count",
                    "Missing / damaged",
                    "المفقود أو التالف",
                ),
                ("closing_seal_number", "Closing seal", "رقم ختم الإغلاق"),
                ("closed_at", "Closing time", "وقت الإغلاق"),
                ("chief", "Committee chief", "رئيس اللجنة"),
                ("witness", "Witness", "الشاهد"),
                ("signatures", "Signatures", "التوقيعات"),
            ]
        };
        let mut columns = vec![
            col_def(
                "seq",
                "#",
                "#",
                ColumnDataType::Sequence,
                "5%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "session_name",
                "Session",
                "الجلسة",
                ColumnDataType::Text,
                "18%",
                None,
            ),
            col_def(
                "exam_date",
                "Date",
                "التاريخ",
                ColumnDataType::Date,
                "12%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "exam_time",
                "Time",
                "الوقت",
                ColumnDataType::Text,
                "12%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "section_name",
                "Section",
                "الشعبة",
                ColumnDataType::Text,
                "15%",
                None,
            ),
            col_def(
                "subject_name",
                "Subject",
                "المادة",
                ColumnDataType::Text,
                "18%",
                None,
            ),
        ];
        for (key, label, label_ar) in extra_fields {
            data[*key] = serde_json::Value::String(String::new());
            columns.push(col_def(
                key,
                label,
                label_ar,
                ColumnDataType::Text,
                "15%",
                None,
            ));
        }
        Ok(ReportDataset {
            report_code: self.report_code.into(),
            report_name: self.report_name.into(),
            report_name_ar: self.report_name_ar.into(),
            org: org_context.clone(),
            parameter_summary: vec![],
            columns,
            rows: vec![data],
            groups: None,
            aggregations: None,
            total_count: 1,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

#[async_trait]
impl ReportDataProvider for ExamOperationsReportDataProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        match self.key {
            "exam.proctor_roster" => report_code == "rep.exam.proctor-roster",
            "exam.unattended_log" => report_code == "rep.exam.unattended-log",
            _ => false,
        }
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let exam_session_id =
            parse_uuid_param(parameters, "exam_session_id")?.ok_or_else(|| {
                DomainError::Validation("exam_session_id is required for this report".into())
            })?;
        let is_proctor_roster = self.key == "exam.proctor_roster";
        let (report_code, name, name_ar, sql) = if is_proctor_roster {
            (
                "rep.exam.proctor-roster",
                "Exam Proctors & Invigilators Duty Roster",
                "جدول توزيع المراقبين والمشرفين",
                r#"SELECT CAST(sch.exam_date AS TEXT) AS action_date,
                          CAST(sch.start_time AS TEXT) AS start_time,
                          CAST(sch.end_time AS TEXT) AS end_time,
                          COALESCE(r.name_ar, r.name, '') AS room_name,
                          COALESCE(sec.name_ar, sec.name, '') AS section_name,
                          COALESCE(sub.name_ar, sub.name, '') AS subject_name,
                          COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, e.employee_number, '') AS person_name,
                          e.employee_number AS person_number,
                          ep.is_chief
                   FROM exam_proctors ep
                   INNER JOIN exam_schedules sch ON sch.id = ep.exam_schedule_id
                   INNER JOIN exam_sessions xs ON xs.id = sch.exam_session_id
                   INNER JOIN rooms r ON r.id = ep.room_id AND r.org_id = xs.org_id
                   INNER JOIN employees e ON e.id = ep.teacher_id AND e.org_id = xs.org_id
                   LEFT JOIN persons p ON p.id = e.person_id AND (p.org_id=xs.org_id OR p.org_id IS NULL)
                   LEFT JOIN section_subjects ss ON ss.id = sch.section_subject_id AND ss.org_id=xs.org_id
                   LEFT JOIN sections sec ON sec.id = COALESCE(sch.section_id,ss.section_id) AND sec.org_id=xs.org_id
                   LEFT JOIN subjects sub ON sub.id = COALESCE(sch.subject_id,ss.subject_id) AND sub.org_id=xs.org_id
                   WHERE xs.org_id = $1 AND xs.id = $2 AND (sch.org_id=xs.org_id OR sch.org_id IS NULL)
                   /*exam-filters*/ ORDER BY sch.exam_date, sch.start_time, r.name, ep.is_chief DESC, person_name
                   "#,
            )
        } else {
            (
                "rep.exam.unattended-log",
                "Recorded Grade Absences for Scheduled Subjects",
                "سجل الغياب المرصود في درجات المواد المجدولة",
                r#"WITH ranked_absences AS (
                       SELECT SUBSTR(CAST(g.updated_at AS TEXT), 1, 10) AS action_date,
                              COALESCE(sec.name_ar, sec.name, '') AS section_name,
                              COALESCE(sub.name_ar, sub.name, '') AS subject_name,
                              COALESCE(s.student_number, '') AS person_number,
                              COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, s.student_number, '') AS person_name,
                              COALESCE(g.notes, '') AS notes,g.is_absent,
                              ROW_NUMBER() OVER (
                                  PARTITION BY g.student_id, sch.id
                                  ORDER BY g.updated_at DESC, g.id DESC
                              ) AS rn
                       FROM grades g
                       INNER JOIN students s ON s.id = g.student_id AND s.org_id = g.org_id
                       INNER JOIN exam_schedules sch ON sch.id=g.exam_schedule_id AND sch.exam_session_id=g.exam_session_id
                       INNER JOIN exam_sessions xs ON xs.id = sch.exam_session_id
                       LEFT JOIN persons p ON p.id = s.person_id
                       LEFT JOIN section_subjects ss ON ss.id = sch.section_subject_id AND ss.org_id=xs.org_id
                       LEFT JOIN sections sec ON sec.id = COALESCE(sch.section_id,ss.section_id) AND sec.org_id=xs.org_id
                       LEFT JOIN subjects sub ON sub.id = COALESCE(sch.subject_id,ss.subject_id) AND sub.org_id=xs.org_id
                       WHERE g.org_id = $1 AND xs.org_id = $1 AND xs.id = $2
                         AND (g.period_id = xs.period_id OR g.period_id IS NULL)
                       /*exam-filters*/
                   )
                   SELECT action_date, section_name, subject_name, person_number, person_name, notes
                   FROM ranked_absences
                   WHERE rn = 1 AND is_absent = TRUE ORDER BY action_date, section_name, subject_name, person_name
                   "#,
            )
        };
        let mut predicates = String::new();
        let mut args: Vec<sea_orm::Value> = vec![org_id.into(), exam_session_id.into()];
        for (key, column) in [
            ("exam_schedule_id", "sch.id"),
            ("section_id", "COALESCE(sch.section_id,ss.section_id)"),
            ("subject_id", "COALESCE(sch.subject_id,ss.subject_id)"),
            ("teacher_id", "ep.teacher_id"),
            ("room_id", "ep.room_id"),
        ] {
            if let Some(id) = parse_uuid_param(parameters, key)? {
                if key == "teacher_id" || key == "room_id" {
                    if !is_proctor_roster {
                        return Err(DomainError::Validation(format!(
                            "Unsupported filter: {key}"
                        )));
                    }
                }
                args.push(id.into());
                predicates.push_str(&format!(" AND {column}=${}", args.len()));
            }
        }
        if is_proctor_roster {
            if let Some(committee) = parse_uuid_param(parameters, "committee_id")? {
                args.push(committee.into());
                predicates.push_str(&format!(" AND EXISTS (SELECT 1 FROM exam_committees ec WHERE ec.id=${} AND ec.org_id=xs.org_id AND ec.exam_session_id=xs.id AND ec.room_id=ep.room_id)",args.len()));
            }
            if let Some(value) = parameters
                .get("date")
                .and_then(ParamValue::as_str)
                .filter(|s| !s.trim().is_empty())
            {
                let date = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
                    .map_err(|_| DomainError::Validation("Invalid exam date".into()))?;
                args.push(date.into());
                predicates.push_str(&format!(" AND sch.exam_date=${}", args.len()));
            }
        }
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                sql.replace("/*exam-filters*/", &predicates),
                args,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Exam operations report failed: {e}")))?;

        let data_rows = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let mut data = serde_json::json!({
                    "seq": index + 1,
                    "date": row.try_get::<String>("", "action_date").unwrap_or_default(),
                    "person_name": row.try_get::<String>("", "person_name").unwrap_or_default(),
                    "person_number": row.try_get::<String>("", "person_number").unwrap_or_default(),
                    "section": row.try_get::<String>("", "section_name").unwrap_or_default(),
                    "subject": row.try_get::<String>("", "subject_name").unwrap_or_default(),
                });
                if is_proctor_roster {
                    data["room"] = serde_json::json!(
                        row.try_get::<String>("", "room_name").unwrap_or_default()
                    );
                    data["start_time"] = serde_json::json!(
                        row.try_get::<String>("", "start_time").unwrap_or_default()
                    );
                    data["end_time"] = serde_json::json!(
                        row.try_get::<String>("", "end_time").unwrap_or_default()
                    );
                    data["is_chief"] = serde_json::json!(match (
                        _locale.is_rtl(),
                        row.try_get::<bool>("", "is_chief").unwrap_or(false)
                    ) {
                        (true, true) => "رئيس اللجنة",
                        (true, false) => "مراقب",
                        (false, true) => "Chief",
                        (false, false) => "Proctor",
                    });
                } else {
                    data["notes"] =
                        serde_json::json!(row.try_get::<String>("", "notes").unwrap_or_default());
                }
                data
            })
            .collect::<Vec<_>>();

        let mut columns = vec![
            col_def(
                "seq",
                "#",
                "#",
                ColumnDataType::Sequence,
                "5%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "date",
                "Date",
                "التاريخ",
                ColumnDataType::Date,
                "12%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "person_number",
                if is_proctor_roster {
                    "Staff #"
                } else {
                    "Student #"
                },
                "الرقم",
                ColumnDataType::Text,
                "13%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "person_name",
                if is_proctor_roster {
                    "Proctor"
                } else {
                    "Student"
                },
                "الاسم",
                ColumnDataType::Text,
                "24%",
                None,
            ),
            col_def(
                "section",
                "Section",
                "الشعبة",
                ColumnDataType::Text,
                "14%",
                None,
            ),
            col_def(
                "subject",
                "Subject",
                "المادة",
                ColumnDataType::Text,
                "14%",
                None,
            ),
        ];
        if is_proctor_roster {
            columns.extend([
                col_def("room", "Room", "القاعة", ColumnDataType::Text, "12%", None),
                col_def(
                    "start_time",
                    "From",
                    "من",
                    ColumnDataType::Text,
                    "8%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "end_time",
                    "To",
                    "إلى",
                    ColumnDataType::Text,
                    "8%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "is_chief",
                    "Chief",
                    "رئيس",
                    ColumnDataType::Text,
                    "8%",
                    Some(ColumnAlign::Center),
                ),
            ]);
        } else {
            columns.push(col_def(
                "notes",
                "Notes",
                "ملاحظات",
                ColumnDataType::Text,
                "20%",
                None,
            ));
        }

        Ok(ReportDataset {
            report_code: report_code.into(),
            report_name: name.into(),
            report_name_ar: name_ar.into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns,
            total_count: data_rows.len() as u64,
            rows: data_rows,
            groups: None,
            aggregations: None,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// EXAM SEATING PLAN DATA PROVIDER

pub struct ExamSeatingPlanDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for ExamSeatingPlanDataProvider {
    fn provider_key(&self) -> &str {
        "exam.seating_plan"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        matches!(
            report_code,
            "rep.exam.seating-distribution"
                | "rep.exam.hall-door-roster"
                | "rep.exam.seating-numbers"
                | "rep.exam.student-exam-card"
        )
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let arabic = matches!(locale, ReportLocale::Ar);
        let exam_session_id =
            parse_uuid_param(parameters, "exam_session_id")?.ok_or_else(|| {
                DomainError::Validation(
                    "exam_session_id is required for exam seating reports".into(),
                )
            })?;

        let student_name_expr = if arabic {
            "COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, st.student_number, '')"
        } else {
            "COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), p.display_name, st.student_number, '')"
        };
        let room_name_expr = if arabic {
            "COALESCE(NULLIF(trim(r.name_ar), ''), NULLIF(trim(r.name), ''), NULLIF(trim(ec.name_ar), ''), ec.name, '')"
        } else {
            "COALESCE(NULLIF(trim(r.name), ''), NULLIF(trim(r.name_ar), ''), NULLIF(trim(ec.name), ''), ec.name_ar, '')"
        };
        let session_name_expr = if arabic {
            "COALESCE(NULLIF(trim(es.name_ar), ''), es.name, '')"
        } else {
            "COALESCE(NULLIF(trim(es.name), ''), es.name_ar, '')"
        };
        let section_name_expr = if arabic {
            "COALESCE(NULLIF(trim(sec.name_ar), ''), sec.name, '')"
        } else {
            "COALESCE(NULLIF(trim(sec.name), ''), sec.name_ar, '')"
        };
        let academic_year_expr = if arabic {
            "COALESCE(NULLIF(trim(ay.name_ar), ''), NULLIF(trim(ay.name), ''), NULLIF(trim(ap.name_ar), ''), ap.name, '')"
        } else {
            "COALESCE(NULLIF(trim(ay.name), ''), NULLIF(trim(ay.name_ar), ''), NULLIF(trim(ap.name), ''), ap.name_ar, '')"
        };

        let committee_id = parse_uuid_param(parameters, "committee_id")?;
        let sql = format!(
            "SELECT \
                sn.id, sn.seating_number, \
                COALESCE(CAST(ec.id AS TEXT), CAST(r.id AS TEXT), '') as committee_group_key, \
                COALESCE(st.student_number, '') as student_number, \
                COALESCE(p.avatar_url, '') as avatar_url, \
                {student_name_expr} as student_name, \
                {room_name_expr} as room_name, \
                {session_name_expr} as session_name, \
                {section_name_expr} as section_name, \
                {academic_year_expr} as academic_year_name \
             FROM seating_numbers sn \
             JOIN students st ON sn.student_id = st.id AND st.org_id=$1 \
             LEFT JOIN persons p ON st.person_id = p.id AND (p.org_id=$1 OR p.org_id IS NULL) \
             LEFT JOIN exam_committee_assignments eca ON eca.exam_session_id = sn.exam_session_id AND eca.org_id=$1 AND eca.student_id = sn.student_id AND eca.exam_schedule_id IS NULL \
             LEFT JOIN exam_committees ec ON COALESCE(eca.committee_id, sn.committee_id) = ec.id AND ec.org_id=$1 AND ec.exam_session_id=sn.exam_session_id \
             LEFT JOIN rooms r ON COALESCE(ec.room_id,sn.room_id) = r.id AND r.org_id=$1 \
             LEFT JOIN sections sec ON sn.section_id = sec.id AND sec.org_id=$1 \
             LEFT JOIN exam_sessions es ON sn.exam_session_id = es.id \
             LEFT JOIN academic_periods ap ON es.period_id = ap.id \
             LEFT JOIN academic_periods ay ON ap.parent_id = ay.id \
             WHERE es.org_id = $1 AND es.id = $2 AND (sn.org_id=$1 OR sn.org_id IS NULL) AND (ec.id=$3 OR $3 IS NULL) \
             ORDER BY ec.sort_order, ec.id, r.name, COALESCE(sn.sort_order, 2147483647), sn.seating_number"
        );

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                vec![org_id.into(), exam_session_id.into(), committee_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Exam seating plan query failed: {e}")))?;

        let mut data_rows = Vec::new();
        let mut seq = 0u64;

        for row in &rows {
            seq += 1;
            let seating_number = row
                .try_get::<String>("", "seating_number")
                .unwrap_or_default();
            let student_name = row
                .try_get::<String>("", "student_name")
                .unwrap_or_default();
            let student_number = row
                .try_get::<String>("", "student_number")
                .unwrap_or_default();
            let avatar_url = row.try_get::<String>("", "avatar_url").unwrap_or_default();
            let room_name = row.try_get::<String>("", "room_name").unwrap_or_default();
            let session_name = row
                .try_get::<String>("", "session_name")
                .unwrap_or_default();
            let section_name = row
                .try_get::<String>("", "section_name")
                .unwrap_or_default();
            let committee_group_key = row
                .try_get::<String>("", "committee_group_key")
                .unwrap_or_default();
            let academic_year_name = row
                .try_get::<String>("", "academic_year_name")
                .unwrap_or_default();
            data_rows.push(serde_json::json!({
                "seq": seq,
                "r_committee_id": committee_group_key,
                "seating_number": seating_number,
                "student_name": student_name,
                "student_number": student_number,
                "room_name": room_name,
                "session_name": session_name,
                "section_name": section_name,
                "academic_year_name": academic_year_name,
                "student": {
                    "name": student_name,
                    "full_name": student_name,
                    "studentNumber": student_number,
                    "student_number": student_number,
                    "seatNumber": seating_number,
                    "seat_number": seating_number,
                    "seatingNumber": seating_number,
                    "seating_number": seating_number,
                    "sectionName": section_name,
                    "section_name": section_name,
                    "photo_url": avatar_url,
                    "image_url": avatar_url,
                    "avatarUrl": avatar_url,
                    "avatar_url": avatar_url,
                },
                "section": {
                    "name": section_name,
                    "name_ar": section_name,
                },
                "exam": {
                    "room": room_name,
                    "room_name": room_name,
                    "hall": room_name,
                    "committee": room_name,
                    "seat": seating_number,
                    "seat_number": seating_number,
                    "seatNumber": seating_number,
                    "seating_number": seating_number,
                    "seatingNumber": seating_number,
                    "session": session_name,
                },
                "hall": {
                    "name": room_name,
                },
                "committee": {
                    "name": room_name,
                },
                "room": {
                    "name": room_name,
                },
                "AcademicCalendar": {
                    "name": academic_year_name,
                },
            }));
        }

        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: "exam.seating_plan".into(),
            report_name: "Exam Seating Plan".into(),
            report_name_ar: "مخطط جلوس الطلاب في الاختبارات".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                ColumnDef {
                    key: "seq".into(),
                    header: "#".into(),
                    header_ar: "#".into(),
                    data_type: ColumnDataType::Sequence,
                    width: Some("8%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "seating_number".into(),
                    header: "Seat #".into(),
                    header_ar: "رقم الجلوس".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("20%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "student_name".into(),
                    header: "Student Name".into(),
                    header_ar: "اسم الطالب".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("42%".into()),
                    align: None,
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "room_name".into(),
                    header: "Exam Room".into(),
                    header_ar: "القاعة".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("30%".into()),
                    align: None,
                    format: None,
                    visible: true,
                    total_type: None,
                },
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// PAYMENT RECEIPT DATA PROVIDER
// ═══════════════════════════════════════════════════════════════

pub struct AccountStatementPrintProvider {
    pub finance: std::sync::Arc<orbis_app::services::FinanceService>,
}

#[async_trait]
impl ReportDataProvider for AccountStatementPrintProvider {
    fn provider_key(&self) -> &str {
        "finance.account_statement"
    }
    fn supports_report_code(&self, _code: &str) -> bool {
        false
    }

    async fn fetch_data(
        &self,
        _org_id: Uuid,
        _org: &OrgReportContext,
        _params: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        Err(DomainError::Validation(
            "Use document printing for account statements".into(),
        ))
    }

    async fn fetch_documents(
        &self,
        ctx: &orbis_app::context::RequestContext,
        scope: &ResolvedScope,
        org: &OrgReportContext,
        params: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<Vec<PrintDocumentData>, DomainError> {
        use orbis_app::services::finance_service::StatementFilter;
        use rust_decimal::Decimal;
        let account_id = parse_uuid_param(params, "account_id")?
            .ok_or_else(|| DomainError::Validation("account_id is required".into()))?;
        let account = self
            .finance
            .get_account(scope.org_id, account_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Account not found".into()))?;
        let parse_date = |key| {
            params
                .get(key)
                .and_then(ParamValue::as_str)
                .map(|date| {
                    NaiveDate::parse_from_str(date, "%Y-%m-%d")
                        .map_err(|_| DomainError::Validation(format!("Invalid {key}")))
                })
                .transpose()
        };
        let start_date = parse_date("start_date")?;
        let end_date = parse_date("end_date")?;
        let currency_filter = params.get("currency_code").and_then(ParamValue::as_str);
        let statement = self
            .finance
            .get_account_statement(
                ctx,
                scope.org_id,
                StatementFilter {
                    account_id: Some(account_id),
                    entity_id: None,
                    entity_type: None,
                    start_date,
                    end_date,
                    currency_code: None,
                    all_currencies: true,
                },
            )
            .await?;
        let mut documents = Vec::new();
        for item in statement.currency_breakdown.unwrap_or_default() {
            if currency_filter.is_some_and(|currency| currency != item.currency)
                || (item.transactions.is_empty()
                    && item.opening_balance.is_zero()
                    && item.closing_balance.is_zero())
            {
                continue;
            }
            let money = |amount: Decimal| format!("{amount:.2} {}", item.currency);
            let movement = |amount: Decimal| {
                if amount.is_zero() {
                    "—".to_owned()
                } else {
                    money(amount)
                }
            };
            let date = |date: Option<NaiveDate>| {
                date.map_or_else(|| "—".into(), |value| value.to_string())
            };
            let rows: Vec<_> = item.transactions.iter().enumerate().map(|(index, entry)| serde_json::json!({
                "index": index + 1, "date": entry.date,
                "ref": entry.reference_number,
                "description": if locale.is_rtl() { entry.description_ar.as_deref().unwrap_or(&entry.description) } else { &entry.description },
                "debit": entry.debit, "credit": entry.credit, "balance": entry.running_balance,
                "debitFormatted": movement(entry.debit), "creditFormatted": movement(entry.credit),
                "balanceFormatted": money(entry.running_balance),
            })).collect();
            documents.push(print_context(account.code.clone(), serde_json::json!({
                "$org": docforge_org_context(org)?,
                "account": {"id": account.id, "code": account.code, "name": account.name,
                    "nameAr": account.name_ar.as_deref().unwrap_or(&account.name),
                    "type": account.account_type, "currency": item.currency},
                "period": {"startDate": start_date, "endDate": end_date,
                    "startDateFormatted": date(start_date), "endDateFormatted": date(end_date)},
                "summary": {"currency": item.currency, "openingBalance": item.opening_balance,
                    "totalDebit": item.total_debit, "totalCredit": item.total_credit,
                    "closingBalance": item.closing_balance,
                    "openingBalanceFormatted": money(item.opening_balance), "totalDebitFormatted": money(item.total_debit),
                    "totalCreditFormatted": money(item.total_credit), "closingBalanceFormatted": money(item.closing_balance),
                    "movementCount": rows.len()},
                "rows": rows
            })));
        }
        Ok(documents)
    }
}

fn print_context(title: String, context_data: serde_json::Value) -> PrintDocumentData {
    PrintDocumentData {
        folder: String::new(),
        filename_stem: title.clone(),
        title,
        subtitle: String::new(),
        headers: Vec::new(),
        rows: Vec::new(),
        context_data,
    }
}

pub struct PaymentReceiptDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for PaymentReceiptDataProvider {
    fn provider_key(&self) -> &str {
        "finance.payment_receipt"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.finance.payment-receipt-slip"
    }

    async fn fetch_documents(
        &self,
        _ctx: &orbis_app::context::RequestContext,
        scope: &ResolvedScope,
        org: &OrgReportContext,
        params: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<Vec<PrintDocumentData>, DomainError> {
        let Some(ParamValue::IdList(ids)) = params.get("record_ids") else {
            return Ok(project_report_documents(
                self.fetch_data(scope.org_id, org, params, locale).await?,
                locale,
            ));
        };
        use crate::repositories::finance_repos::FinanceRepoImpl;
        use orbis_app::ports::repositories::{
            AccountRepository, JournalEntryRepository, PaymentRepository,
        };
        let repo = FinanceRepoImpl {
            db: self.db.clone(),
        };
        let mut documents = Vec::with_capacity(ids.len());
        for id in ids {
            let id = Uuid::parse_str(id)
                .map_err(|_| DomainError::Validation("Invalid payment ID".into()))?;
            let payment = PaymentRepository::find_by_id(&repo, id)
                .await?
                .filter(|payment| payment.org_id == scope.org_id)
                .ok_or_else(|| DomainError::NotFound("Payment not found".into()))?;
            let journal_entry = if let Some(journal_id) = payment.journal_entry_id {
                let entry = JournalEntryRepository::find_by_id(&repo, journal_id).await?;
                if entry
                    .as_ref()
                    .is_some_and(|e| e.org_id == scope.org_id && e.is_reversed)
                {
                    return Err(DomainError::Validation(if locale.is_rtl() {
                        "لا يمكن طباعة سند قبض مصحّح كسند ساري.".into()
                    } else {
                        "A corrected receipt cannot be printed as an active receipt.".into()
                    }));
                }
                entry.filter(|e| e.org_id == scope.org_id)
            } else {
                None
            };
            let student_name = if let Some(student_id) = payment.student_id {
                let student_repo = StudentRepoImpl {
                    db: self.db.clone(),
                };
                StudentRepository::find_detail_by_id(&student_repo, student_id)
                    .await?
                    .filter(|detail| detail.student.org_id == scope.org_id)
                    .map(|detail| {
                        if locale.is_rtl() {
                            detail
                                .person
                                .full_name_ar()
                                .unwrap_or_else(|| detail.person.full_name())
                        } else {
                            detail.person.full_name()
                        }
                    })
            } else {
                None
            };
            let treasury_account = AccountRepository::find_by_id(&repo, payment.account_id)
                .await?
                .filter(|account| account.org_id == scope.org_id)
                .map(|account| {
                    if locale.is_rtl() {
                        account.name_ar.unwrap_or(account.name)
                    } else {
                        account.name
                    }
                })
                .unwrap_or_default();
            let payer = if let Some(name) = payment
                .payer_name
                .filter(|name| !name.trim().is_empty())
                .or_else(|| student_name.clone())
            {
                name
            } else {
                treasury_account.clone()
            };
            let cashier_name =
                resolve_user_display_name(&self.db, payment.created_by, locale.is_rtl()).await;
            let checkout_url = resolve_payment_checkout_url(&self.db, payment.id).await;
            let mut org_data = docforge_org_context(org)?;
            org_data["currency"] = payment.currency_code.clone().into();
            let number = payment
                .receipt_number
                .unwrap_or_else(|| id.to_string()[..8].to_owned());
            let method_label = match payment.method {
                orbis_domain::entities::payment::PaymentMethod::Cash => {
                    if locale.is_rtl() {
                        "نقداً"
                    } else {
                        "Cash"
                    }
                }
                orbis_domain::entities::payment::PaymentMethod::BankTransfer => {
                    if locale.is_rtl() {
                        "تحويل بنكي"
                    } else {
                        "Bank Transfer"
                    }
                }
                orbis_domain::entities::payment::PaymentMethod::Check => {
                    if locale.is_rtl() {
                        "شيك"
                    } else {
                        "Check"
                    }
                }
                orbis_domain::entities::payment::PaymentMethod::CreditCard => {
                    if locale.is_rtl() {
                        "بطاقة ائتمان"
                    } else {
                        "Credit Card"
                    }
                }
                orbis_domain::entities::payment::PaymentMethod::Mada => {
                    if locale.is_rtl() {
                        "مدى"
                    } else {
                        "Mada"
                    }
                }
                orbis_domain::entities::payment::PaymentMethod::ApplePay => "Apple Pay",
                orbis_domain::entities::payment::PaymentMethod::Other => {
                    if locale.is_rtl() {
                        "دفع إلكتروني / أخرى"
                    } else {
                        "Online / Other"
                    }
                }
            };
            let mut rows = Vec::new();
            if let Some(entry) = &journal_entry {
                let mut seq = 0u64;
                for line in &entry.lines {
                    if line.credit_amount <= rust_decimal::Decimal::ZERO {
                        continue;
                    }
                    seq += 1;
                    let line_account_name = AccountRepository::find_by_id(&repo, line.account_id)
                        .await?
                        .filter(|account| account.org_id == scope.org_id)
                        .map(|account| {
                            if locale.is_rtl() {
                                account.name_ar.unwrap_or(account.name)
                            } else {
                                account.name
                            }
                        })
                        .unwrap_or_default();
                    let line_desc = line.description.as_deref().unwrap_or("").trim();
                    let item_name = if !line_account_name.is_empty() {
                        line_account_name
                    } else if !line_desc.is_empty() {
                        line_desc.to_string()
                    } else {
                        student_name.clone().unwrap_or_default()
                    };
                    let amount_val = line.credit_amount.to_string().parse::<f64>().unwrap_or(0.0);
                    rows.push(serde_json::json!({
                        "seq": seq,
                        "item_name": item_name,
                        "notes": line_desc,
                        "quantity": 1,
                        "unit_amount": amount_val,
                        "discount": 0,
                        "tax_amount": 0,
                        "total": amount_val,
                    }));
                }
            }
            if rows.is_empty() {
                let amount_val = payment.amount.to_string().parse::<f64>().unwrap_or(0.0);
                let fallback_desc = payment
                    .notes
                    .as_deref()
                    .or(payment.reference.as_deref())
                    .unwrap_or("")
                    .to_string();
                let fallback_name = student_name
                    .clone()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| fallback_desc.clone());
                rows.push(serde_json::json!({
                    "seq": 1,
                    "item_name": fallback_name,
                    "notes": fallback_desc,
                    "quantity": 1,
                    "unit_amount": amount_val,
                    "discount": 0,
                    "tax_amount": 0,
                    "total": amount_val,
                }));
            }

            let context = serde_json::json!({
                "$org": org_data,
                "rows": rows,
                "receipt": {
                    "number": number,
                    "date": payment.paid_at,
                    "payerName": payer,
                    "payerPhone": payment.payer_phone.unwrap_or_default(),
                    "studentName": student_name.unwrap_or_default(),
                    "amount": payment.amount,
                    "currency": payment.currency_code,
                    "amountWords": "",
                    "description": payment.notes.or_else(|| payment.reference.clone()).unwrap_or_default(),
                    "paymentMethod": method_label,
                    "accountName": treasury_account,
                    "referenceNumber": payment.reference.unwrap_or_default(),
                    "checkoutUrl": checkout_url.unwrap_or_default(),
                    "cashierName": cashier_name
                }
            });
            documents.push(print_context(number, context));
        }
        Ok(documents)
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let payment_filter = parse_uuid_param(parameters, "payment_id")?;
        let student_filter = parse_uuid_param(parameters, "student_id")?;

        let mut sql = r#"SELECT
            py.id, py.receipt_number, py.amount, py.currency_code, py.payment_method, py.payment_date, COALESCE(py.notes, '') as notes,
            COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, st.student_number, '') as student_name,
            COALESCE(ft.name, '') as fee_name
        FROM payments py
        LEFT JOIN student_fees sf ON py.fee_id = sf.id
        LEFT JOIN fee_templates ft ON sf.fee_template_id = ft.id
        LEFT JOIN students st ON sf.student_id = st.id
        LEFT JOIN persons p ON st.person_id = p.id
        WHERE sf.org_id = $1"#
            .to_string();

        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];

        if let Some(pid) = payment_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND py.id = ${idx}"));
            values.push(pid.into());
        }
        if let Some(sid) = student_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND sf.student_id = ${idx}"));
            values.push(sid.into());
        }

        sql.push_str(" ORDER BY py.payment_date DESC LIMIT 5000");

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Payment receipt query failed: {e}")))?;

        let mut data_rows = Vec::new();
        let mut seq = 0u64;

        for row in &rows {
            seq += 1;
            data_rows.push(serde_json::json!({
                "seq": seq,
                "receipt_number": row.try_get::<String>("", "receipt_number").unwrap_or_default(),
                "student_name": row.try_get::<String>("", "student_name").unwrap_or_default(),
                "fee_name": row.try_get::<String>("", "fee_name").unwrap_or_default(),
                "amount": decimal_to_f64(row, "amount"),
                "currency": row.try_get::<Option<String>>("", "currency_code").ok().flatten()
                    .or_else(|| org_context.currency_code.clone()).unwrap_or_default(),
                "payment_method": row.try_get::<String>("", "payment_method").unwrap_or_default(),
                "payment_date": date_str(row, "payment_date"),
                "notes": row.try_get::<String>("", "notes").unwrap_or_default(),
            }));
        }

        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: "finance.payment_receipt".into(),
            report_name: "Payment Receipt Voucher".into(),
            report_name_ar: "سند قبض مالي".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                ColumnDef {
                    key: "receipt_number".into(),
                    header: "Receipt #".into(),
                    header_ar: "رقم السند".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("15%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "student_name".into(),
                    header: "Student".into(),
                    header_ar: "الطالب".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("30%".into()),
                    align: None,
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "fee_name".into(),
                    header: "Fee Type".into(),
                    header_ar: "نوع الرسم".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("25%".into()),
                    align: None,
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "amount".into(),
                    header: "Amount".into(),
                    header_ar: "المبلغ".into(),
                    data_type: ColumnDataType::Currency,
                    width: Some("15%".into()),
                    align: Some(ColumnAlign::End),
                    format: Some("number:2".into()),
                    visible: true,
                    total_type: Some(AggregationType::Sum),
                },
                ColumnDef {
                    key: "payment_method".into(),
                    header: "Method".into(),
                    header_ar: "طريقة الدفع".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("15%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// ANNUAL RESULT / TRANSCRIPT DATA PROVIDER
// ═══════════════════════════════════════════════════════════════

pub struct AnnualResultDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for AnnualResultDataProvider {
    fn provider_key(&self) -> &str {
        "academic.annual_result"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.academic.official-transcript"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let academic_settings = resolve_academic_settings(&self.db, org_id).await;
        let policy = academic_settings.to_academic_policy(org_id);
        let pass_ratio = {
            use rust_decimal::prelude::ToPrimitive;
            let pct = policy.passing_threshold_percentage.to_f64().unwrap_or(50.0);
            if pct > 0.0 && pct <= 100.0 {
                pct / 100.0
            } else {
                0.5
            }
        };

        let student_filter = parse_uuid_param(parameters, "student_id")?;
        let class_filter = parse_uuid_param(parameters, "class_id")?
            .or(parse_uuid_param(parameters, "section_id")?);
        let year_filter = parse_uuid_param(parameters, "year_id")?;
        let period_filter = parse_uuid_param(parameters, "period_id")?;
        let is_general_mode = student_filter.is_none();
        let student_order = student_sort_clause(&org_context.student_sort, "st");

        let class_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(c.name_ar), ''), c.name, '') as class_name"
        } else {
            "COALESCE(c.name, '') as class_name"
        };
        let subject_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(s.name_ar), ''), s.name, '') as subject_name"
        } else {
            "COALESCE(s.name, '') as subject_name"
        };
        let year_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(ay.name_ar), ''), ay.name, '') as year_name"
        } else {
            "COALESCE(ay.name, '') as year_name"
        };

        let mut sql = format!(
            r#"SELECT
            g.id, g.score, COALESCE(g.max_score, 100) as max_score,
            COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, st.student_number, '') as student_name,
            {subject_name_expr},
            COALESCE(s.code, '') as subject_code,
            {class_name_expr},
            {year_name_expr}
        FROM grades g
        LEFT JOIN students st ON g.student_id = st.id
        LEFT JOIN persons p ON st.person_id = p.id
        LEFT JOIN section_subjects cs ON g.section_subject_id = cs.id
        LEFT JOIN subjects s ON cs.subject_id = s.id
        LEFT JOIN sections c ON cs.section_id = c.id
        LEFT JOIN academic_periods ap ON g.period_id = ap.id
        LEFT JOIN academic_calendars ay ON ap.calendar_id = ay.id
        WHERE g.org_id = $1"#
        );

        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];

        if let Some(sid) = student_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND g.student_id = ${idx}"));
            values.push(sid.into());
        }
        if let Some(cid) = class_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND cs.section_id = ${idx}"));
            values.push(cid.into());
        }
        if let Some(yid) = year_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND ap.calendar_id = ${idx}"));
            values.push(yid.into());
        }
        if let Some(pid) = period_filter {
            push_period_tree_filter(
                &mut sql,
                &mut values,
                "COALESCE(g.period_id, cs.period_id)",
                pid,
            );
        }

        sql.push_str(&format!(
            " ORDER BY c.name, {student_order}, COALESCE(s.sort_order, 2147483647) ASC, s.name ASC, s.code ASC LIMIT 5000"
        ));

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Annual result query failed: {e}")))?;

        let mut data_rows = Vec::new();
        let mut seq = 0u64;
        let mut total_score = 0.0f64;
        let mut max_total = 0.0f64;

        for row in &rows {
            seq += 1;
            let score = decimal_to_f64(row, "score");
            let max = decimal_to_f64(row, "max_score");
            let max = if max > 0.0 { max } else { 100.0 };
            total_score += score;
            max_total += max;

            data_rows.push(serde_json::json!({
                "seq": seq,
                "student_name": row.try_get::<String>("", "student_name").unwrap_or_default(),
                "subject_name": row.try_get::<String>("", "subject_name").unwrap_or_default(),
                "subject_code": row.try_get::<String>("", "subject_code").unwrap_or_default(),
                "class_name": row.try_get::<String>("", "class_name").unwrap_or_default(),
                "year_name": row.try_get::<String>("", "year_name").unwrap_or_default(),
                "score": score,
                "max_score": max,
                "percentage": if max > 0.0 { (score / max) * 100.0 } else { 0.0 },
                "status": if score >= (max * pass_ratio) { "Pass" } else { "Fail" },
            }));
        }

        let total_count = data_rows.len() as u64;
        let mut columns = vec![col_def(
            "seq",
            "#",
            "#",
            ColumnDataType::Sequence,
            "5%",
            Some(ColumnAlign::Center),
        )];
        if is_general_mode {
            columns.push(col_def(
                "student_name",
                "Student",
                "الطالب",
                ColumnDataType::Text,
                "24%",
                None,
            ));
            columns.push(col_def(
                "class_name",
                "Class",
                "الصف",
                ColumnDataType::Text,
                "14%",
                None,
            ));
        }
        columns.push(col_def(
            "subject_name",
            "Subject",
            "المادة الدراسية",
            ColumnDataType::Text,
            if is_general_mode { "22%" } else { "35%" },
            None,
        ));
        columns.push(ColumnDef {
            key: "score".into(),
            header: "Annual Total".into(),
            header_ar: "المجموع السنوي".into(),
            data_type: ColumnDataType::Decimal,
            width: Some(if is_general_mode { "12%" } else { "20%" }.into()),
            align: Some(ColumnAlign::End),
            format: Some("number:2".into()),
            visible: true,
            total_type: Some(AggregationType::Sum),
        });
        columns.push(ColumnDef {
            key: "max_score".into(),
            header: "Max".into(),
            header_ar: "العظمى".into(),
            data_type: ColumnDataType::Decimal,
            width: Some(if is_general_mode { "11%" } else { "20%" }.into()),
            align: Some(ColumnAlign::End),
            format: Some("number:2".into()),
            visible: true,
            total_type: Some(AggregationType::Sum),
        });
        columns.push(col_def(
            "status",
            "Result",
            "النتيجة",
            ColumnDataType::Status,
            if is_general_mode { "12%" } else { "20%" },
            Some(ColumnAlign::Center),
        ));

        Ok(ReportDataset {
            report_code: "academic.annual_result".into(),
            report_name: "Annual Student Report Card".into(),
            report_name_ar: "الشهادة السنوية العامة للنتائج".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns,
            rows: data_rows,
            groups: None,
            aggregations: if total_count > 0 {
                Some(Aggregations {
                    totals: serde_json::json!({
                        "seq": "",
                        "subject_name": "Grand Total / المجموع العام",
                        "score": total_score,
                        "max_score": max_total,
                        "status": if total_score >= (max_total * pass_ratio) { "Pass" } else { "Fail" },
                    }),
                    subtotals: None,
                })
            } else {
                None
            },
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// ACADEMIC CERTIFICATE DATA PROVIDER (COMPREHENSIVE / BILINGUAL)
// ═══════════════════════════════════════════════════════════════

pub struct AcademicCertificateDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for AcademicCertificateDataProvider {
    fn provider_key(&self) -> &str {
        "academic.certificate"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        matches!(
            report_code,
            "rep.administration.enrollment-certificate" | "rep.academic.student-certificate"
        )
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let academic_settings = resolve_academic_settings(&self.db, org_id).await;
        let policy = academic_settings.to_academic_policy(org_id);
        let pass_ratio = {
            use rust_decimal::prelude::ToPrimitive;
            let pct = policy.passing_threshold_percentage.to_f64().unwrap_or(50.0);
            if pct > 0.0 && pct <= 100.0 {
                pct / 100.0
            } else {
                0.5
            }
        };
        let student_filter = parse_uuid_param(parameters, "student_id")?;
        let class_filter = parse_uuid_param(parameters, "class_id")?
            .or(parse_uuid_param(parameters, "section_id")?);
        let year_filter = parse_uuid_param(parameters, "year_id")?;
        let period_filter = parse_uuid_param(parameters, "period_id")?;
        let is_general_mode = student_filter.is_none();
        let student_order = student_sort_clause(&org_context.student_sort, "st");

        let class_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(c.name_ar), ''), c.name, '') as class_name"
        } else {
            "COALESCE(c.name, '') as class_name"
        };

        let subject_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(s.name_ar), ''), s.name, '') as subject_name"
        } else {
            "COALESCE(s.name, '') as subject_name"
        };
        let year_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(ay.name_ar), ''), ay.name, '') as year_name"
        } else {
            "COALESCE(ay.name, '') as year_name"
        };
        let period_name_expr = if locale.is_rtl() {
            "COALESCE(NULLIF(TRIM(ap.name_ar), ''), ap.name, '') as period_name"
        } else {
            "COALESCE(ap.name, '') as period_name"
        };

        let mut sql = format!(
            r#"SELECT
            g.id, g.student_id, s.id as subject_id, g.score, COALESCE(g.max_score, 100) as max_score,
            COALESCE(g.is_final, false) as is_final,
            COALESCE(ap.period_kind, 'teaching') as period_kind,
            COALESCE(ap.code, '') as period_code,
            ap.metadata as period_metadata,
            COALESCE(parent_ap.code, '') as parent_code,
            COALESCE(parent_ap.sort_order, 1) as parent_sort_order,
            COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, st.student_number, '') as student_name,
            COALESCE(sn_agg.seating_number, '') as seat_number,
            {subject_name_expr},
            COALESCE(NULLIF(TRIM(s.name_ar), ''), s.name, '') as subject_name_ar,
            COALESCE(s.code, '') as subject_code,
            {class_name_expr},
            {year_name_expr},
            {period_name_expr}
        FROM grades g
        LEFT JOIN students st ON g.student_id = st.id
        LEFT JOIN persons p ON st.person_id = p.id
        LEFT JOIN (
            SELECT sn.student_id, MAX(sn.seating_number) as seating_number
            FROM seating_numbers sn
            GROUP BY sn.student_id
        ) sn_agg ON sn_agg.student_id = st.id
        LEFT JOIN section_subjects cs ON g.section_subject_id = cs.id
        LEFT JOIN subjects s ON cs.subject_id = s.id
        LEFT JOIN sections c ON cs.section_id = c.id
        LEFT JOIN academic_periods ap ON g.period_id = ap.id
        LEFT JOIN academic_periods parent_ap ON ap.parent_id = parent_ap.id
        LEFT JOIN academic_calendars ay ON ap.calendar_id = ay.id
        WHERE g.org_id = $1"#
        );

        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];

        if let Some(sid) = student_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND g.student_id = ${idx}"));
            values.push(sid.into());
        }
        if let Some(cid) = class_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND cs.section_id = ${idx}"));
            values.push(cid.into());
        }
        if let Some(yid) = year_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND ap.calendar_id = ${idx}"));
            values.push(yid.into());
        }
        if let Some(pid) = period_filter {
            push_period_tree_filter(
                &mut sql,
                &mut values,
                "COALESCE(g.period_id, cs.period_id)",
                pid,
            );
        }

        sql.push_str(&format!(
            " ORDER BY c.name, {student_order}, COALESCE(s.sort_order, 2147483647) ASC, s.name ASC, s.code ASC LIMIT 5000"
        ));

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| {
                DomainError::Internal(format!("Academic certificate query failed: {e}"))
            })?;

        let mut data_rows = Vec::new();
        let mut seq = 0u64;
        let mut total_score = 0.0f64;
        let mut max_total = 0.0f64;
        let mut min_total = 0.0f64;

        let mut student_name = String::new();
        let mut class_name = String::new();
        let mut year_name = String::new();
        let mut seat_number = String::new();

        struct AggregatedCertSubject {
            student_name: String,
            class_name: String,
            subject_name: String,
            subject_name_ar: String,
            subject_code: String,
            max_score: f64,
            t1_cw: f64,
            t1_ex: f64,
            t2_cw: f64,
            t2_ex: f64,
        }

        let mut agg_order: Vec<(Option<uuid::Uuid>, Option<uuid::Uuid>)> = Vec::new();
        let mut agg_map: HashMap<(Option<uuid::Uuid>, Option<uuid::Uuid>), AggregatedCertSubject> =
            HashMap::new();

        for row in &rows {
            let st_id = row
                .try_get::<Option<uuid::Uuid>>("", "student_id")
                .ok()
                .flatten();
            let sub_id = row
                .try_get::<Option<uuid::Uuid>>("", "subject_id")
                .ok()
                .flatten();
            let score = decimal_to_f64(row, "score");
            let max = decimal_to_f64(row, "max_score");
            let max = if max > 0.0 { max } else { 100.0 };

            let s_name = row
                .try_get::<String>("", "student_name")
                .unwrap_or_default();
            if student_name.is_empty() && !s_name.is_empty() {
                student_name = s_name.clone();
            }
            let c_name = row.try_get::<String>("", "class_name").unwrap_or_default();
            if class_name.is_empty() && !c_name.is_empty() {
                class_name = c_name.clone();
            }
            let y_name = row.try_get::<String>("", "year_name").unwrap_or_default();
            if year_name.is_empty() && !y_name.is_empty() {
                year_name = y_name;
            }
            let sn_val = row.try_get::<String>("", "seat_number").unwrap_or_default();
            if seat_number.is_empty() && !sn_val.is_empty() {
                seat_number = sn_val;
            }

            let is_final = row.try_get::<bool>("", "is_final").unwrap_or(false);
            let period_kind = row.try_get::<String>("", "period_kind").unwrap_or_default();
            let period_code = row.try_get::<String>("", "period_code").unwrap_or_default();
            let period_meta = row
                .try_get::<Option<serde_json::Value>>("", "period_metadata")
                .ok()
                .flatten();
            let role = period_meta
                .as_ref()
                .and_then(|m| m.get("assessment_role"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let is_exam = is_final
                || matches!(role, "term_final_exam" | "midterm_exam")
                || (role.is_empty() && period_kind.eq_ignore_ascii_case("examination"));

            let parent_code = row.try_get::<String>("", "parent_code").unwrap_or_default();
            let parent_sort = row.try_get::<i32>("", "parent_sort_order").unwrap_or(1);
            let is_term2 = parent_code.eq_ignore_ascii_case("T2")
                || period_code.eq_ignore_ascii_case("T2")
                || period_code.eq_ignore_ascii_case("T2-FINAL")
                || parent_sort >= 2;

            let key = (st_id, sub_id);
            if !agg_map.contains_key(&key) {
                agg_order.push(key);
                agg_map.insert(
                    key,
                    AggregatedCertSubject {
                        student_name: s_name,
                        class_name: c_name,
                        subject_name: row
                            .try_get::<String>("", "subject_name")
                            .unwrap_or_default(),
                        subject_name_ar: row
                            .try_get::<String>("", "subject_name_ar")
                            .unwrap_or_default(),
                        subject_code: row
                            .try_get::<String>("", "subject_code")
                            .unwrap_or_default(),
                        max_score: max,
                        t1_cw: 0.0,
                        t1_ex: 0.0,
                        t2_cw: 0.0,
                        t2_ex: 0.0,
                    },
                );
            }
            if let Some(entry) = agg_map.get_mut(&key) {
                match (is_term2, is_exam) {
                    (false, false) => entry.t1_cw += score,
                    (false, true) => entry.t1_ex += score,
                    (true, false) => entry.t2_cw += score,
                    (true, true) => entry.t2_ex += score,
                }
            }
        }

        let mut any_subject_failed = false;
        for key in agg_order {
            let Some(entry) = agg_map.remove(&key) else {
                continue;
            };
            seq += 1;
            let t1_total = entry.t1_cw + entry.t1_ex;
            let t2_total = entry.t2_cw + entry.t2_ex;
            let score = t1_total + t2_total;
            let max = entry.max_score;
            let min = max * pass_ratio;

            total_score += score;
            max_total += max;
            min_total += min;

            let pct = if max > 0.0 {
                (score / max) * 100.0
            } else {
                0.0
            };

            let eval = rust_decimal::Decimal::try_from(pct)
                .ok()
                .map(|pct_dec| policy.evaluate_percentage(pct_dec));
            let passed = eval.as_ref().map(|e| e.is_passed).unwrap_or(score >= min);
            if !passed {
                any_subject_failed = true;
            }

            let appreciation = if let Some(ref e) = eval {
                if locale.is_rtl() {
                    if e.letter_grade_ar.trim().is_empty() {
                        e.letter_grade.clone()
                    } else {
                        e.letter_grade_ar.clone()
                    }
                } else {
                    policy
                        .grade_bands
                        .iter()
                        .find(|b| b.code == e.letter_grade)
                        .map(|b| b.label.clone())
                        .unwrap_or_else(|| {
                            if e.is_passed {
                                "Pass".into()
                            } else {
                                "Fail".into()
                            }
                        })
                }
            } else if locale.is_rtl() {
                "راسب".into()
            } else {
                "Fail".into()
            };

            let status = if locale.is_rtl() {
                if passed { "ناجح" } else { "راسب" }
            } else if passed {
                "Pass"
            } else {
                "Fail"
            };

            data_rows.push(serde_json::json!({
                "seq": seq,
                "student_name": entry.student_name,
                "class_name": entry.class_name,
                "subject_name": entry.subject_name,
                "subject_name_ar": entry.subject_name_ar,
                "subject_code": entry.subject_code,
                "max_score": max,
                "min_score": min,
                "t1_coursework": entry.t1_cw,
                "t1_exam": entry.t1_ex,
                "t1_total": t1_total,
                "t2_coursework": entry.t2_cw,
                "t2_exam": entry.t2_ex,
                "t2_total": t2_total,
                "annual_total": score,
                "percentage": format!("{:.1}%", pct),
                "appreciation": appreciation,
                "status": status,
            }));
        }

        let total_count = data_rows.len() as u64;
        let overall_pct = if max_total > 0.0 {
            (total_score / max_total) * 100.0
        } else {
            0.0
        };
        let overall_eval = rust_decimal::Decimal::try_from(overall_pct)
            .ok()
            .map(|pct_dec| policy.evaluate_percentage(pct_dec));
        let overall_passed = !any_subject_failed
            && overall_eval
                .as_ref()
                .map(|e| e.is_passed)
                .unwrap_or(total_score >= min_total);
        let final_status = if total_count == 0 {
            ""
        } else if overall_passed {
            "ناجح / منتقل للصف التالي"
        } else {
            "راسب / دور ثان"
        };
        let overall_appreciation = if total_count == 0 {
            String::new()
        } else if let Some(ref e) = overall_eval {
            if e.letter_grade_ar.trim().is_empty() {
                e.letter_grade.clone()
            } else {
                e.letter_grade_ar.clone()
            }
        } else {
            "راسب".into()
        };

        Ok(ReportDataset {
            report_code: "academic.certificate".into(),
            report_name: "Official Academic Student Certificate".into(),
            report_name_ar: "شهادة درجات الطالب المعتمدة".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: {
                let mut cols = vec![col_def(
                    "seq",
                    "م",
                    "م",
                    ColumnDataType::Sequence,
                    "5%",
                    Some(ColumnAlign::Center),
                )];
                if is_general_mode {
                    cols.push(col_def(
                        "student_name",
                        "Student",
                        "الطالب",
                        ColumnDataType::Text,
                        "20%",
                        None,
                    ));
                    cols.push(col_def(
                        "class_name",
                        "Class",
                        "الصف",
                        ColumnDataType::Text,
                        "11%",
                        None,
                    ));
                }
                cols.extend([
                    col_def(
                        "subject_name",
                        "Subject / المادة",
                        "المادة الدراسية",
                        ColumnDataType::Text,
                        if is_general_mode { "18%" } else { "25%" },
                        None,
                    ),
                    ColumnDef {
                        key: "max_score".into(),
                        header: "Max / الكبرى".into(),
                        header_ar: "النهاية الكبرى".into(),
                        data_type: ColumnDataType::Decimal,
                        width: Some("9%".into()),
                        align: Some(ColumnAlign::Center),
                        format: Some("number:0".into()),
                        visible: true,
                        total_type: Some(AggregationType::Sum),
                    },
                    ColumnDef {
                        key: "min_score".into(),
                        header: "Min / الصغرى".into(),
                        header_ar: "النهاية الصغرى".into(),
                        data_type: ColumnDataType::Decimal,
                        width: Some("9%".into()),
                        align: Some(ColumnAlign::Center),
                        format: Some("number:0".into()),
                        visible: true,
                        total_type: Some(AggregationType::Sum),
                    },
                    ColumnDef {
                        key: "annual_total".into(),
                        header: "المجموع".into(),
                        header_ar: "المجموع السنوي".into(),
                        data_type: ColumnDataType::Decimal,
                        width: Some("10%".into()),
                        align: Some(ColumnAlign::Center),
                        format: Some("number:0".into()),
                        visible: true,
                        total_type: Some(AggregationType::Sum),
                    },
                    col_def(
                        "appreciation",
                        "التقدير",
                        "التقدير",
                        ColumnDataType::Text,
                        "10%",
                        Some(ColumnAlign::Center),
                    ),
                    col_def(
                        "status",
                        "النتيجة",
                        "النتيجة",
                        ColumnDataType::Status,
                        "8%",
                        Some(ColumnAlign::Center),
                    ),
                ]);
                cols
            },
            rows: data_rows,
            groups: None,
            aggregations: Some(Aggregations {
                totals: serde_json::json!({
                    "seq": "",
                    "subject_name": "المجموع العام / Total",
                    "student_name": student_name,
                    "class_name": class_name,
                    "year_name": year_name,
                    "seat_number": seat_number,
                    "max_score": max_total,
                    "min_score": min_total,
                    "annual_total": total_score,
                    "total_score": total_score,
                    "percentage": format!("{:.2}%", overall_pct),
                    "overall_percentage": format!("{:.2}%", overall_pct),
                    "status": final_status,
                    "appreciation": overall_appreciation,
                    "rank_in_class": "",
                }),
                subtotals: None,
            }),
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// EXAM SECRET NUMBER REPORTS
// ═══════════════════════════════════════════════════════════════

pub struct SecretNumberReportDataProvider {
    pub db: DatabaseConnection,
    pub key: &'static str,
    pub reveal_identity: bool,
}

#[async_trait]
impl ReportDataProvider for SecretNumberReportDataProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        match self.key {
            "exam.secret_mapping" => report_code == "rep.exam.secret-mapping",
            "exam.secret_marking_roster" => report_code == "rep.exam.secret-marking-roster",
            _ => false,
        }
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let session_id = parse_uuid_param(parameters, "exam_session_id")?;
        let schedule_id = parse_uuid_param(parameters, "exam_schedule_id")?;
        if session_id.is_none() && schedule_id.is_none() {
            return Err(DomainError::Validation(
                "exam_session_id or exam_schedule_id is required for secret-number reports".into(),
            ));
        }
        let identity_expr = if self.reveal_identity {
            "COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, st.student_number, '')"
        } else {
            "''"
        };
        // Anonymous registers must not link a secret number to a seat, room or name.
        let identity = if self.reveal_identity {
            format!(
                ", sn.seating_number, COALESCE(r.name_ar,r.name,'') AS room_name, {identity_expr} AS student_name"
            )
        } else {
            String::new()
        };
        let joins = if self.reveal_identity {
            "JOIN students st ON st.id=sec.student_id AND st.org_id=es.org_id
             LEFT JOIN persons p ON p.id=st.person_id AND (p.org_id=es.org_id OR p.org_id IS NULL)
             LEFT JOIN rooms r ON r.id=sn.room_id AND r.org_id=es.org_id"
        } else {
            ""
        };
        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];
        let mut predicates = String::new();
        if schedule_id.is_none() {
            predicates.push_str(" AND sec.exam_schedule_id IS NULL");
        }
        if let Some(id) = session_id {
            values.push(id.into());
            predicates.push_str(" AND es.id=$2");
        }
        let mut subject = "''";
        let mut schedule_join = String::new();
        if let Some(id) = schedule_id {
            values.push(id.into());
            subject = "COALESCE(NULLIF(sub.name_ar,''), sub.name,'')";
            schedule_join = format!("JOIN exam_schedules sch ON sch.exam_session_id=es.id AND (sch.org_id=es.org_id OR sch.org_id IS NULL) AND sch.id=${}
                LEFT JOIN section_subjects ss ON ss.id=sch.section_subject_id AND ss.org_id=es.org_id
                LEFT JOIN subjects sub ON sub.id=COALESCE(sch.subject_id,ss.subject_id) AND sub.org_id=es.org_id",values.len());
            predicates.push_str(" AND (sec.exam_schedule_id=sch.id OR (sec.exam_schedule_id IS NULL AND NOT EXISTS (
                    SELECT 1 FROM secret_numbers n WHERE (n.org_id=es.org_id OR n.org_id IS NULL) AND n.exam_session_id=es.id
                      AND n.student_id=sec.student_id AND n.exam_schedule_id=sch.id)))
                AND (COALESCE(sch.section_id,ss.section_id) IS NULL OR sn.section_id=COALESCE(sch.section_id,ss.section_id))
                AND (sch.grade_level_id IS NULL OR sn.grade_level_id=sch.grade_level_id)");
        }
        let sql = format!("SELECT sec.secret_number,{subject} AS subject_name {identity}
            FROM exam_sessions es
            JOIN secret_numbers sec ON sec.exam_session_id=es.id AND (sec.org_id=es.org_id OR sec.org_id IS NULL)
            LEFT JOIN seating_numbers sn ON sn.exam_session_id=es.id AND sn.student_id=sec.student_id
                AND (sn.org_id=es.org_id OR sn.org_id IS NULL)
            {joins} {schedule_join}
            WHERE es.org_id=$1 {predicates} ORDER BY sec.secret_number");
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Secret-number report query failed: {error}"))
            })?;
        let mut data_rows = Vec::with_capacity(rows.len());
        for (index, row) in rows.iter().enumerate() {
            let mut data = serde_json::json!({
                "sequence": index + 1,
                "secret_number": row.try_get::<String>("", "secret_number").map_err(|e| DomainError::Internal(e.to_string()))?,
                "subject_name": row.try_get::<String>("", "subject_name").map_err(|e| DomainError::Internal(e.to_string()))?,
            });
            if self.reveal_identity {
                for key in ["student_name", "room_name", "seating_number"] {
                    data[key] = row
                        .try_get::<Option<String>>("", key)
                        .map_err(|e| DomainError::Internal(e.to_string()))?
                        .unwrap_or_default()
                        .into();
                }
            } else {
                data["score"] = "".into();
            }
            data_rows.push(data);
        }
        let mut columns = vec![
            col_def(
                "sequence",
                "#",
                "#",
                ColumnDataType::Sequence,
                "6%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "secret_number",
                "Secret number",
                "الرقم السري",
                ColumnDataType::Text,
                "18%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "seating_number",
                "Seat number",
                "رقم الجلوس",
                ColumnDataType::Text,
                "18%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "room_name",
                "Room / committee",
                "القاعة / اللجنة",
                ColumnDataType::Text,
                "20%",
                None,
            ),
            col_def(
                "subject_name",
                "Subject",
                "المادة",
                ColumnDataType::Text,
                "18%",
                None,
            ),
        ];
        if !self.reveal_identity {
            columns.retain(|col| !matches!(col.key.as_str(), "seating_number" | "room_name"));
            columns.push(col_def(
                "score",
                "Score",
                "الدرجة",
                ColumnDataType::Text,
                "22%",
                Some(ColumnAlign::Center),
            ));
        }
        if self.reveal_identity {
            columns.push(col_def(
                "student_name",
                "Student name",
                "اسم الطالب",
                ColumnDataType::Text,
                "30%",
                None,
            ));
        }
        Ok(ReportDataset {
            report_code: self.key.into(),
            report_name: if self.reveal_identity {
                "Confidential Secret Number Mapping"
            } else {
                "Secret Marking Roster"
            }
            .into(),
            report_name_ar: if self.reveal_identity {
                "مطابقة سرية للأرقام مع الهوية"
            } else {
                "كشف الرصد بالأرقام السرية"
            }
            .into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns,
            total_count: data_rows.len() as u64,
            rows: data_rows,
            groups: None,
            aggregations: None,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// EXAM ATTENDANCE SHEET DATA PROVIDER
// ═══════════════════════════════════════════════════════════════

pub struct ExamAttendanceSheetDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for ExamAttendanceSheetDataProvider {
    fn provider_key(&self) -> &str {
        "exam.attendance_sheet"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.exam.hall-attendance"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let exam_session_id =
            parse_uuid_param(parameters, "exam_session_id")?.ok_or_else(|| {
                DomainError::Validation(
                    "exam_session_id is required for exam attendance reports".into(),
                )
            })?;

        let committee_id = parse_uuid_param(parameters, "committee_id")?;
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"SELECT
                    sn.id, sn.seating_number,
                    COALESCE(CAST(cm.id AS TEXT), CAST(r.id AS TEXT), '') as committee_group_key,
                    COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, st.student_number, '') as student_name,
                    COALESCE(r.name_ar,r.name,cm.name_ar,cm.name,'') as room_name,
                    COALESCE(es.name, '') as session_name
                FROM seating_numbers sn
                JOIN students st ON sn.student_id = st.id AND st.org_id=$1
                LEFT JOIN persons p ON st.person_id = p.id AND (p.org_id=$1 OR p.org_id IS NULL)
                LEFT JOIN exam_committee_assignments ca ON ca.exam_session_id=sn.exam_session_id AND ca.org_id=$1 AND ca.student_id=sn.student_id AND ca.exam_schedule_id IS NULL
                LEFT JOIN exam_committees cm ON cm.id=COALESCE(ca.committee_id,sn.committee_id) AND cm.org_id=$1 AND cm.exam_session_id=sn.exam_session_id
                LEFT JOIN rooms r ON COALESCE(cm.room_id,sn.room_id) = r.id AND r.org_id=$1
                LEFT JOIN exam_sessions es ON sn.exam_session_id = es.id
                WHERE es.org_id = $1 AND es.id = $2 AND (sn.org_id=$1 OR sn.org_id IS NULL) AND (cm.id=$3 OR $3 IS NULL)
                ORDER BY cm.sort_order,cm.id,r.name, sn.sort_order,sn.seating_number"#,
                vec![org_id.into(), exam_session_id.into(), committee_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Exam attendance sheet query failed: {e}")))?;

        let mut data_rows = Vec::new();
        let mut seq = 0u64;

        for row in &rows {
            seq += 1;
            data_rows.push(serde_json::json!({
                "seq": seq,
                "r_committee_id": row.try_get::<String>("", "committee_group_key").unwrap_or_default(),
                "seating_number": row.try_get::<String>("", "seating_number").unwrap_or_default(),
                "student_name": row.try_get::<String>("", "student_name").unwrap_or_default(),
                "room_name": row.try_get::<String>("", "room_name").unwrap_or_default(),
                "session_name": row.try_get::<String>("", "session_name").unwrap_or_default(),
                "signature": "_______________",
            }));
        }

        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: "exam.attendance_sheet".into(),
            report_name: "Exam Attendance & Signature Roster".into(),
            report_name_ar: "كشف حضور وتوقيع الطلاب في الاختبارات".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                ColumnDef {
                    key: "seq".into(),
                    header: "#".into(),
                    header_ar: "#".into(),
                    data_type: ColumnDataType::Sequence,
                    width: Some("6%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "seating_number".into(),
                    header: "Seat #".into(),
                    header_ar: "رقم الجلوس".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("14%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "student_name".into(),
                    header: "Student Name".into(),
                    header_ar: "اسم الطالب".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("36%".into()),
                    align: None,
                    format: None,
                    visible: true,
                    total_type: None,
                },
                ColumnDef {
                    key: "signature".into(),
                    header: "Signature".into(),
                    header_ar: "التوقيع".into(),
                    data_type: ColumnDataType::Text,
                    width: Some("30%".into()),
                    align: Some(ColumnAlign::Center),
                    format: None,
                    visible: true,
                    total_type: None,
                },
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// STUDENT ACCOUNT STATEMENT DATA PROVIDER
// ═══════════════════════════════════════════════════════════════

pub struct StudentStatementDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for StudentStatementDataProvider {
    fn provider_key(&self) -> &str {
        "finance.student_statement"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.finance.student-statement"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use rust_decimal::prelude::ToPrimitive;
        use sea_orm::{ConnectionTrait, Statement};

        let student_filter = parse_uuid_param(parameters, "student_id")?;
        let is_general_mode = student_filter.is_none();

        let mut sql = r#"SELECT
            sf.id, sf.net_amount as fee_amount, COALESCE(sf.paid_amount, 0) as paid_amount,
            sf.status, sf.due_date, COALESCE(NULLIF(ft.currency_code, ''), 'UNKNOWN') as currency,
            COALESCE(ft.name, '') as fee_name,
            COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, st.student_number, '') as student_name
        FROM student_fees sf
        LEFT JOIN fee_templates ft ON sf.fee_template_id = ft.id AND ft.org_id = sf.org_id
        LEFT JOIN students st ON sf.student_id = st.id AND st.org_id = sf.org_id
        LEFT JOIN persons p ON st.person_id = p.id
        WHERE sf.org_id = $1 AND sf.status NOT IN ('cancelled', 'refunded')"#.to_string();

        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];

        if let Some(sid) = student_filter {
            sql.push_str(" AND sf.student_id = $2");
            values.push(sid.into());
        }

        sql.push_str(" ORDER BY sf.due_date LIMIT 5000");

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Student statement query failed: {e}")))?;

        let mut data_rows = Vec::new();
        let mut seq = 0u64;
        let mut totals_by_currency = std::collections::BTreeMap::<
            String,
            (rust_decimal::Decimal, rust_decimal::Decimal),
        >::new();

        for row in &rows {
            seq += 1;
            let due_decimal = row
                .try_get::<rust_decimal::Decimal>("", "fee_amount")
                .map_err(|error| DomainError::Internal(format!("Invalid fee amount: {error}")))?;
            let paid_decimal = row
                .try_get::<rust_decimal::Decimal>("", "paid_amount")
                .map_err(|error| DomainError::Internal(format!("Invalid paid amount: {error}")))?;
            let due = due_decimal
                .to_f64()
                .ok_or_else(|| DomainError::Internal("Fee amount is out of range".into()))?;
            let paid = paid_decimal
                .to_f64()
                .ok_or_else(|| DomainError::Internal("Paid amount is out of range".into()))?;
            let balance = due - paid;
            let currency = row
                .try_get::<String>("", "currency")
                .map_err(|error| DomainError::Internal(format!("Invalid fee currency: {error}")))?;
            let totals = totals_by_currency.entry(currency.clone()).or_default();
            totals.0 += due_decimal;
            totals.1 += paid_decimal;

            data_rows.push(serde_json::json!({
                "seq": seq,
                "student_name": row.try_get::<String>("", "student_name").map_err(|error| DomainError::Internal(format!("Invalid statement student name: {error}")))?,
                "fee_name": row.try_get::<String>("", "fee_name").map_err(|error| DomainError::Internal(format!("Invalid statement fee name: {error}")))?,
                "due_date": date_str(row, "due_date"),
                "fee_amount": due,
                "paid_amount": paid,
                "balance": balance,
                "currency": currency,
                "status": row.try_get::<String>("", "status").map_err(|error| DomainError::Internal(format!("Invalid statement fee status: {error}")))?,
            }));
        }

        let total_count = data_rows.len() as u64;
        let currency_subtotals = totals_by_currency
            .into_iter()
            .map(|(currency, (due, paid))| {
                let number = |amount: rust_decimal::Decimal| {
                    amount.to_f64().ok_or_else(|| {
                        DomainError::Internal("Statement total is out of range".into())
                    })
                };
                Ok(SubtotalRow {
                    group_value: currency.clone(),
                    values: serde_json::json!({
                        "currency": currency,
                        "fee_amount": number(due)?,
                        "paid_amount": number(paid)?,
                        "balance": number(due - paid)?,
                    }),
                })
            })
            .collect::<Result<Vec<_>, DomainError>>()?;
        let mut columns = vec![col_def(
            "seq",
            "#",
            "#",
            ColumnDataType::Sequence,
            "5%",
            Some(ColumnAlign::Center),
        )];
        if is_general_mode {
            columns.push(col_def(
                "student_name",
                "Student",
                "الطالب",
                ColumnDataType::Text,
                "18%",
                None,
            ));
        }
        columns.push(col_def(
            "fee_name",
            "Fee / Description",
            "البيان / الرسم",
            ColumnDataType::Text,
            if is_general_mode { "20%" } else { "35%" },
            None,
        ));
        columns.extend([
            ColumnDef {
                key: "fee_amount".into(),
                header: "Due Amount".into(),
                header_ar: "المطلوب".into(),
                data_type: ColumnDataType::Currency,
                width: Some(if is_general_mode { "12%" } else { "13%" }.into()),
                align: Some(ColumnAlign::End),
                format: Some("number:2".into()),
                visible: true,
                total_type: None,
            },
            ColumnDef {
                key: "paid_amount".into(),
                header: "Paid Amount".into(),
                header_ar: "المدفوع".into(),
                data_type: ColumnDataType::Currency,
                width: Some(if is_general_mode { "12%" } else { "13%" }.into()),
                align: Some(ColumnAlign::End),
                format: Some("number:2".into()),
                visible: true,
                total_type: None,
            },
            ColumnDef {
                key: "balance".into(),
                header: "Remaining Balance".into(),
                header_ar: "المتبقي".into(),
                data_type: ColumnDataType::Currency,
                width: Some(if is_general_mode { "11%" } else { "12%" }.into()),
                align: Some(ColumnAlign::End),
                format: Some("number:2".into()),
                visible: true,
                total_type: None,
            },
            col_def(
                "status",
                "Status",
                "الحالة",
                ColumnDataType::Status,
                "11%",
                Some(ColumnAlign::Center),
            ),
        ]);
        columns.push(col_def(
            "currency",
            "Currency",
            "العملة",
            ColumnDataType::Text,
            "11%",
            Some(ColumnAlign::Center),
        ));

        Ok(ReportDataset {
            report_code: "finance.student_statement".into(),
            report_name: "Student Account Statement".into(),
            report_name_ar: "كشف حساب الطالب المالي".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns,
            rows: data_rows,
            groups: Some(vec![GroupDef {
                field: "currency".into(),
                label: "Currency".into(),
                label_ar: "العملة".into(),
                show_subtotals: true,
                page_break: false,
            }]),
            aggregations: if total_count > 0 {
                Some(Aggregations {
                    totals: serde_json::json!({
                        "seq": "",
                        "fee_name": "Totals are separated by currency",
                        "fee_amount": "",
                        "paid_amount": "",
                        "balance": "",
                        "currency": "",
                        "status": "",
                    }),
                    subtotals: Some(currency_subtotals),
                })
            } else {
                None
            },
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// ATTENDANCE REPORTS DATA PROVIDER
// ═══════════════════════════════════════════════════════════════

pub struct AttendanceReportDataProvider {
    pub db: DatabaseConnection,
    pub key: &'static str,
}

#[async_trait]
impl ReportDataProvider for AttendanceReportDataProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        matches!(
            (self.key, report_code),
            ("attendance.daily_absence", "rep.attendance.daily-absence")
                | (
                    "attendance.monthly_summary",
                    "rep.attendance.monthly-summary"
                )
                | (
                    "attendance.chronic_truancy",
                    "rep.attendance.chronic-truancy"
                )
                | ("attendance.teacher_log", "rep.attendance.teacher-log")
        )
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        if self.key == "attendance.teacher_log" {
            let rows = self
                .db
                .query_all(Statement::from_sql_and_values(
                    self.db.get_database_backend(),
                    r#"SELECT
                        e.employee_number,
                        COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, e.employee_number, '') AS employee_name,
                        COALESCE(e.job_title, e.employee_type, '') AS job_title,
                        COALESCE(e.department, '') AS department,
                        COALESCE(e.work_shift, '') AS work_shift,
                        e.status
                    FROM employees e
                    LEFT JOIN persons p ON e.person_id = p.id
                    WHERE e.org_id = $1 AND COALESCE(e.is_deleted, FALSE) = FALSE
                    ORDER BY e.employee_number ASC LIMIT 5000"#,
                    vec![org_id.into()],
                ))
                .await
                .map_err(|e| {
                    DomainError::Internal(format!("Teacher attendance register query failed: {e}"))
                })?;

            let mut data_rows = Vec::with_capacity(rows.len());
            for (idx, row) in rows.iter().enumerate() {
                let raw_status = row.try_get::<String>("", "status").unwrap_or_default();
                let status = if locale.is_rtl() {
                    match raw_status.as_str() {
                        "active" => "على رأس العمل".to_string(),
                        "on_leave" => "إجازة".to_string(),
                        "suspended" => "موقوف".to_string(),
                        "terminated" => "منتهي الخدمة".to_string(),
                        _ => raw_status,
                    }
                } else {
                    raw_status
                };
                data_rows.push(serde_json::json!({
                    "seq": idx + 1,
                    "employee_number": row.try_get::<String>("", "employee_number").unwrap_or_default(),
                    "employee_name": row.try_get::<String>("", "employee_name").unwrap_or_default(),
                    "job_title": row.try_get::<String>("", "job_title").unwrap_or_default(),
                    "department": row.try_get::<String>("", "department").unwrap_or_default(),
                    "work_shift": row.try_get::<String>("", "work_shift").unwrap_or_default(),
                    "status": status,
                }));
            }
            let total_count = data_rows.len() as u64;
            return Ok(ReportDataset {
                report_code: self.key.into(),
                report_name: "Faculty & Staff Attendance Register".into(),
                report_name_ar: "سجل دوام وحضور الكادر التعليمي والإداري".into(),
                org: org_context.clone(),
                parameter_summary: report_row_limit_summary(rows.len()),
                columns: vec![
                    col_def(
                        "seq",
                        "#",
                        "#",
                        ColumnDataType::Sequence,
                        "6%",
                        Some(ColumnAlign::Center),
                    ),
                    col_def(
                        "employee_number",
                        "Employee #",
                        "الرقم الوظيفي",
                        ColumnDataType::Text,
                        "14%",
                        Some(ColumnAlign::Center),
                    ),
                    col_def(
                        "employee_name",
                        "Employee Name",
                        "اسم الموظف / المعلم",
                        ColumnDataType::Text,
                        "28%",
                        None,
                    ),
                    col_def(
                        "job_title",
                        "Role",
                        "المسمى الوظيفي",
                        ColumnDataType::Text,
                        "18%",
                        None,
                    ),
                    col_def(
                        "department",
                        "Department",
                        "القسم",
                        ColumnDataType::Text,
                        "14%",
                        None,
                    ),
                    col_def(
                        "work_shift",
                        "Shift",
                        "الفترة",
                        ColumnDataType::Text,
                        "10%",
                        Some(ColumnAlign::Center),
                    ),
                    col_def(
                        "status",
                        "Status",
                        "الحالة",
                        ColumnDataType::Status,
                        "10%",
                        Some(ColumnAlign::Center),
                    ),
                ],
                rows: data_rows,
                groups: None,
                aggregations: None,
                total_count,
                generated_at: chrono::Utc::now(),
                generated_by: None,
            });
        }

        let class_filter = parse_uuid_param(parameters, "class_id")?
            .or(parse_uuid_param(parameters, "section_id")?);
        let student_filter = parse_uuid_param(parameters, "student_id")?;
        let order_by = student_sort_clause(&org_context.student_sort, "s");

        let (title_en, title_ar, sql_filter) = match self.key {
            "attendance.daily_absence" => (
                "Daily Absence Report",
                "تقرير الغياب والتأخر اليومي",
                " AND a.status IN ('absent', 'late', 'sick', 'excused')",
            ),
            "attendance.chronic_truancy" => (
                "Chronic Truancy & At-Risk Students",
                "تقرير الغياب المتكرر والإنذار المبكر",
                " AND a.status = 'absent'",
            ),
            _ => (
                "Monthly Attendance Summary",
                "الملخص الشهري للحضور والانضباط",
                "",
            ),
        };

        let mut sql = format!(
            r#"SELECT
                a.attendance_date,
                a.status,
                COALESCE(a.notes, '') as notes,
                COALESCE(s.student_number, '') as student_number,
                COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, s.student_number, '') as student_name,
                COALESCE(sec.name, '') as class_name
            FROM attendances a
            INNER JOIN students s ON a.student_id = s.id
            LEFT JOIN persons p ON s.person_id = p.id
            LEFT JOIN sections sec ON a.section_id = sec.id
            WHERE a.org_id = $1{sql_filter}"#
        );
        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];
        if let Some(cid) = class_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND a.section_id = ${idx}"));
            values.push(cid.into());
        }
        if let Some(sid) = student_filter {
            let idx = values.len() + 1;
            sql.push_str(&format!(" AND a.student_id = ${idx}"));
            values.push(sid.into());
        }
        sql.push_str(&format!(
            " ORDER BY a.attendance_date DESC, sec.name, {order_by} LIMIT 5000"
        ));

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Attendance report query failed: {e}")))?;

        let mut data_rows = Vec::new();
        for (idx, row) in rows.iter().enumerate() {
            data_rows.push(serde_json::json!({
                "seq": idx + 1,
                "attendance_date": date_str(row, "attendance_date"),
                "student_number": row.try_get::<String>("", "student_number").unwrap_or_default(),
                "student_name": row.try_get::<String>("", "student_name").unwrap_or_default(),
                "class_name": row.try_get::<String>("", "class_name").unwrap_or_default(),
                "status": row.try_get::<String>("", "status").unwrap_or_default(),
                "notes": row.try_get::<String>("", "notes").unwrap_or_default(),
            }));
        }
        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: self.key.into(),
            report_name: title_en.into(),
            report_name_ar: title_ar.into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "6%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "attendance_date",
                    "Date",
                    "التاريخ",
                    ColumnDataType::Date,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "student_name",
                    "Student",
                    "اسم الطالب",
                    ColumnDataType::Text,
                    "28%",
                    None,
                ),
                col_def(
                    "class_name",
                    "Class",
                    "الصف",
                    ColumnDataType::Text,
                    "18%",
                    None,
                ),
                col_def(
                    "status",
                    "Status",
                    "الحالة",
                    ColumnDataType::Status,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "notes",
                    "Notes",
                    "ملاحظات",
                    ColumnDataType::Text,
                    "20%",
                    None,
                ),
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// BEHAVIOR REPORTS DATA PROVIDER
// ═══════════════════════════════════════════════════════════════

pub struct BehaviorReportDataProvider {
    pub db: DatabaseConnection,
    pub key: &'static str,
}

#[async_trait]
impl ReportDataProvider for BehaviorReportDataProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        matches!(
            (self.key, report_code),
            ("behavior.incident_log", "rep.behavior.incident-log")
                | ("behavior.positive_merits", "rep.behavior.positive-merits")
        )
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let student_filter = parse_uuid_param(parameters, "student_id")?;
        let merits_only = self.key == "behavior.positive_merits";
        let (title_en, title_ar, filter_sql) = if merits_only {
            (
                "Positive Behavior & Merits",
                "سجل التميز والمكافآت السلوكية",
                " AND b.points > 0",
            )
        } else {
            (
                "Behavior & Conduct Log",
                "سجل المخالفات والملاحظات السلوكية",
                "",
            )
        };

        let mut sql = format!(
            r#"SELECT
                b.created_at,
                b.record_type,
                b.description,
                b.points,
                COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, s.student_number, '') as student_name
            FROM behavior_records b
            INNER JOIN students s ON b.student_id = s.id
            LEFT JOIN persons p ON s.person_id = p.id
            WHERE b.org_id = $1{filter_sql}"#
        );
        let mut values: Vec<sea_orm::Value> = vec![org_id.into()];
        if let Some(sid) = student_filter {
            sql.push_str(" AND b.student_id = $2");
            values.push(sid.into());
        }
        sql.push_str(" ORDER BY b.created_at DESC LIMIT 5000");

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                &sql,
                values,
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Behavior report query failed: {e}")))?;

        let mut data_rows = Vec::new();
        for (idx, row) in rows.iter().enumerate() {
            data_rows.push(serde_json::json!({
                "seq": idx + 1,
                "date": date_str(row, "created_at"),
                "student_name": row.try_get::<String>("", "student_name").unwrap_or_default(),
                "record_type": row.try_get::<String>("", "record_type").unwrap_or_default(),
                "points": row.try_get::<i32>("", "points").unwrap_or(0),
                "description": row.try_get::<String>("", "description").unwrap_or_default(),
            }));
        }
        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: self.key.into(),
            report_name: title_en.into(),
            report_name_ar: title_ar.into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "6%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "date",
                    "Date",
                    "التاريخ",
                    ColumnDataType::Date,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "student_name",
                    "Student",
                    "اسم الطالب",
                    ColumnDataType::Text,
                    "25%",
                    None,
                ),
                col_def(
                    "record_type",
                    "Type",
                    "النوع",
                    ColumnDataType::Text,
                    "15%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "points",
                    "Points",
                    "النقاط",
                    ColumnDataType::Decimal,
                    "10%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "description",
                    "Description",
                    "الوصف",
                    ColumnDataType::Text,
                    "30%",
                    None,
                ),
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

// ═══════════════════════════════════════════════════════════════
// FACILITIES, HR & SYSTEM REPORTS DATA PROVIDERS
// ═══════════════════════════════════════════════════════════════

pub struct AdminFacilitiesDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for AdminFacilitiesDataProvider {
    fn provider_key(&self) -> &str {
        "admin.facilities"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.admin.facility-rooms-inventory"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        _parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT name, COALESCE(name_ar, name) as name_ar, room_type, capacity, is_exam_hall, floor FROM rooms WHERE org_id = $1 ORDER BY floor, name LIMIT 5000",
                vec![org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Facilities query failed: {e}")))?;

        let mut data_rows = Vec::new();
        for (idx, row) in rows.iter().enumerate() {
            let is_exam_hall: bool = row.try_get("", "is_exam_hall").unwrap_or(false);
            data_rows.push(serde_json::json!({
                "seq": idx + 1,
                "name": row.try_get::<String>("", "name_ar").unwrap_or_default(),
                "room_type": row.try_get::<String>("", "room_type").unwrap_or_default(),
                "capacity": row.try_get::<i32>("", "capacity").unwrap_or(0),
                "floor": row.try_get::<Option<i32>>("", "floor").ok().flatten().map_or_else(|| "—".to_string(), |f| f.to_string()),
                "exam_hall": if is_exam_hall { "نعم / Yes" } else { "لا / No" },
            }));
        }
        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: "admin.facilities".into(),
            report_name: "Facilities & Rooms Inventory".into(),
            report_name_ar: "بيان القاعات والمرافق التعليمية".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "6%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "name",
                    "Room / Hall",
                    "القاعة / المرفق",
                    ColumnDataType::Text,
                    "30%",
                    None,
                ),
                col_def(
                    "room_type",
                    "Type",
                    "النوع",
                    ColumnDataType::Text,
                    "20%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "capacity",
                    "Capacity",
                    "السعة",
                    ColumnDataType::Decimal,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "floor",
                    "Floor",
                    "الدور",
                    ColumnDataType::Text,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "exam_hall",
                    "Exam Hall",
                    "لجنة اختبار",
                    ColumnDataType::Text,
                    "16%",
                    Some(ColumnAlign::Center),
                ),
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

pub struct HrEmployeesDataProvider {
    pub db: DatabaseConnection,
    pub key: &'static str,
}

#[async_trait]
impl ReportDataProvider for HrEmployeesDataProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        matches!(
            (self.key, report_code),
            ("hr.faculty_list", "rep.hr.faculty-directory")
                | ("hr.contracts", "rep.hr.contracts-expiration")
                | ("hr.leave_balance", "rep.hr.leaves-balance-ledger")
                | ("hr.payroll", "rep.hr.payroll-summary")
        )
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        _parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let (title_en, title_ar) = match self.key {
            "hr.contracts" => (
                "Contracts & Employment Status",
                "تقرير العقود وحالة التوظيف",
            ),
            "hr.leave_balance" => (
                "Staff Directory & Leave Status",
                "بيان الكادر الوظيفي والإجازات",
            ),
            "hr.payroll" => ("Staff Payroll Roster", "كشف الكادر الوظيفي والرواتب"),
            _ => ("Faculty & Staff Directory", "دليل الكادر التعليمي والإداري"),
        };

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"SELECT
                    e.employee_number,
                    COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, e.employee_number) as full_name,
                    COALESCE(e.job_title, '') as job_title,
                    COALESCE(e.department, '') as department,
                    e.employment_type,
                    e.hire_date,
                    e.status
                FROM employees e
                LEFT JOIN persons p ON e.person_id = p.id
                WHERE e.org_id = $1 AND e.is_deleted = FALSE
                ORDER BY e.department, full_name LIMIT 5000"#,
                vec![org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("HR employees query failed: {e}")))?;

        let mut data_rows = Vec::new();
        for (idx, row) in rows.iter().enumerate() {
            data_rows.push(serde_json::json!({
                "seq": idx + 1,
                "employee_number": row.try_get::<String>("", "employee_number").unwrap_or_default(),
                "full_name": row.try_get::<String>("", "full_name").unwrap_or_default(),
                "job_title": row.try_get::<String>("", "job_title").unwrap_or_default(),
                "department": row.try_get::<String>("", "department").unwrap_or_default(),
                "employment_type": row.try_get::<String>("", "employment_type").unwrap_or_default(),
                "hire_date": row.try_get::<String>("", "hire_date").unwrap_or_default(),
                "status": row.try_get::<String>("", "status").unwrap_or_default(),
            }));
        }
        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: self.key.into(),
            report_name: title_en.into(),
            report_name_ar: title_ar.into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "5%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "employee_number",
                    "Emp #",
                    "الرقم الوظيفي",
                    ColumnDataType::Text,
                    "13%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "full_name",
                    "Name",
                    "الاسم",
                    ColumnDataType::Text,
                    "24%",
                    None,
                ),
                col_def(
                    "job_title",
                    "Job Title",
                    "المسمى الوظيفي",
                    ColumnDataType::Text,
                    "18%",
                    None,
                ),
                col_def(
                    "department",
                    "Department",
                    "القسم",
                    ColumnDataType::Text,
                    "14%",
                    None,
                ),
                col_def(
                    "hire_date",
                    "Hire Date",
                    "تاريخ التعيين",
                    ColumnDataType::Date,
                    "13%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "status",
                    "Status",
                    "الحالة",
                    ColumnDataType::Status,
                    "13%",
                    Some(ColumnAlign::Center),
                ),
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

pub struct SystemAuditTrailDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for SystemAuditTrailDataProvider {
    fn provider_key(&self) -> &str {
        "system.audit_trail"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.admin.audit-trail-log"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        _parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT action, entity_type, entity_id, actor_id, source, created_at FROM audit_events WHERE org_id = $1 ORDER BY created_at DESC LIMIT 300",
                vec![org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Audit trail query failed: {e}")))?;

        let mut data_rows = Vec::new();
        for (idx, row) in rows.iter().enumerate() {
            data_rows.push(serde_json::json!({
                "seq": idx + 1,
                "created_at": date_str(row, "created_at"),
                "action": row.try_get::<String>("", "action").unwrap_or_default(),
                "entity_type": row.try_get::<String>("", "entity_type").unwrap_or_default(),
                "entity_id": row.try_get::<Uuid>("", "entity_id").map(|id| id.to_string()).unwrap_or_default(),
                "actor_id": row.try_get::<Option<Uuid>>("", "actor_id").ok().flatten().map(|id| id.to_string()).unwrap_or_default(),
                "source": row.try_get::<String>("", "source").unwrap_or_default(),
            }));
        }
        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: "system.audit_trail".into(),
            report_name: "System Audit Trail Log".into(),
            report_name_ar: "سجل التدقيق والمراجعة الأمنية".into(),
            org: org_context.clone(),
            parameter_summary: vec![],
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "8%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "created_at",
                    "Date",
                    "التاريخ",
                    ColumnDataType::Date,
                    "15%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "action",
                    "Action",
                    "الإجراء",
                    ColumnDataType::Text,
                    "25%",
                    None,
                ),
                col_def(
                    "entity_type",
                    "Entity",
                    "الكيان",
                    ColumnDataType::Text,
                    "10%",
                    None,
                ),
                col_def(
                    "entity_id",
                    "Record ID",
                    "معرف السجل",
                    ColumnDataType::Text,
                    "20%",
                    None,
                ),
                col_def(
                    "actor_id",
                    "Actor ID",
                    "معرف المنفذ",
                    ColumnDataType::Text,
                    "15%",
                    None,
                ),
                col_def(
                    "source",
                    "Source",
                    "المصدر",
                    ColumnDataType::Text,
                    "10%",
                    None,
                ),
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

pub struct SystemAutopilotLogDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for SystemAutopilotLogDataProvider {
    fn provider_key(&self) -> &str {
        "system.autopilot_log"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.admin.autopilot-execution-log"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        _parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT payload->>'task_type' AS task_type, status, payload->>'risk_level' AS risk_level, payload->>'triggered_by' AS triggered_by, scheduled_at FROM jobs WHERE org_id = $1 AND job_type LIKE 'autopilot.%' ORDER BY COALESCE(scheduled_at, created_at) DESC LIMIT 300",
                vec![org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Autopilot log query failed: {e}")))?;

        let mut data_rows = Vec::new();
        for (idx, row) in rows.iter().enumerate() {
            data_rows.push(serde_json::json!({
                "seq": idx + 1,
                "scheduled_at": date_str(row, "scheduled_at"),
                "task_type": row.try_get::<String>("", "task_type").unwrap_or_default(),
                "risk_level": row.try_get::<String>("", "risk_level").unwrap_or_default(),
                "triggered_by": row.try_get::<String>("", "triggered_by").unwrap_or_default(),
                "status": row.try_get::<String>("", "status").unwrap_or_default(),
            }));
        }
        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: "system.autopilot_log".into(),
            report_name: "Autopilot Execution Log".into(),
            report_name_ar: "سجل مهام الأتمتة والتنفيذ التلقائي".into(),
            org: org_context.clone(),
            parameter_summary: vec![],
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "6%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "scheduled_at",
                    "Date",
                    "التاريخ",
                    ColumnDataType::Date,
                    "18%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "task_type",
                    "Task",
                    "المهمة",
                    ColumnDataType::Text,
                    "30%",
                    None,
                ),
                col_def(
                    "risk_level",
                    "Risk",
                    "المستوى",
                    ColumnDataType::Text,
                    "14%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "triggered_by",
                    "Source",
                    "المصدر",
                    ColumnDataType::Text,
                    "16%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "status",
                    "Status",
                    "الحالة",
                    ColumnDataType::Status,
                    "16%",
                    Some(ColumnAlign::Center),
                ),
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

pub struct SystemPermissionsDataProvider {
    pub db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for SystemPermissionsDataProvider {
    fn provider_key(&self) -> &str {
        "system.permissions"
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        report_code == "rep.admin.user-permission-matrix"
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        _parameters: &HashMap<String, ParamValue>,
        _locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        use sea_orm::{ConnectionTrait, Statement};

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"SELECT
                    COALESCE(r.name_ar, r.name) as role_name,
                    rp.resource,
                    rp.action
                FROM role_permissions rp
                INNER JOIN roles r ON rp.role_id = r.id
                WHERE rp.org_id = $1
                ORDER BY r.name, rp.resource, rp.action LIMIT 5000"#,
                vec![org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Permissions matrix query failed: {e}")))?;

        let mut data_rows = Vec::new();
        for (idx, row) in rows.iter().enumerate() {
            data_rows.push(serde_json::json!({
                "seq": idx + 1,
                "role_name": row.try_get::<String>("", "role_name").unwrap_or_default(),
                "resource": row.try_get::<String>("", "resource").unwrap_or_default(),
                "action": row.try_get::<String>("", "action").unwrap_or_default(),
            }));
        }
        let total_count = data_rows.len() as u64;

        Ok(ReportDataset {
            report_code: "system.permissions".into(),
            report_name: "Roles & Permissions Matrix".into(),
            report_name_ar: "مصفوفة الأدوار والصلاحيات".into(),
            org: org_context.clone(),
            parameter_summary: report_row_limit_summary(rows.len()),
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "8%",
                    Some(ColumnAlign::Center),
                ),
                col_def(
                    "role_name",
                    "Role",
                    "الدور",
                    ColumnDataType::Text,
                    "32%",
                    None,
                ),
                col_def(
                    "resource",
                    "Resource",
                    "المورد",
                    ColumnDataType::Text,
                    "35%",
                    None,
                ),
                col_def(
                    "action",
                    "Action",
                    "الصلاحية",
                    ColumnDataType::Text,
                    "25%",
                    Some(ColumnAlign::Center),
                ),
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }
}

use crate::reporting::sanitize_path_segment;
use crate::repositories::{
    academic_repos::AcademicRepoImpl, assessment_repos::AssessmentRepoImpl,
    calendar_repos::CalendarRepoImpl, employee_repo::EmployeeRepoImpl, org_repo::OrgRepoImpl,
    settings_repo::SettingsRepoImpl, student_repos::StudentRepoImpl,
};
use chrono::{Datelike, NaiveDate, Utc};
use orbis_app::ports::repositories::{
    AcademicCalendarRepository, AcademicPeriodRepository, AssessmentSchemeRepository,
    EmployeeRepository, OrganizationRepository, SectionRepository, SectionSubjectRepository,
    SettingsRepository, StudentRepository, SubjectRepository,
};
use orbis_domain::queries::filters::{PaginationParams, StudentFilter};

fn grade_sheet_assessment_widths(component_count: usize) -> Vec<f64> {
    if component_count == 0 {
        return Vec::new();
    }

    vec![40.0 / component_count as f64; component_count]
}

#[cfg(test)]
mod grade_sheet_layout_tests {
    use super::grade_sheet_assessment_widths;

    #[test]
    fn assessment_columns_share_their_width_budget_equally() {
        for component_count in [1, 3, 5, 8] {
            let widths = grade_sheet_assessment_widths(component_count);
            assert_eq!(widths.len(), component_count);
            assert!(widths.iter().all(|width| (*width - widths[0]).abs() < 1e-9));
            assert!((widths.iter().sum::<f64>() - 40.0).abs() < 1e-9);
        }
        assert!(grade_sheet_assessment_widths(0).is_empty());
    }
}

struct ManualRosterProvider {
    key: &'static str,
    org_repo: OrgRepoImpl,
    calendar_repo: CalendarRepoImpl,
    academic_repo: AcademicRepoImpl,
    assessment_repo: AssessmentRepoImpl,
    employee_repo: EmployeeRepoImpl,
    settings_repo: SettingsRepoImpl,
    student_repo: StudentRepoImpl,
}

#[async_trait]
impl ReportDataProvider for ManualRosterProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        match self.key {
            "academic.teacher_manual_grade_sheet" => {
                report_code == "rep.academic.teacher-manual-grade-sheet"
            }
            "attendance.manual_register" => report_code == "rep.attendance.manual-register",
            _ => false,
        }
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        let mut effective_params = parameters.clone();
        if parse_uuid_param(&effective_params, "period_id")?.is_none() {
            let default_period = resolve_default_period_id(&self.calendar_repo, org_id).await?;
            effective_params.insert(
                "period_id".into(),
                ParamValue::Id(default_period.to_string()),
            );
        }
        let ctx = orbis_app::context::RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: Uuid::new_v4().to_string(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let scope = ExtractionScope::from_legacy_params(&effective_params);
        let resolved =
            crate::reporting::scope_resolver::DbScopeResolver::new(self.academic_repo.db.clone())
                .resolve_scope(&ctx, &scope)
                .await?;
        let docs = match self
            .fetch_documents(&ctx, &resolved, org_context, &effective_params, locale)
            .await
        {
            Ok(docs) => docs,
            Err(DomainError::Validation(msg))
                if msg.contains("No active subject assignments") || msg.contains("No students") =>
            {
                Vec::new()
            }
            Err(err) => return Err(err),
        };

        let is_grade_sheet = self.key == "academic.teacher_manual_grade_sheet";
        let mut data_rows = Vec::new();
        let mut seq = 0u64;
        for doc in &docs {
            let sheet = &doc.context_data["sheet"];
            let section_name = sheet["sectionName"].as_str().unwrap_or_default();
            let subject_name = sheet["subjectName"].as_str().unwrap_or_default();
            let teacher_name = sheet["teacherName"].as_str().unwrap_or_default();
            let period_name = sheet["periodName"].as_str().unwrap_or_default();
            if let Some(rows) = doc.context_data["rows"].as_array() {
                for row in rows {
                    seq += 1;
                    let mut obj = serde_json::json!({
                        "seq": seq,
                        "student_number": row["studentNumber"].as_str().unwrap_or_default(),
                        "student_name": row["studentName"].as_str().unwrap_or_default(),
                        "section_name": section_name,
                        "period_name": period_name,
                    });
                    if is_grade_sheet {
                        obj["subject_name"] = serde_json::json!(subject_name);
                        obj["teacher_name"] = serde_json::json!(teacher_name);
                    }
                    data_rows.push(obj);
                }
            }
        }
        let total_count = data_rows.len() as u64;
        let mut columns = vec![
            col_def(
                "seq",
                "#",
                "#",
                ColumnDataType::Sequence,
                "6%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "student_number",
                "Student #",
                "الرقم الأكاديمي",
                ColumnDataType::Text,
                "15%",
                Some(ColumnAlign::Center),
            ),
            col_def(
                "student_name",
                "Student",
                "اسم الطالب",
                ColumnDataType::Text,
                "30%",
                None,
            ),
            col_def(
                "section_name",
                "Section",
                "الشعبة",
                ColumnDataType::Text,
                "16%",
                None,
            ),
        ];
        if is_grade_sheet {
            columns.push(col_def(
                "subject_name",
                "Subject",
                "المادة",
                ColumnDataType::Text,
                "17%",
                None,
            ));
            columns.push(col_def(
                "teacher_name",
                "Teacher",
                "المعلم",
                ColumnDataType::Text,
                "16%",
                None,
            ));
        } else {
            columns.push(col_def(
                "period_name",
                "Period",
                "الفترة",
                ColumnDataType::Text,
                "33%",
                None,
            ));
        }

        Ok(ReportDataset {
            report_code: self.key.into(),
            report_name: if is_grade_sheet {
                "Teacher Manual Grade Sheet"
            } else {
                "Manual Attendance Register"
            }
            .into(),
            report_name_ar: if is_grade_sheet {
                "كشف الدرجات اليدوي للمعلم"
            } else {
                "سجل الحضور والغياب اليدوي"
            }
            .into(),
            org: org_context.clone(),
            parameter_summary: Vec::new(),
            columns,
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }

    async fn fetch_documents(
        &self,
        _ctx: &orbis_app::context::RequestContext,
        scope: &ResolvedScope,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<Vec<PrintDocumentData>, DomainError> {
        let value = |key| parameters.get(key).and_then(ParamValue::as_str);
        let mut selected = scope.clone();
        if let Some(student_id) = parse_uuid_param(parameters, "roster_student_id")? {
            if !selected.student_ids.is_empty() && !selected.student_ids.contains(&student_id) {
                return Ok(Vec::new());
            }
            selected.student_ids = vec![student_id];
        }
        let period_id = parse_uuid_param(parameters, "period_id")?;
        match self.key {
            "academic.teacher_manual_grade_sheet" => {
                let period = period_id
                    .ok_or_else(|| DomainError::Validation("period_id is required".into()))?;
                self.teacher_grade_documents(
                    &selected,
                    org_context,
                    period,
                    TeacherSheetSelection {
                        subject_id: parse_uuid_param(parameters, "subject_id")?,
                        teacher_id: parse_uuid_param(parameters, "teacher_id")?,
                        section_subject_id: parse_uuid_param(parameters, "section_subject_id")?,
                    },
                    value("group_by"),
                    locale.is_rtl(),
                )
                .await
            }
            _ => {
                self.attendance_documents(
                    &selected,
                    org_context,
                    period_id,
                    value("cadence"),
                    value("month"),
                    value("week_start"),
                    locale.is_rtl(),
                )
                .await
            }
        }
    }
}

struct ScopedStudentRow {
    index: usize,
    student_number: String,
    full_name: String,
}

async fn load_sheet_students(
    repository: &dyn StudentRepository,
    scope: &ResolvedScope,
    section_id: Uuid,
    period_id: Option<Uuid>,
    sort_criteria: &[orbis_domain::entities::settings::StudentSortCriterion],
    is_ar: bool,
) -> Result<Vec<ScopedStudentRow>, DomainError> {
    let mut students = Vec::new();
    let mut page = 1;
    loop {
        let result = repository
            .list(
                scope.org_id,
                StudentFilter {
                    period_id,
                    section_id: Some(section_id),
                    sort_criteria: Some(sort_criteria.to_vec()),
                    pagination: Some(PaginationParams {
                        page: Some(page),
                        page_size: Some(PaginationParams::MAX_PAGE_SIZE),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await?;
        for detail in result.items {
            if !scope.student_ids.is_empty() && !scope.student_ids.contains(&detail.student.id) {
                continue;
            }
            let mut full_name = if is_ar {
                detail
                    .person
                    .full_name_ar()
                    .unwrap_or_else(|| detail.person.full_name())
            } else {
                detail.person.full_name()
            };
            if full_name.is_empty() {
                full_name.clone_from(&detail.student.student_number);
            }
            students.push(ScopedStudentRow {
                index: students.len() + 1,
                student_number: detail.student.student_number,
                full_name,
            });
        }
        if page >= result.total_pages {
            return Ok(students);
        }
        page += 1;
    }
}

struct TeacherSheetSelection {
    subject_id: Option<Uuid>,
    teacher_id: Option<Uuid>,
    section_subject_id: Option<Uuid>,
}

impl TeacherSheetSelection {
    fn matches(&self, offering: &orbis_domain::entities::section_subject::SectionSubject) -> bool {
        self.subject_id.is_none_or(|id| offering.subject_id == id)
            && self
                .teacher_id
                .is_none_or(|id| offering.instructor_id == Some(id))
            && self.section_subject_id.is_none_or(|id| offering.id == id)
    }
}

impl ManualRosterProvider {
    async fn teacher_grade_documents(
        &self,
        resolved: &ResolvedScope,
        org_context: &OrgReportContext,
        period_id: Uuid,
        selection: TeacherSheetSelection,
        group_by: Option<&str>,
        is_ar: bool,
    ) -> Result<Vec<PrintDocumentData>, DomainError> {
        use rust_decimal::prelude::ToPrimitive;

        let org_json = docforge_org_context(org_context)?;
        let org_id = resolved.org_id;
        let group_by_section = group_by == Some("section");

        let _org = self
            .org_repo
            .find_by_id(org_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        let period = AcademicPeriodRepository::find_by_id(&self.calendar_repo, period_id)
            .await?
            .filter(|period| period.org_id == org_id)
            .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?;
        let year =
            AcademicCalendarRepository::find_by_id(&self.calendar_repo, period.year_id).await?;

        let allowed_sections: std::collections::HashSet<Uuid> =
            resolved.section_ids.iter().copied().collect();
        let sections = SectionRepository::find_by_org(&self.academic_repo, org_id).await?;
        let section_by_id: HashMap<Uuid, _> = sections
            .into_iter()
            .filter(|s| allowed_sections.contains(&s.id))
            .map(|s| (s.id, s))
            .collect();

        let subjects = SubjectRepository::find_by_org(&self.academic_repo, org_id).await?;
        let subject_by_id: HashMap<Uuid, _> = subjects.into_iter().map(|s| (s.id, s)).collect();
        let schemes = self.assessment_repo.find_by_org(org_id).await?;
        let scheme_by_id: HashMap<Uuid, _> = schemes.iter().map(|s| (s.id, s.clone())).collect();
        let default_scheme = schemes.iter().find(|s| s.is_default).cloned();

        let mut offerings = Vec::new();
        let mut remaining_sections = allowed_sections.clone();
        let mut visited = std::collections::HashSet::new();
        let mut roster_period = Some(period.clone());
        while let Some(candidate) = roster_period {
            if !visited.insert(candidate.id) || remaining_sections.is_empty() {
                break;
            }
            let matches: Vec<_> =
                SectionSubjectRepository::find_by_period(&self.academic_repo, candidate.id)
                    .await?
                    .into_iter()
                    .filter(|offering| remaining_sections.contains(&offering.section_id))
                    .collect();
            for offering in &matches {
                remaining_sections.remove(&offering.section_id);
            }
            offerings.extend(
                matches
                    .into_iter()
                    .filter(|offering| offering.is_active && selection.matches(offering)),
            );
            roster_period = match candidate.parent_id {
                Some(parent) => AcademicPeriodRepository::find_by_id(&self.calendar_repo, parent)
                    .await?
                    .filter(|parent| parent.org_id == org_id && parent.year_id == period.year_id),
                None => None,
            };
        }
        offerings.sort_by_key(|offering| (offering.section_id, offering.subject_id, offering.id));

        if offerings.is_empty() {
            return Err(DomainError::Validation(
                "No active subject assignments found for the selected scope/period".into(),
            ));
        }

        let year_name = year
            .as_ref()
            .map(|y| {
                if is_ar {
                    y.name_ar.clone().unwrap_or_else(|| y.name.clone())
                } else {
                    y.name.clone()
                }
            })
            .unwrap_or_default();
        let period_name = if is_ar {
            period
                .name_ar
                .clone()
                .unwrap_or_else(|| period.name.clone())
        } else {
            period.name.clone()
        };

        let mut teacher_names: HashMap<Uuid, String> = HashMap::new();
        let mut section_students_cache: HashMap<Uuid, Vec<ScopedStudentRow>> = HashMap::new();
        let mut artifacts = Vec::with_capacity(offerings.len());
        let sort_criteria = self
            .settings_repo
            .get_settings(org_id)
            .await?
            .student_sort
            .criteria();

        for offering in offerings {
            let Some(section) = section_by_id.get(&offering.section_id) else {
                continue;
            };
            let section_name = if is_ar {
                section
                    .name_ar
                    .clone()
                    .unwrap_or_else(|| section.name.clone())
            } else {
                section.name.clone()
            };
            let subject_name = subject_by_id
                .get(&offering.subject_id)
                .map(|s| {
                    if is_ar {
                        s.name_ar.clone().unwrap_or_else(|| s.name.clone())
                    } else {
                        s.name.clone()
                    }
                })
                .unwrap_or_else(|| offering.subject_id.to_string());

            let teacher_name = if let Some(tid) = offering.instructor_id {
                if let Some(cached) = teacher_names.get(&tid) {
                    cached.clone()
                } else {
                    let resolved_name = match self.employee_repo.find_detail_by_id(tid).await {
                        Ok(Some(emp)) => {
                            if is_ar {
                                emp.person
                                    .full_name_ar()
                                    .unwrap_or_else(|| emp.person.full_name().to_string())
                            } else {
                                emp.person.full_name().to_string()
                            }
                        }
                        _ => String::new(),
                    };
                    teacher_names.insert(tid, resolved_name.clone());
                    resolved_name
                }
            } else {
                String::new()
            };

            if !section_students_cache.contains_key(&section.id) {
                let loaded = load_sheet_students(
                    &self.student_repo,
                    resolved,
                    section.id,
                    Some(offering.period_id),
                    &sort_criteria,
                    is_ar,
                )
                .await?;
                section_students_cache.insert(section.id, loaded);
            }
            let students = &section_students_cache[&section.id];
            if students.is_empty() {
                continue;
            }

            let scheme = offering
                .scheme_id
                .and_then(|sid| scheme_by_id.get(&sid))
                .or(default_scheme.as_ref());
            let comps: Vec<_> = scheme
                .map(|s| s.components.iter().collect())
                .unwrap_or_default();

            let mut table_columns = vec![
                serde_json::json!({ "header": "#", "headerAr": "م", "field": "index", "width": "3%", "alignment": "center", "headerAlignment": "center" }),
                serde_json::json!({ "header": "Student Name", "headerAr": "اسم الطالب", "field": "studentName", "alignment": "start", "headerAlignment": "center" }),
                serde_json::json!({ "header": "Student No.", "headerAr": "الرقم الأكاديمي", "field": "studentNumber", "width": "16%", "alignment": "center", "headerAlignment": "center" }),
            ];
            let mut xlsx_headers = vec![
                "#".to_string(),
                if is_ar {
                    "اسم الطالب"
                } else {
                    "Student Name"
                }
                .to_string(),
                if is_ar {
                    "الرقم الأكاديمي"
                } else {
                    "Student No."
                }
                .to_string(),
            ];

            let component_widths = grade_sheet_assessment_widths(comps.len());
            let mut total_max: f64 = 0.0;
            for (comp, component_width) in comps.iter().zip(component_widths) {
                let label = if is_ar {
                    comp.name_ar.as_deref().unwrap_or(&comp.name)
                } else {
                    &comp.name
                };
                let max_num = comp.max_score.to_f64().unwrap_or(0.0);
                total_max += max_num;
                let comp_width = format!("{component_width:.3}%");
                let header_text = format!("{label} ({max_num})");
                table_columns.push(serde_json::json!({
                    "header": format!("{label}\n({max_num})"),
                    "headerAr": format!("{label}\n({max_num})"),
                    "field": format!("comp_{}", comp.code),
                    "width": comp_width,
                    "alignment": "center",
                    "headerAlignment": "center"
                }));
                xlsx_headers.push(header_text);
            }

            let total_header = if total_max > 0.0 {
                format!("{} ({total_max})", if is_ar { "المجموع" } else { "Total" })
            } else if is_ar {
                "المجموع".to_string()
            } else {
                "Total".to_string()
            };
            table_columns.push(serde_json::json!({
                "header": total_header.replace(" (", "\n("),
                "headerAr": total_header.replace(" (", "\n("),
                "field": "total",
                "width": "8%",
                "alignment": "center",
                "headerAlignment": "center"
            }));
            table_columns.push(serde_json::json!({
                "header": "Outcome",
                "headerAr": "المحصلة",
                "field": "outcome",
                "width": "8%",
                "alignment": "center",
                "headerAlignment": "center"
            }));
            table_columns.push(serde_json::json!({
                "header": "Notes",
                "headerAr": "الملاحظات",
                "field": "notes",
                "alignment": "start",
                "headerAlignment": "center"
            }));
            xlsx_headers.push(total_header);
            xlsx_headers.push(if is_ar { "المحصلة" } else { "Outcome" }.to_string());
            xlsx_headers.push(if is_ar { "الملاحظات" } else { "Notes" }.to_string());

            let doc_rows: Vec<serde_json::Value> = students
                .iter()
                .map(|s| {
                    let mut row = serde_json::json!({
                        "index": s.index,
                        "studentName": s.full_name,
                        "studentNumber": s.student_number,
                        "total": "",
                        "outcome": "",
                        "notes": ""
                    });
                    for component in &comps {
                        row[format!("comp_{}", component.code)] = "".into();
                    }
                    row
                })
                .collect();
            let xlsx_rows: Vec<Vec<String>> = students
                .iter()
                .map(|s| {
                    let mut r = vec![
                        s.index.to_string(),
                        s.full_name.clone(),
                        s.student_number.clone(),
                    ];
                    r.resize(xlsx_headers.len(), String::new());
                    r
                })
                .collect();

            let teacher_display = if teacher_name.is_empty() {
                "—".to_string()
            } else {
                teacher_name.clone()
            };
            let teacher_dir = sanitize_path_segment(
                if teacher_name.is_empty() {
                    if is_ar {
                        "بدون_معلم"
                    } else {
                        "Unassigned"
                    }
                } else {
                    &teacher_name
                },
                "teacher",
            );
            let sec_seg = sanitize_path_segment(&section_name, "section");
            let sub_seg = sanitize_path_segment(&subject_name, "subject");
            let (folder, filename_stem) = if group_by_section {
                (sec_seg, format!("{sub_seg} - {teacher_dir}"))
            } else {
                (teacher_dir, format!("{sec_seg} - {sub_seg}"))
            };

            artifacts.push(PrintDocumentData {
                folder,
                filename_stem,
                title: format!("{section_name} - {subject_name}"),
                subtitle: if is_ar {
                    format!("الفترة: {period_name} | الأستاذ: {teacher_display}")
                } else {
                    format!("Period: {period_name} | Teacher: {teacher_display}")
                },
                headers: xlsx_headers,
                rows: xlsx_rows,
                context_data: serde_json::json!({
                    "$org": org_json.clone(),
                    "AcademicCalendar": { "name": year_name },
                    "report": { "periodName": period_name },
                    "sheet": {
                        "sectionName": section_name,
                        "subjectName": subject_name,
                        "teacherName": teacher_display,
                    },
                    "tableColumns": table_columns,
                    "rows": doc_rows,
                }),
            });
        }

        Ok(artifacts)
    }

    async fn attendance_documents(
        &self,
        resolved: &ResolvedScope,
        org_context: &OrgReportContext,
        period_id: Option<Uuid>,
        cadence: Option<&str>,
        month: Option<&str>,
        week_start: Option<&str>,
        is_ar: bool,
    ) -> Result<Vec<PrintDocumentData>, DomainError> {
        let org_json = docforge_org_context(org_context)?;
        let org_id = resolved.org_id;
        let is_monthly = cadence == Some("monthly");

        let _org = self
            .org_repo
            .find_by_id(org_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        let period = if let Some(pid) = period_id {
            Some(
                AcademicPeriodRepository::find_by_id(&self.calendar_repo, pid)
                    .await?
                    .filter(|period| period.org_id == org_id)
                    .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?,
            )
        } else {
            None
        };
        let year = if let Some(p) = &period {
            AcademicCalendarRepository::find_by_id(&self.calendar_repo, p.year_id).await?
        } else {
            None
        };

        let allowed_sections: std::collections::HashSet<Uuid> =
            resolved.section_ids.iter().copied().collect();
        let mut sections = SectionRepository::find_by_org(&self.academic_repo, org_id).await?;
        sections.retain(|s| s.is_active && !s.is_deleted && (allowed_sections.contains(&s.id)));

        if sections.is_empty() {
            return Err(DomainError::Validation("No active sections found".into()));
        }

        let year_name = year
            .as_ref()
            .map(|y| {
                if is_ar {
                    y.name_ar.clone().unwrap_or_else(|| y.name.clone())
                } else {
                    y.name.clone()
                }
            })
            .unwrap_or_default();

        let today = Utc::now().date_naive();
        let (cadence_label, range_label, day_headers): (String, String, Vec<String>) = if is_monthly
        {
            let (yr, mo) = month
                .and_then(|m| {
                    let parts: Vec<&str> = m.split('-').collect();
                    if parts.len() == 2 {
                        Some((parts[0].parse::<i32>().ok()?, parts[1].parse::<u32>().ok()?))
                    } else {
                        None
                    }
                })
                .unwrap_or((today.year(), today.month()));
            let days_in_month = if mo == 12 {
                NaiveDate::from_ymd_opt(yr + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(yr, mo + 1, 1)
            }
            .and_then(|d| d.pred_opt())
            .map(|d| d.day())
            .unwrap_or(30);
            let headers = (1..=days_in_month).map(|d| d.to_string()).collect();
            (
                if is_ar {
                    "سجل التحضير الشهري"
                } else {
                    "Monthly Attendance Register"
                }
                .to_string(),
                format!("{yr:04}-{mo:02}"),
                headers,
            )
        } else {
            let start = week_start
                .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .unwrap_or(today);
            let end = start
                .checked_add_signed(chrono::Duration::days(5))
                .ok_or_else(|| {
                    DomainError::Validation(
                        "Attendance week exceeds the supported date range".into(),
                    )
                })?;
            let day_names = if is_ar {
                [
                    "الأحد",
                    "الاثنين",
                    "الثلاثاء",
                    "الأربعاء",
                    "الخميس",
                    "الجمعة",
                    "السبت",
                ]
            } else {
                ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
            };
            let first_day = start.weekday().num_days_from_sunday() as usize;
            let headers = (0..6)
                .map(|offset| day_names[(first_day + offset) % 7].to_owned())
                .collect();
            (
                if is_ar {
                    "سجل التحضير الأسبوعي"
                } else {
                    "Weekly Attendance Register"
                }
                .to_string(),
                format!("{} .. {}", start.format("%Y-%m-%d"), end.format("%Y-%m-%d")),
                headers,
            )
        };

        let mut table_columns = vec![
            serde_json::json!({ "header": "#", "headerAr": "م", "field": "index", "width": "4%", "alignment": "center" }),
            serde_json::json!({ "header": "Student Name", "headerAr": "اسم الطالب", "field": "studentName", "width": if is_monthly { "19%" } else { "26%" }, "alignment": "start" }),
        ];
        let mut xlsx_headers = vec![
            "#".to_string(),
            if is_ar {
                "اسم الطالب"
            } else {
                "Student Name"
            }
            .to_string(),
        ];

        let day_col_width = if is_monthly {
            format!("{:.1}%", 59.2 / day_headers.len().max(1) as f64)
        } else {
            "9%".to_string()
        };

        for (idx, dh) in day_headers.iter().enumerate() {
            table_columns.push(serde_json::json!({
                "header": dh,
                "headerAr": dh,
                "field": format!("d_{idx}"),
                "width": day_col_width,
                "alignment": "center"
            }));
            xlsx_headers.push(dh.clone());
        }

        let summary_cols: Vec<(&str, &str)> = if is_monthly {
            vec![
                ("ح", "P"),
                ("غ", "A"),
                ("م", "E"),
                ("ت", "L"),
                ("ملاحظات", "Notes"),
            ]
        } else {
            vec![("ملاحظات", "Notes")]
        };
        let sum_width = if is_monthly { "3.2%" } else { "16%" };
        for (i, (ar_h, en_h)) in summary_cols.iter().enumerate() {
            let lbl = if is_ar { *ar_h } else { *en_h };
            table_columns.push(serde_json::json!({
                "header": en_h,
                "headerAr": ar_h,
                "field": format!("sum_{i}"),
                "width": if i == summary_cols.len() - 1 && is_monthly { "5%" } else { sum_width },
                "alignment": "center"
            }));
            xlsx_headers.push(lbl.to_string());
        }

        let mut artifacts = Vec::with_capacity(sections.len());
        let sort_criteria = self
            .settings_repo
            .get_settings(org_id)
            .await?
            .student_sort
            .criteria();
        for section in sections {
            let section_name = if is_ar {
                section
                    .name_ar
                    .clone()
                    .unwrap_or_else(|| section.name.clone())
            } else {
                section.name.clone()
            };
            let students = load_sheet_students(
                &self.student_repo,
                resolved,
                section.id,
                period_id,
                &sort_criteria,
                is_ar,
            )
            .await?;
            if students.is_empty() {
                continue;
            }
            let student_count = students.len();

            let doc_rows: Vec<serde_json::Value> = students
                .iter()
                .map(|s| {
                    let mut row = serde_json::json!({
                        "index": s.index,
                        "studentName": s.full_name,
                        "studentNumber": s.student_number,
                    });
                    for column in table_columns.iter().skip(2) {
                        if let Some(field) = column["field"].as_str() {
                            row[field] = "".into();
                        }
                    }
                    row
                })
                .collect();
            let xlsx_rows: Vec<Vec<String>> = students
                .iter()
                .map(|s| {
                    let mut r = vec![s.index.to_string(), s.full_name.clone()];
                    r.resize(xlsx_headers.len(), String::new());
                    r
                })
                .collect();

            artifacts.push(PrintDocumentData {
                folder: String::new(),
                filename_stem: sanitize_path_segment(&section_name, "section"),
                title: format!("{cadence_label} - {section_name}"),
                subtitle: format!(
                    "{range_label} | {}: {student_count}",
                    if is_ar { "الطلاب" } else { "Students" }
                ),
                headers: xlsx_headers.clone(),
                rows: xlsx_rows,
                context_data: serde_json::json!({
                    "$org": org_json.clone(),
                    "AcademicCalendar": { "name": year_name },
                    "sheet": {
                        "sectionName": section_name,
                        "cadenceLabel": cadence_label,
                        "rangeLabel": range_label,
                        "advisorName": "—",
                        "studentCount": student_count,
                    },
                    "tableColumns": table_columns,
                    "rows": doc_rows,
                }),
            });
        }

        Ok(artifacts)
    }
}

struct SchedulePrintProvider {
    db: DatabaseConnection,
}

#[async_trait]
impl ReportDataProvider for SchedulePrintProvider {
    fn provider_key(&self) -> &str {
        "academic.class_schedule"
    }
    fn supports_report_code(&self, code: &str) -> bool {
        matches!(
            code,
            "rep.academic.master-timetable"
                | "rep.academic.teacher-weekly-schedule"
                | "rep.academic.room-occupancy-schedule"
        )
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org: &OrgReportContext,
        params: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        let mut effective_params = params.clone();
        if parse_uuid_param(&effective_params, "period_id")?.is_none() {
            let default_period = resolve_default_period_id(
                &CalendarRepoImpl {
                    db: self.db.clone(),
                },
                org_id,
            )
            .await?;
            effective_params.insert(
                "period_id".into(),
                ParamValue::Id(default_period.to_string()),
            );
        }
        let ctx = orbis_app::context::RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: Uuid::new_v4().to_string(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let scope = ExtractionScope::from_legacy_params(&effective_params);
        let resolved = crate::reporting::scope_resolver::DbScopeResolver::new(self.db.clone())
            .resolve_scope(&ctx, &scope)
            .await?;
        let docs = self
            .fetch_documents(&ctx, &resolved, org, &effective_params, locale)
            .await?;

        let mut data_rows = Vec::new();
        let mut seq = 0u64;
        if let Some(doc) = docs.first() {
            let day_map: HashMap<i64, String> = doc.context_data["weekdays"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|w| {
                            Some((
                                w["day"].as_i64()?,
                                w["label"].as_str().unwrap_or_default().to_string(),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let slot_map: HashMap<String, String> = doc.context_data["timeSlots"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| {
                            let id = s["id"].as_str()?.to_string();
                            let name = s["name"].as_str().unwrap_or_default();
                            let range = s["timeRange"].as_str().unwrap_or_default();
                            let label = if range.is_empty() {
                                name.to_string()
                            } else {
                                format!("{name} ({range})")
                            };
                            Some((id, label))
                        })
                        .collect()
                })
                .unwrap_or_default();

            if let Some(lessons) = doc.context_data["lessons"].as_array() {
                for lesson in lessons {
                    seq += 1;
                    let day_num = lesson["day"].as_i64().unwrap_or_default();
                    let day_label = day_map
                        .get(&day_num)
                        .cloned()
                        .unwrap_or_else(|| day_num.to_string());
                    let slot_id = lesson["slotId"].as_str().unwrap_or_default();
                    let slot_label = slot_map.get(slot_id).cloned().unwrap_or_default();
                    data_rows.push(serde_json::json!({
                        "seq": seq,
                        "day": day_label,
                        "slot": slot_label,
                        "class_name": lesson["class"].as_str().unwrap_or_default(),
                        "subject": lesson["subject"].as_str().unwrap_or_default(),
                        "teacher": lesson["teacher"].as_str().unwrap_or_default(),
                        "room": lesson["room"].as_str().unwrap_or_default(),
                    }));
                }
            }
        }
        let total_count = data_rows.len() as u64;
        Ok(ReportDataset {
            report_code: "academic.class_schedule".into(),
            report_name: "Timetable Schedule".into(),
            report_name_ar: "الجدول الدراسي".into(),
            org: org.clone(),
            parameter_summary: Vec::new(),
            columns: vec![
                col_def(
                    "seq",
                    "#",
                    "#",
                    ColumnDataType::Sequence,
                    "6%",
                    Some(ColumnAlign::Center),
                ),
                col_def("day", "Day", "اليوم", ColumnDataType::Text, "12%", None),
                col_def(
                    "slot",
                    "Period / Time",
                    "الحصة",
                    ColumnDataType::Text,
                    "18%",
                    None,
                ),
                col_def(
                    "class_name",
                    "Section",
                    "الشعبة",
                    ColumnDataType::Text,
                    "16%",
                    None,
                ),
                col_def(
                    "subject",
                    "Subject",
                    "المادة",
                    ColumnDataType::Text,
                    "18%",
                    None,
                ),
                col_def(
                    "teacher",
                    "Teacher",
                    "المعلم",
                    ColumnDataType::Text,
                    "16%",
                    None,
                ),
                col_def("room", "Room", "القاعة", ColumnDataType::Text, "14%", None),
            ],
            rows: data_rows,
            groups: None,
            aggregations: None,
            total_count,
            generated_at: chrono::Utc::now(),
            generated_by: None,
        })
    }

    async fn fetch_documents(
        &self,
        _ctx: &orbis_app::context::RequestContext,
        scope: &ResolvedScope,
        org: &OrgReportContext,
        params: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<Vec<PrintDocumentData>, DomainError> {
        use crate::repositories::scheduling_repos::SchedulingRepoImpl;
        use orbis_app::ports::repositories::{
            RoomRepository, ScheduledLessonRepository, TimeSlotRepository,
        };
        use std::collections::{BTreeMap, HashSet};

        let period_id = match parse_uuid_param(params, "period_id")? {
            Some(pid) => pid,
            None => {
                resolve_default_period_id(
                    &CalendarRepoImpl {
                        db: self.db.clone(),
                    },
                    scope.org_id,
                )
                .await?
            }
        };
        let section_id =
            parse_uuid_param(params, "section_id")?.or(parse_uuid_param(params, "class_id")?);
        let teacher_id = parse_uuid_param(params, "teacher_id")?;
        let room_id = parse_uuid_param(params, "room_id")?;
        let subject_id = parse_uuid_param(params, "subject_id")?;
        let period = AcademicPeriodRepository::find_by_id(
            &CalendarRepoImpl {
                db: self.db.clone(),
            },
            period_id,
        )
        .await?
        .filter(|period| period.org_id == scope.org_id)
        .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?;
        let academic = AcademicRepoImpl {
            db: self.db.clone(),
        };
        let scheduling = SchedulingRepoImpl {
            db: self.db.clone(),
        };
        let employees = EmployeeRepoImpl {
            db: self.db.clone(),
        };
        let (slots, offerings, lessons, sections, subjects, rooms) = tokio::try_join!(
            TimeSlotRepository::find_by_period(&scheduling, period_id),
            SectionSubjectRepository::find_by_period(&academic, period_id),
            ScheduledLessonRepository::find_by_period(&scheduling, period_id),
            SectionRepository::find_by_org(&academic, scope.org_id),
            SubjectRepository::find_by_org(&academic, scope.org_id),
            RoomRepository::find_by_org(&scheduling, scope.org_id),
        )?;
        let name = |name: &str, arabic: Option<&str>| {
            if locale.is_rtl() {
                arabic
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or(name)
                    .to_owned()
            } else {
                name.to_owned()
            }
        };
        let sections: HashMap<_, _> = sections
            .into_iter()
            .map(|item| (item.id, name(&item.name, item.name_ar.as_deref())))
            .collect();
        let subjects: HashMap<_, _> = subjects
            .into_iter()
            .map(|item| (item.id, name(&item.name, item.name_ar.as_deref())))
            .collect();
        let rooms: HashMap<_, _> = rooms
            .into_iter()
            .map(|item| (item.id, name(&item.name, item.name_ar.as_deref())))
            .collect();
        let allowed: HashSet<_> = scope.section_ids.iter().copied().collect();
        let offerings: HashMap<_, _> = offerings
            .into_iter()
            .filter(|offering| {
                offering.org_id == scope.org_id && allowed.contains(&offering.section_id)
            })
            .map(|offering| (offering.id, offering))
            .collect();
        let slot_days: HashMap<_, _> = slots
            .iter()
            .map(|slot| (slot.id, slot.day_of_week))
            .collect();
        let mut teacher_names = HashMap::new();
        let mut printable_lessons = Vec::new();
        let mut cells: HashMap<Uuid, Vec<String>> = HashMap::new();
        for lesson in lessons {
            let Some(offering) = offerings.get(&lesson.section_subject_id) else {
                continue;
            };
            let Some(day) = slot_days.get(&lesson.time_slot_id) else {
                continue;
            };
            let teacher = lesson.teacher_id.or(offering.instructor_id);
            if section_id.is_some_and(|id| id != offering.section_id)
                || subject_id.is_some_and(|id| id != offering.subject_id)
                || teacher_id.is_some_and(|id| Some(id) != teacher)
                || room_id.is_some_and(|id| Some(id) != lesson.room_id)
            {
                continue;
            }
            let teacher_name = if let Some(id) = teacher {
                if let std::collections::hash_map::Entry::Vacant(entry) = teacher_names.entry(id) {
                    let teacher = employees
                        .find_detail_by_id(id)
                        .await?
                        .filter(|detail| detail.employee.org_id == scope.org_id);
                    entry.insert(teacher.map_or_else(String::new, |detail| {
                        if locale.is_rtl() {
                            detail
                                .person
                                .full_name_ar()
                                .unwrap_or_else(|| detail.person.full_name())
                        } else {
                            detail.person.full_name()
                        }
                    }));
                }
                teacher_names[&id].as_str()
            } else {
                ""
            };
            let subject = subjects
                .get(&offering.subject_id)
                .map_or("", String::as_str);
            let section = sections
                .get(&offering.section_id)
                .map_or("", String::as_str);
            let room = lesson
                .room_id
                .and_then(|id| rooms.get(&id))
                .map_or("", String::as_str);
            let label = [
                Some(subject),
                teacher_id.is_none().then_some(teacher_name),
                section_id.is_none().then_some(section),
                room_id.is_none().then_some(room),
            ]
            .into_iter()
            .flatten()
            .filter(|label| !label.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            cells.entry(lesson.time_slot_id).or_default().push(label);
            printable_lessons.push(serde_json::json!({"subject":subject,"teacher":teacher_name,
                "class":section,"room":room,"day":day,"slotId":lesson.time_slot_id}));
        }
        let week_start = params
            .get("week_starts_on")
            .and_then(ParamValue::as_str)
            .and_then(|value| value.parse::<i16>().ok())
            .filter(|value| (1..=7).contains(value))
            .unwrap_or(1);
        let day_labels = if locale.is_rtl() {
            [
                "الأحد",
                "الاثنين",
                "الثلاثاء",
                "الأربعاء",
                "الخميس",
                "الجمعة",
                "السبت",
            ]
        } else {
            [
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
            ]
        };
        let days: HashSet<_> = slot_days.into_values().collect();
        let weekdays: Vec<_> = (0..7)
            .map(|offset| (week_start + offset - 1) % 7 + 1)
            .filter(|day| days.contains(day))
            .map(|day| serde_json::json!({"day":day,"label":day_labels[(day - 1) as usize]}))
            .collect();

        let mut table_columns = vec![serde_json::json!({
            "header": "Time slot", "headerAr": "الحصة / التوقيت", "field": "slotName",
            "width": "16%", "alignment": "center",
        })];
        let day_column_width = format!("{:.3}%", 84.0 / weekdays.len().max(1) as f64);
        for weekday in &weekdays {
            table_columns.push(serde_json::json!({
                "header": weekday["label"], "headerAr": weekday["label"],
                "field": format!("day_{}", weekday["day"]), "width": day_column_width,
                "alignment": "center",
            }));
        }

        let mut matrix = BTreeMap::new();
        let mut time_slots = Vec::new();
        for slot in slots {
            let range = format!(
                "{} - {}",
                slot.start_time.format("%H:%M"),
                slot.end_time.format("%H:%M")
            );
            let label = name(slot.name.as_deref().unwrap_or(""), slot.name_ar.as_deref());
            let label = if label.is_empty() {
                format!("P{}", slot.slot_index)
            } else {
                label
            };
            let row = matrix.entry((slot.slot_index, slot.start_time, slot.end_time)).or_insert_with(|| {
                let mut row = serde_json::json!({"slotName":format!("{label} ({range})"), "timeRange":range});
                for day in &days { row[format!("day_{day}")] = "—".into(); }
                row
            });
            let cell = if slot.is_break {
                label.clone()
            } else {
                cells
                    .remove(&slot.id)
                    .map_or_else(|| "—".to_owned(), |entries| entries.join(" / "))
            };
            row[format!("day_{}", slot.day_of_week)] = cell.into();
            time_slots.push(serde_json::json!({"id":slot.id,"name":label,"timeRange":range,"isBreak":slot.is_break}));
        }
        let title = section_id
            .and_then(|id| sections.get(&id))
            .or_else(|| teacher_id.and_then(|id| teacher_names.get(&id)))
            .or_else(|| room_id.and_then(|id| rooms.get(&id)))
            .or_else(|| subject_id.and_then(|id| subjects.get(&id)))
            .cloned()
            .unwrap_or_else(|| {
                if locale.is_rtl() {
                    "جدول الحصص".into()
                } else {
                    "Timetable".into()
                }
            });
        let view = if section_id.is_some() {
            "class"
        } else if teacher_id.is_some() {
            "teacher"
        } else if room_id.is_some() {
            "room"
        } else if subject_id.is_some() {
            "subject"
        } else {
            "master"
        };
        Ok(vec![print_context(
            title.clone(),
            serde_json::json!({
                "$org":docforge_org_context(org)?,
                "schedule":{"title":title,"periodName":name(&period.name, period.name_ar.as_deref()),
                    "exportType":view,"date":Utc::now().date_naive(),"totalSlots":time_slots.len(),"totalDays":weekdays.len()},
                "weekdays":weekdays,"timeSlots":time_slots,"tableColumns":table_columns,"matrix":matrix.into_values().collect::<Vec<_>>(),
                "lessons":printable_lessons,
            }),
        )])
    }
}

pub fn register_default_providers(
    registry: &mut InMemoryDataProviderRegistry,
    db: DatabaseConnection,
) {
    registry.register_provider(Box::new(StudentIdentityPrintProvider { db: db.clone() }));
    registry.register_provider(Box::new(SchedulePrintProvider { db: db.clone() }));
    for source in &orbis_domain::entities::docforge_schema::ROSTER_SOURCES {
        registry.register_provider(Box::new(ManualRosterProvider {
            key: source.key,
            org_repo: OrgRepoImpl { db: db.clone() },
            calendar_repo: CalendarRepoImpl { db: db.clone() },
            academic_repo: AcademicRepoImpl { db: db.clone() },
            assessment_repo: AssessmentRepoImpl { db: db.clone() },
            employee_repo: EmployeeRepoImpl { db: db.clone() },
            settings_repo: SettingsRepoImpl { db: db.clone() },
            student_repo: StudentRepoImpl { db: db.clone() },
        }));
    }
    registry.register_provider(Box::new(SecretNumberReportDataProvider {
        db: db.clone(),
        key: "exam.secret_marking_roster",
        reveal_identity: false,
    }));
    registry.register_provider(Box::new(SecretNumberReportDataProvider {
        db: db.clone(),
        key: "exam.secret_mapping",
        reveal_identity: true,
    }));
    for key in [
        "finance.student_ar",
        "finance.aged_receivables",
        "finance.installments",
        "finance.cash_collection",
        "finance.trial_balance",
        "finance.income_statement",
        "finance.balance_sheet",
        "finance.general_ledger",
        "finance.journal_entries",
        "finance.expenses",
        "finance.vat_summary",
        "finance.cost_center_summary",
    ] {
        registry.register_provider(Box::new(FinanceReportDataProvider {
            db: db.clone(),
            key,
        }));
    }
    registry.register_provider(Box::new(FeeCollectionDataProvider { db: db.clone() }));
    registry.register_provider(Box::new(StudentListDataProvider { db: db.clone() }));
    registry.register_provider(Box::new(AdmissionPipelineReportDataProvider {
        db: db.clone(),
    }));
    registry.register_provider(Box::new(ArchivedDocumentsReportDataProvider {
        db: db.clone(),
    }));
    for key in ["students.transfer_log", "students.withdrawal_log"] {
        registry.register_provider(Box::new(StudentLifecycleReportDataProvider {
            db: db.clone(),
            key,
        }));
    }
    registry.register_provider(Box::new(TermResultDataProvider { db: db.clone() }));
    registry.register_provider(Box::new(AnnualResultDataProvider { db: db.clone() }));
    registry.register_provider(Box::new(ExamSeatingPlanDataProvider { db: db.clone() }));
    for key in [
        "control.committee_distribution",
        "control.committee_door_roster",
        "control.committee_door_sign",
        "control.secret_handover",
        "control.secret_grade_sheet",
        "control.detailed_grade_sheet",
        "control.exam_schedule",
        "control.reconciliation_audit",
    ] {
        registry.register_provider(Box::new(
            super::control_report_provider::ControlReportDataProvider {
                db: db.clone(),
                key,
            },
        ));
    }
    for key in ["exam.proctor_roster", "exam.unattended_log"] {
        registry.register_provider(Box::new(ExamOperationsReportDataProvider {
            db: db.clone(),
            key,
        }));
    }
    for (key, report_code, report_name, report_name_ar, opening_form) in [
        (
            "exam.envelope_opening_form",
            "rep.exam.envelope-opening-form",
            "Exam Paper Envelope Opening Form",
            "استمارة فتح مظروف أوراق الاختبار",
            true,
        ),
        (
            "exam.envelope_closing_form",
            "rep.exam.envelope-closing-form",
            "Exam Answer Envelope Closing Form",
            "استمارة إغلاق مظروف إجابات الاختبار",
            false,
        ),
    ] {
        registry.register_provider(Box::new(ExamEnvelopeFormDataProvider {
            db: db.clone(),
            key,
            report_code,
            report_name,
            report_name_ar,
            opening_form,
        }));
    }
    registry.register_provider(Box::new(ExamAttendanceSheetDataProvider { db: db.clone() }));
    registry.register_provider(Box::new(PaymentReceiptDataProvider { db: db.clone() }));
    registry.register_provider(Box::new(StudentStatementDataProvider { db: db.clone() }));
    registry.register_provider(Box::new(AcademicCertificateDataProvider { db: db.clone() }));
    for key in [
        "attendance.daily_absence",
        "attendance.monthly_summary",
        "attendance.chronic_truancy",
        "attendance.teacher_log",
    ] {
        registry.register_provider(Box::new(AttendanceReportDataProvider {
            db: db.clone(),
            key,
        }));
    }
    for key in ["behavior.incident_log", "behavior.positive_merits"] {
        registry.register_provider(Box::new(BehaviorReportDataProvider {
            db: db.clone(),
            key,
        }));
    }
    registry.register_provider(Box::new(AdminFacilitiesDataProvider { db: db.clone() }));
    for key in [
        "hr.faculty_list",
        "hr.contracts",
        "hr.leave_balance",
        "hr.payroll",
    ] {
        registry.register_provider(Box::new(HrEmployeesDataProvider {
            db: db.clone(),
            key,
        }));
    }
    registry.register_provider(Box::new(SystemAuditTrailDataProvider { db: db.clone() }));
    registry.register_provider(Box::new(SystemAutopilotLogDataProvider { db: db.clone() }));
    registry.register_provider(Box::new(SystemPermissionsDataProvider { db }));
}

async fn resolve_user_display_name(
    db: &sea_orm::DatabaseConnection,
    user_id: Option<Uuid>,
    rtl: bool,
) -> String {
    use sea_orm::{ConnectionTrait, Statement};
    let Some(uid) = user_id else {
        return String::new();
    };
    let sql = if rtl {
        "SELECT COALESCE(
            NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''),
            NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''),
            p.display_name, u.email, ''
        ) AS full_name
        FROM users u LEFT JOIN persons p ON p.id = u.person_id WHERE u.id = $1 LIMIT 1"
    } else {
        "SELECT COALESCE(
            NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''),
            NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''),
            p.display_name, u.email, ''
        ) AS full_name
        FROM users u LEFT JOIN persons p ON p.id = u.person_id WHERE u.id = $1 LIMIT 1"
    };
    db.query_one(Statement::from_sql_and_values(
        db.get_database_backend(),
        sql,
        vec![uid.into()],
    ))
    .await
    .ok()
    .flatten()
    .and_then(|row| row.try_get::<String>("", "full_name").ok())
    .unwrap_or_default()
}

async fn resolve_payment_checkout_url(
    db: &sea_orm::DatabaseConnection,
    payment_id: Uuid,
) -> Option<String> {
    use sea_orm::{ConnectionTrait, Statement};
    let correlation_id = format!("guardian-checkout-{payment_id}");
    db.query_one(Statement::from_sql_and_values(
        db.get_database_backend(),
        "SELECT action_route FROM notifications WHERE correlation_id = $1 AND action_route IS NOT NULL ORDER BY created_at DESC LIMIT 1",
        vec![correlation_id.into()],
    ))
    .await
    .ok()
    .flatten()
    .and_then(|row| row.try_get::<Option<String>>("", "action_route").ok().flatten())
    .filter(|u| !u.trim().is_empty())
}

#[cfg(test)]
mod student_print_tests {
    use super::student_document_contexts;
    use crate::models::{enrollment, person, section, student};
    use sea_orm::{ActiveModelTrait, ConnectionTrait, Database, Schema, Set};
    use uuid::Uuid;

    #[tokio::test]
    async fn sqlite_print_reads_updated_names_in_selection_order() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        db.execute_unprepared("PRAGMA foreign_keys = OFF")
            .await
            .unwrap();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(person::Entity),
            schema.create_table_from_entity(student::Entity),
            schema.create_table_from_entity(enrollment::Entity),
            schema.create_table_from_entity(section::Entity),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let org_id = Uuid::new_v4();
        let now = chrono::Utc::now();
        let mut students = Vec::new();
        for index in 0..101 {
            let person = person::ActiveModel {
                id: Set(Uuid::new_v4()),
                org_id: Set(Some(org_id)),
                first_name: Set(format!("Student {index}")),
                last_name: Set("Surname".into()),
                first_name_ar: Set(Some("أحمد".into())),
                last_name_ar: Set(Some("محمد".into())),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
            let id = Uuid::new_v4();
            student::ActiveModel {
                id: Set(id),
                org_id: Set(org_id),
                person_id: Set(person.id),
                student_number: Set(format!("S-{index}")),
                status: Set("active".into()),
                standing: Set("good".into()),
                admitted_at: Set(now),
                is_deleted: Set(false),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
            students.push((id, person));
        }

        let ids: Vec<_> = students.iter().rev().map(|(id, _)| *id).collect();
        let records = student_document_contexts(&db, org_id, &ids, true, None)
            .await
            .unwrap();
        assert_eq!(records.len(), 101);
        assert_eq!(records[0]["student"]["studentNumber"], "S-100");
        assert_eq!(records[0]["student"]["nameAr"], "أحمد محمد");
        assert_eq!(records[100]["student"]["name"], "أحمد محمد");

        let (_, _, _, _, _, _, _, template) =
            crate::repositories::template_catalog::get_master_template_definitions()
                .into_iter()
                .find(|definition| definition.0 == "administration.student-id-card")
                .unwrap();
        let template = serde_json::from_value(template).unwrap();
        let config = serde_json::from_value(serde_json::json!({
            "sheetSize": { "type": "Legal" },
            "sheetMargins": { "top": 8, "bottom": 8, "left": 8, "right": 8 },
            "templateWidthMm": 85.6, "templateHeightMm": 54,
            "forcedGrid": { "columns": 2, "rows": 2 },
            "scaleToFit": true
        }))
        .unwrap();
        let started = std::time::Instant::now();
        let pdf = docforge_engine::render::multi_up_renderer::render_multi_up(
            &template, &records, &config, None,
        )
        .unwrap();
        assert_eq!(pdf.page_count, 26);
        assert!(pdf.bytes.starts_with(b"%PDF"));
        eprintln!("Rendered 101 student cards in {:?}", started.elapsed());

        let mut person: person::ActiveModel = students.pop().unwrap().1.into();
        person.middle_name_ar = Set(Some("علي".into()));
        person.update(&db).await.unwrap();
        let records = student_document_contexts(&db, org_id, &ids, true, None)
            .await
            .unwrap();
        assert_eq!(records[0]["student"]["nameAr"], "أحمد علي محمد");
        assert!(
            student_document_contexts(&db, org_id, &ids, true, Some(&[]))
                .await
                .unwrap()
                .is_empty()
        );
    }
}
