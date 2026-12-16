//! Unified rendering & packaging pipeline (`PDF` via DocForge, `XLSX`, `CSV`, and `ZIP`).

use docforge_engine::layout::engine::LayoutEngine;
use docforge_engine::model::document::{Orientation, TemplateDocument};
use docforge_engine::model::nodes::{TablePropsWrapper, TemplateNode};
use docforge_engine::render::font_cache::FontCache;
use docforge_engine::render::pdf_renderer::{PdfRenderConfig, render_to_pdf};
use docforge_engine::render::types::LayoutResult;
use orbis_domain::entities::report::{BundleMode, OutputFormat};
use orbis_domain::errors::DomainError;
use std::collections::HashSet;
use std::io::{Cursor, Write};
use zip::write::FileOptions;
use zip::{CompressionMethod, ZipWriter};

pub use orbis_domain::entities::report::PrintDocumentData as SheetArtifact;

#[derive(Debug, Clone)]
pub struct RenderedOutput {
    pub bytes: Vec<u8>,
    pub content_type: &'static str,
    pub filename: String,
}

pub fn sanitize_path_segment(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => ' ',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn col_letter(mut idx: usize) -> String {
    let mut letters = Vec::new();
    loop {
        let rem = idx % 26;
        letters.push((b'A' + rem as u8) as char);
        if idx < 26 {
            break;
        }
        idx = idx / 26 - 1;
    }
    letters.into_iter().rev().collect()
}

/// Generates a clean, RTL-aware `.xlsx` workbook in memory using `zip::ZipWriter`.
pub fn build_rtl_xlsx(
    title: &str,
    subtitle: &str,
    headers: &[String],
    rows: &[Vec<String>],
    is_ar: bool,
) -> Result<Vec<u8>, DomainError> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = FileOptions::<'_, '_, ()>::default().compression_method(CompressionMethod::Deflated);

    let write_entry =
        |arc: &mut ZipWriter<Cursor<Vec<u8>>>, name: &str, body: &str| -> Result<(), DomainError> {
            arc.start_file(name, opts)
                .map_err(|e| DomainError::Internal(format!("XLSX zip error: {e}")))?;
            arc.write_all(body.as_bytes())
                .map_err(|e| DomainError::Internal(format!("XLSX write error: {e}")))?;
            Ok(())
        };

    write_entry(
        &mut archive,
        "[Content_Types].xml",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#,
    )?;

    write_entry(
        &mut archive,
        "_rels/.rels",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#,
    )?;

    write_entry(
        &mut archive,
        "xl/_rels/workbook.xml.rels",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#,
    )?;

    write_entry(
        &mut archive,
        "xl/workbook.xml",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="Sheet1" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>"#,
    )?;

    write_entry(
        &mut archive,
        "xl/styles.xml",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <fonts count="3">
    <font><sz val="11"/><name val="Arial"/></font>
    <font><b/><sz val="13"/><color rgb="FF0F172A"/><name val="Arial"/></font>
    <font><b/><sz val="10"/><color rgb="FF0F172A"/><name val="Arial"/></font>
  </fonts>
  <fills count="3">
    <fill><patternFill patternType="none"/></fill>
    <fill><patternFill patternType="gray125"/></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FFE2E8F0"/></patternFill></fill>
  </fills>
  <borders count="2">
    <border><left/><right/><top/><bottom/><diagonal/></border>
    <border>
      <left style="thin"><color rgb="FFCBD5E1"/></left>
      <right style="thin"><color rgb="FFCBD5E1"/></right>
      <top style="thin"><color rgb="FFCBD5E1"/></top>
      <bottom style="thin"><color rgb="FFCBD5E1"/></bottom>
      <diagonal/>
    </border>
  </borders>
  <cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
  <cellXfs count="4">
    <xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1"><alignment horizontal="center" vertical="center"/></xf>
    <xf numFmtId="0" fontId="1" fillId="0" borderId="0"><alignment horizontal="center" vertical="center"/></xf>
    <xf numFmtId="0" fontId="2" fillId="2" borderId="1" applyFont="1" applyFill="1" applyBorder="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>
    <xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1"><alignment horizontal="right" vertical="center"/></xf>
  </cellXfs>
</styleSheet>"#,
    )?;

    let col_count = headers.len().max(1);
    let last_col = col_letter(col_count - 1);
    let rtl_attr = if is_ar { " rightToLeft=\"1\"" } else { "" };

    let mut sheet = String::with_capacity(4096);
    sheet.push_str(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#);
    sheet.push_str(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
    );
    sheet.push_str(&format!(
        r#"<sheetViews><sheetView tabSelected="1" workbookViewId="0"{rtl_attr}/></sheetViews>"#
    ));
    sheet.push_str("<cols>");
    for (i, h) in headers.iter().enumerate() {
        let idx = i + 1;
        let width = if i == 0 {
            5
        } else if i == 1 {
            28
        } else {
            (h.chars().count().clamp(6, 18)) + 3
        };
        sheet.push_str(&format!(
            r#"<col min="{idx}" max="{idx}" width="{width}" customWidth="1"/>"#
        ));
    }
    sheet.push_str("</cols><sheetData>");

    sheet.push_str(&format!(
        r#"<row r="1" ht="24" customHeight="1"><c r="A1" t="inlineStr" s="1"><is><t>{}</t></is></c></row>"#,
        xml_escape(title)
    ));
    sheet.push_str(&format!(
        r#"<row r="2" ht="18" customHeight="1"><c r="A2" t="inlineStr" s="1"><is><t>{}</t></is></c></row>"#,
        xml_escape(subtitle)
    ));

    sheet.push_str(r#"<row r="4" ht="24" customHeight="1">"#);
    for (ci, h) in headers.iter().enumerate() {
        let cell_ref = format!("{}4", col_letter(ci));
        sheet.push_str(&format!(
            r#"<c r="{cell_ref}" t="inlineStr" s="2"><is><t>{}</t></is></c>"#,
            xml_escape(h)
        ));
    }
    sheet.push_str("</row>");

    for (ri, row) in rows.iter().enumerate() {
        let excel_row = ri + 5;
        sheet.push_str(&format!(
            r#"<row r="{excel_row}" ht="20" customHeight="1">"#
        ));
        for ci in 0..col_count {
            let val = row.get(ci).map(String::as_str).unwrap_or("");
            let cell_ref = format!("{}{}", col_letter(ci), excel_row);
            let style = if ci == 1 { "3" } else { "0" };
            sheet.push_str(&format!(
                r#"<c r="{cell_ref}" t="inlineStr" s="{style}"><is><t>{}</t></is></c>"#,
                xml_escape(val)
            ));
        }
        sheet.push_str("</row>");
    }

    sheet.push_str("</sheetData>");
    if col_count > 1 {
        sheet.push_str(&format!(
            r#"<mergeCells count="2"><mergeCell ref="A1:{last_col}1"/><mergeCell ref="A2:{last_col}2"/></mergeCells>"#
        ));
    }
    sheet.push_str(
        r#"<pageSetup orientation="portrait" paperSize="9" fitToWidth="1" fitToHeight="0"/></worksheet>"#,
    );

    write_entry(&mut archive, "xl/worksheets/sheet1.xml", &sheet)?;
    let cursor = archive
        .finish()
        .map_err(|e| DomainError::Internal(format!("XLSX finalize error: {e}")))?;
    Ok(cursor.into_inner())
}

pub fn build_csv(headers: &[String], rows: &[Vec<String>]) -> Vec<u8> {
    let escape = |cell: &str| -> String {
        if cell.contains(',') || cell.contains('"') || cell.contains('\n') {
            format!("\"{}\"", cell.replace('"', "\"\""))
        } else {
            cell.to_string()
        }
    };
    let mut out = String::from("\u{FEFF}");
    out.push_str(
        &headers
            .iter()
            .map(|h| escape(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push('\n');
    for row in rows {
        out.push_str(&row.iter().map(|c| escape(c)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out.into_bytes()
}

pub fn package_zip(entries: Vec<(String, Vec<u8>)>) -> Result<Vec<u8>, DomainError> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let zip_opts =
        FileOptions::<'_, '_, ()>::default().compression_method(CompressionMethod::Deflated);
    let mut used_paths: HashSet<String> = HashSet::new();

    for (idx, (raw_path, bytes)) in entries.into_iter().enumerate() {
        let mut path = raw_path;
        if used_paths.contains(&path) {
            if let Some((stem, ext)) = path.rsplit_once('.') {
                path = format!("{stem} ({}).{ext}", idx + 1);
            } else {
                path = format!("{path} ({})", idx + 1);
            }
        }
        used_paths.insert(path.clone());
        archive
            .start_file(&path, zip_opts)
            .map_err(|e| DomainError::Internal(format!("ZIP entry error: {e}")))?;
        archive
            .write_all(&bytes)
            .map_err(|e| DomainError::Internal(format!("ZIP write error: {e}")))?;
    }

    let cursor = archive
        .finish()
        .map_err(|e| DomainError::Internal(format!("ZIP finalize error: {e}")))?;
    Ok(cursor.into_inner())
}

fn layout_sheet(
    engine: &LayoutEngine<'_>,
    doc: &TemplateDocument,
    item: &SheetArtifact,
) -> Result<LayoutResult, DomainError> {
    let max_rows_per_page = doc
        .pages
        .iter()
        .flat_map(|page| &page.children)
        .find_map(|node| {
            let TemplateNode::Table(table) = node else {
                return None;
            };
            if table.id != "tgs-register-grid" {
                return None;
            }
            let TablePropsWrapper::Typed(props) = &table.props else {
                return None;
            };
            let style = props.style.as_ref()?;
            let height = table.position.as_ref()?.height.as_ref()?.as_f64()?;
            let row_height = style.row_height?.max(1.0);
            let header_height = (style.header_font_size.unwrap_or(9.0) * 3.9
                + style.padding.unwrap_or(3.5) * 2.0)
                .max(row_height);
            let available = height * 72.0 / 25.4 - header_height;
            Some((available / row_height).floor().max(1.0) as usize)
        })
        .unwrap_or(match doc.meta.page_setup.orientation {
            Orientation::Portrait => 35,
            Orientation::Landscape => 22,
        });
    if let Some(rows_arr) = item.context_data.get("rows").and_then(|v| v.as_array())
        && rows_arr.len() > max_rows_per_page
    {
        let mut pages = Vec::new();
        for chunk in rows_arr.chunks(max_rows_per_page) {
            let mut chunk_ctx = item.context_data.clone();
            chunk_ctx["rows"] = serde_json::Value::Array(chunk.to_vec());
            let chunk_layout = engine
                .layout(doc, &chunk_ctx)
                .map_err(|e| DomainError::Internal(format!("DocForge layout error: {e}")))?;
            pages.extend(chunk_layout.pages);
        }
        Ok(LayoutResult { pages })
    } else {
        engine
            .layout(doc, &item.context_data)
            .map_err(|e| DomainError::Internal(format!("DocForge layout error: {e}")))
    }
}

/// Smart single-or-multi renderer:
/// - 1 artifact & `BundleMode::Auto` -> direct `.pdf` / `.xlsx` / `.csv`
/// - >1 artifacts or `BundleMode::Zip` -> organized `.zip`
pub fn render_artifacts(
    artifacts: &[SheetArtifact],
    format: OutputFormat,
    bundle: BundleMode,
    base_doc: Option<&TemplateDocument>,
    zip_filename: &str,
    is_ar: bool,
) -> Result<RenderedOutput, DomainError> {
    if artifacts.is_empty() {
        return Err(DomainError::Validation(
            "No artifacts to render for the selected scope".into(),
        ));
    }

    let ext = match format {
        OutputFormat::Pdf => "pdf",
        OutputFormat::Xlsx => "xlsx",
        OutputFormat::Csv => "csv",
        OutputFormat::Html => "html",
        OutputFormat::Json | OutputFormat::DataOnly => "json",
    };
    let mime = match format {
        OutputFormat::Pdf => "application/pdf",
        OutputFormat::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        OutputFormat::Csv => "text/csv; charset=utf-8",
        OutputFormat::Html => "text/html; charset=utf-8",
        OutputFormat::Json | OutputFormat::DataOnly => "application/json; charset=utf-8",
    };

    let fonts = if format == OutputFormat::Pdf {
        Some(FontCache::with_system_fonts())
    } else {
        None
    };

    if bundle == BundleMode::MergedPdf {
        let (Some(doc), Some(fonts)) = (base_doc, fonts.as_ref()) else {
            return Err(DomainError::Validation(
                "Merged output requires a PDF template".into(),
            ));
        };
        let engine = LayoutEngine::new(fonts);
        let mut pages = Vec::new();
        for item in artifacts {
            pages.extend(layout_sheet(&engine, doc, item)?.pages);
        }
        let title = artifacts[0].title.clone();
        let pdf = render_to_pdf(
            &LayoutResult { pages },
            fonts,
            &PdfRenderConfig {
                title: Some(title),
                ..Default::default()
            },
        )
        .map_err(|error| DomainError::Internal(format!("PDF render error: {error}")))?;
        return Ok(RenderedOutput {
            bytes: pdf.bytes,
            content_type: mime,
            filename: format!("{}.pdf", zip_filename.trim_end_matches(".zip")),
        });
    }

    let render_one = |item: &SheetArtifact| -> Result<Vec<u8>, DomainError> {
        match format {
            OutputFormat::Pdf => {
                let doc = base_doc.ok_or_else(|| {
                    DomainError::Internal("PDF rendering requires a TemplateDocument".into())
                })?;
                let fc = fonts.as_ref().expect("fonts initialized");
                let full_layout = layout_sheet(&LayoutEngine::new(fc), doc, item)?;
                let pdf = render_to_pdf(
                    &full_layout,
                    fc,
                    &PdfRenderConfig {
                        title: Some(item.title.clone()),
                        ..Default::default()
                    },
                )
                .map_err(|e| DomainError::Internal(format!("PDF render error: {e}")))?;
                Ok(pdf.bytes)
            }
            OutputFormat::Xlsx => build_rtl_xlsx(
                &item.title,
                &item.subtitle,
                &item.headers,
                &item.rows,
                is_ar,
            ),
            OutputFormat::Csv => Ok(build_csv(&item.headers, &item.rows)),
            OutputFormat::Html => Err(DomainError::Validation(
                "HTML output is handled by the Tera report renderer".into(),
            )),
            OutputFormat::Json | OutputFormat::DataOnly => serde_json::to_vec(&item.context_data)
                .map_err(|e| DomainError::Internal(format!("JSON serialize error: {e}"))),
        }
    };

    if artifacts.len() == 1 && bundle == BundleMode::Auto {
        let item = &artifacts[0];
        return Ok(RenderedOutput {
            bytes: render_one(item)?,
            content_type: mime,
            filename: format!("{}.{ext}", item.filename_stem),
        });
    }

    let mut zip_entries = Vec::with_capacity(artifacts.len());
    for item in artifacts {
        let bytes = render_one(item)?;
        let rel_path = if item.folder.is_empty() {
            format!("{}.{ext}", item.filename_stem)
        } else {
            format!("{}/{}.{ext}", item.folder, item.filename_stem)
        };
        zip_entries.push((rel_path, bytes));
    }

    Ok(RenderedOutput {
        bytes: package_zip(zip_entries)?,
        content_type: "application/zip",
        filename: zip_filename.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use zip::ZipArchive;

    #[tokio::test]
    async fn registered_rosters_print_one_teacher_subject_and_match_the_student_list() {
        use crate::adapters::report_adapter::{
            InMemoryDataProviderRegistry, register_default_providers,
        };
        use crate::models::{
            academic_calendar, academic_period, assessment_scheme, employee, enrollment, org_unit,
            organization, person, section, section_subject, student, subject,
        };
        use crate::repositories::student_repos::StudentRepoImpl;
        use orbis_app::ports::reporting::{DataProviderRegistry, ResolvedScope};
        use orbis_app::ports::repositories::StudentRepository;
        use orbis_domain::entities::report::{
            ExtractionScope, OrgReportContext, ParamValue, ReportLocale,
        };
        use orbis_domain::entities::settings::{
            OrganizationSettings, StudentSortDirection, StudentSortField,
        };
        use orbis_domain::queries::filters::StudentFilter;
        use sea_orm::{ActiveModelTrait, ConnectionTrait, Database, Schema, Set};
        use std::collections::HashMap;
        use uuid::Uuid;

        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = OFF")
            .await
            .unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(organization::Entity),
            schema.create_table_from_entity(org_unit::Entity),
            schema.create_table_from_entity(academic_calendar::Entity),
            schema.create_table_from_entity(academic_period::Entity),
            schema.create_table_from_entity(assessment_scheme::Entity),
            schema.create_table_from_entity(employee::Entity),
            schema.create_table_from_entity(enrollment::Entity),
            schema.create_table_from_entity(person::Entity),
            schema.create_table_from_entity(section::Entity),
            schema.create_table_from_entity(section_subject::Entity),
            schema.create_table_from_entity(student::Entity),
            schema.create_table_from_entity(subject::Entity),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }

        let now = chrono::Utc::now();
        let [
            org,
            period,
            class,
            other_class,
            teacher,
            other_teacher,
            math,
            science,
        ] = std::array::from_fn(|_| Uuid::new_v4());
        let mut settings = OrganizationSettings::default();
        settings.student_sort.field = StudentSortField::StudentNumber;
        settings.student_sort.direction = StudentSortDirection::Desc;
        organization::ActiveModel {
            id: Set(org),
            name: Set("Orbis Test".into()),
            slug: Set("roster-test".into()),
            institution_type: Set("school".into()),
            timezone: Set("UTC".into()),
            locale: Set("en".into()),
            is_active: Set(true),
            is_verified: Set(true),
            is_deleted: Set(false),
            is_hijri_enabled: Set(false),
            version: Set(1),
            settings: Set(Some(serde_json::to_value(&settings).unwrap())),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        academic_period::ActiveModel {
            id: Set(period),
            org_id: Set(org),
            calendar_id: Set(Uuid::new_v4()),
            period_type_id: Set(Uuid::new_v4()),
            name: Set("Term".into()),
            period_kind: Set("teaching".into()),
            is_enrollment_open: Set(true),
            is_grade_entry_open: Set(true),
            status: Set("active".into()),
            is_locked: Set(false),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let branch = Uuid::new_v4();
        let child = Uuid::new_v4();
        let sibling = Uuid::new_v4();
        for (id, path, parent) in [
            (branch, "A", None),
            (child, "A/1", Some(branch)),
            (sibling, "A2", None),
        ] {
            org_unit::ActiveModel {
                id: Set(id),
                org_id: Set(org),
                parent_id: Set(parent),
                path: Set(path.into()),
                depth: Set(i32::from(parent.is_some())),
                name: Set(path.into()),
                unit_type: Set("branch".into()),
                data_isolation: Set("none".into()),
                children_count: Set(0),
                descendant_count: Set(0),
                is_active: Set(true),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
        }
        for (id, name, unit) in [
            (class, "Section A", child),
            (other_class, "Section B", sibling),
        ] {
            section::ActiveModel {
                id: Set(id),
                org_id: Set(org),
                org_unit_id: Set(Some(unit)),
                section_type: Set("class".into()),
                code: Set(id.to_string()),
                name: Set(name.into()),
                level: Set(Some("1".into())),
                is_active: Set(true),
                is_deleted: Set(false),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
        }
        for (id, name) in [(math, "Mathematics"), (science, "Science")] {
            subject::ActiveModel {
                id: Set(id),
                org_id: Set(org),
                code: Set(id.to_string()),
                name: Set(name.into()),
                subject_type: Set("subject".into()),
                is_core: Set(true),
                is_elective: Set(false),
                is_lab_required: Set(false),
                is_active: Set(true),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
        }
        assessment_scheme::ActiveModel {
            id: Set(Uuid::new_v4()),
            org_id: Set(org),
            name: Set("Term marks".into()),
            max_score: Set(100.0),
            level: Set("term".into()),
            institution_scope: Set("school".into()),
            components_json: Set(serde_json::json!([
                { "code": "homework", "name": "Homework", "nameAr": "الواجبات", "maxScore": "20", "weight": "1", "sortOrder": 1, "isRequired": true },
                { "code": "participation", "name": "Participation", "nameAr": "المشاركة", "maxScore": "20", "weight": "1", "sortOrder": 2, "isRequired": true },
                { "code": "attendance", "name": "Attendance", "nameAr": "الحضور", "maxScore": "10", "weight": "1", "sortOrder": 3, "isRequired": true },
                { "code": "conduct", "name": "Conduct", "nameAr": "السلوك", "maxScore": "10", "weight": "1", "sortOrder": 4, "isRequired": true },
                { "code": "written", "name": "Written assessment", "nameAr": "الاختبار التحريري", "maxScore": "40", "weight": "1", "sortOrder": 5, "isRequired": true }
            ]).to_string()),
            is_default: Set(true),
            is_system: Set(false),
            policy_version: Set(1),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let teacher_person = Uuid::new_v4();
        person::ActiveModel {
            id: Set(teacher_person),
            org_id: Set(Some(org)),
            first_name: Set("Sam".into()),
            middle_name: Set(Some("Ahmad".into())),
            last_name: Set("Teacher".into()),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        employee::ActiveModel {
            id: Set(teacher),
            org_id: Set(org),
            person_id: Set(teacher_person),
            employee_number: Set("T1".into()),
            employee_type: Set("teacher".into()),
            hire_date: Set("2026-01-01".into()),
            status: Set("active".into()),
            employment_type: Set("full_time".into()),
            is_deleted: Set(false),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        for (section_id, subject_id, instructor_id) in [
            (class, math, teacher),
            (class, science, teacher),
            (other_class, math, other_teacher),
        ] {
            section_subject::ActiveModel {
                id: Set(Uuid::new_v4()),
                org_id: Set(org),
                section_id: Set(section_id),
                subject_id: Set(subject_id),
                instructor_id: Set(Some(instructor_id)),
                period_id: Set(period),
                status: Set("active".into()),
                is_active: Set(true),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
        }
        for (number, first, section_id, status) in [
            ("2", "Ada", class, "active"),
            ("10", "Zara", class, "active"),
            ("99", "Excluded", class, "withdrawn"),
            ("11", "Other", other_class, "active"),
        ] {
            let person_id = Uuid::new_v4();
            let student_id = Uuid::new_v4();
            person::ActiveModel {
                id: Set(person_id),
                org_id: Set(Some(org)),
                first_name: Set(first.into()),
                middle_name: Set(Some("Middle".into())),
                last_name: Set("Last".into()),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
            student::ActiveModel {
                id: Set(student_id),
                org_id: Set(org),
                person_id: Set(person_id),
                student_number: Set(number.into()),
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
            enrollment::ActiveModel {
                id: Set(Uuid::new_v4()),
                org_id: Set(org),
                student_id: Set(student_id),
                period_id: Set(period),
                section_id: Set(Some(section_id)),
                student_number: Set(number.into()),
                study_mode: Set(Some("regular".into())),
                status: Set(status.into()),
                enrolled_at: Set(now.into()),
                attempt_number: Set(1),
                created_at: Set(now.into()),
                updated_at: Set(now.into()),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
        }
        let student_list = StudentRepoImpl { db: db.clone() }
            .list(
                org,
                StudentFilter {
                    period_id: Some(period),
                    section_id: Some(class),
                    sort_criteria: Some(settings.student_sort.criteria()),
                    ..Default::default()
                },
            )
            .await
            .unwrap()
            .items;
        let selected_id = student_list[1].student.id;
        let expected = student_list
            .iter()
            .map(|item| item.person.full_name())
            .collect::<Vec<_>>();
        assert_eq!(expected, ["Zara Middle Last", "Ada Middle Last"]);

        let mut registry = InMemoryDataProviderRegistry::new();
        let scope_resolver = crate::reporting::DbScopeResolver::new(db.clone());
        register_default_providers(&mut registry, db);
        let scope = ResolvedScope {
            org_id: org,
            org_unit_path_prefix: None,
            scope: ExtractionScope::Organization,
            section_ids: vec![class, other_class],
            student_ids: Vec::new(),
        };
        let parameters = HashMap::from([
            ("period_id".into(), ParamValue::Id(period.to_string())),
            ("subject_id".into(), ParamValue::Id(math.to_string())),
            ("teacher_id".into(), ParamValue::Id(teacher.to_string())),
            ("week_start".into(), ParamValue::Date("2026-12-05".into())),
        ]);
        let org_context = OrgReportContext {
            id: org,
            ..Default::default()
        };
        let locale = ReportLocale::En;
        let ctx = orbis_app::context::RequestContext {
            tenant_id: org,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "roster-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        use orbis_app::ports::reporting::ScopeResolverPort;
        let selected_scope = scope_resolver
            .resolve_scope(
                &ctx,
                &ExtractionScope::StudentGroup {
                    student_ids: vec![selected_id, selected_id],
                },
            )
            .await
            .unwrap();
        assert_eq!(selected_scope.student_ids, vec![selected_id]);
        assert_eq!(selected_scope.section_ids, vec![class]);
        let grade_scope = scope_resolver
            .resolve_scope(
                &ctx,
                &ExtractionScope::Grade {
                    grade_id: None,
                    level: Some("1".into()),
                },
            )
            .await
            .unwrap();
        assert_eq!(grade_scope.section_ids, vec![class, other_class]);

        let allowed_sections = scope_resolver
            .sections_in_units(org, &[branch])
            .await
            .unwrap();
        assert_eq!(allowed_sections, [class].into_iter().collect());
        let branch_scope = scope_resolver
            .resolve_scope(
                &ctx,
                &ExtractionScope::OrgUnit {
                    org_unit_path: "A".into(),
                },
            )
            .await
            .unwrap();
        assert_eq!(branch_scope.section_ids, vec![class]);

        let teacher_provider = registry
            .get_provider("academic.teacher_manual_grade_sheet")
            .unwrap();
        let grade = teacher_provider
            .fetch_documents(&ctx, &scope, &org_context, &parameters, &locale)
            .await
            .unwrap();
        assert_eq!(grade.len(), 1);
        assert!(
            grade[0]
                .headers
                .iter()
                .any(|header| header == "Written assessment (40)")
        );
        assert_eq!(grade[0].context_data["sheet"]["subjectName"], "Mathematics");
        assert_eq!(
            grade[0].context_data["sheet"]["teacherName"],
            "Sam Ahmad Teacher"
        );

        let mut arabic_grade = teacher_provider
            .fetch_documents(&ctx, &scope, &org_context, &parameters, &ReportLocale::Ar)
            .await
            .unwrap()
            .remove(0);
        let long_name = "عبد الرحمن محمد عبد الله أحمد صالح عبد الكريم الحضرمي";
        arabic_grade.context_data["rows"] = serde_json::json!(
            (1..=26)
                .map(|index| {
                    serde_json::json!({
                        "index": index,
                        "studentName": long_name,
                        "studentNumber": format!("STD-2026-{index:06}"),
                    })
                })
                .collect::<Vec<_>>()
        );
        let design =
            crate::repositories::template_catalog::default_teacher_manual_grade_sheet_template().7;
        let template = serde_json::from_value(design).unwrap();
        let fonts = FontCache::with_system_fonts();
        let layout = layout_sheet(&LayoutEngine::new(&fonts), &template, &arabic_grade).unwrap();
        use docforge_engine::render::types::{PositionedElement, mm_to_pt};
        assert_eq!(layout.pages.len(), 2);
        assert!(
            layout
                .pages
                .iter()
                .all(|page| (page.width_pt - mm_to_pt(210.0)).abs() < 0.01
                    && (page.height_pt - mm_to_pt(297.0)).abs() < 0.01)
        );
        let text = |content: &str| {
            layout
                .pages
                .iter()
                .flat_map(|page| &page.elements)
                .filter(|element| {
                    matches!(element, PositionedElement::Text(cell)
                if cell.content == content)
                })
                .count()
        };
        assert_eq!(text(long_name), 26);
        assert_eq!(text("STD-2026-000026"), 1);
        assert_eq!(text("الاختبار التحريري\n(40)"), 2);
        if let Some(path) = std::env::var_os("ORBIS_ROSTER_PDF_TEST_DIR") {
            let pdf = render_to_pdf(&layout, &fonts, &PdfRenderConfig::default()).unwrap();
            std::fs::write(
                std::path::PathBuf::from(path).join("grade-ar.pdf"),
                pdf.bytes,
            )
            .unwrap();
        }

        let mut one_student = parameters.clone();
        one_student.insert(
            "roster_student_id".into(),
            ParamValue::Id(selected_id.to_string()),
        );
        let one_grade = teacher_provider
            .fetch_documents(&ctx, &scope, &org_context, &one_student, &locale)
            .await
            .unwrap();
        let one_row = one_grade[0].context_data["rows"].as_array().unwrap();
        assert_eq!(one_row.len(), 1);
        assert_eq!(one_row[0]["studentName"], "Ada Middle Last");

        let attendance_scope = ResolvedScope {
            scope: ExtractionScope::Section { section_id: class },
            section_ids: vec![class],
            ..scope
        };
        let attendance = registry
            .get_provider("attendance.manual_register")
            .unwrap()
            .fetch_documents(&ctx, &attendance_scope, &org_context, &parameters, &locale)
            .await
            .unwrap();
        assert_eq!(attendance.len(), 1);

        for (kind, documents, design) in [
            ("grade", grade, crate::repositories::template_catalog::default_teacher_manual_grade_sheet_template().7),
            ("attendance", attendance, crate::repositories::template_catalog::default_student_manual_attendance_sheet_template().7),
        ] {
            let names = documents[0].context_data["rows"].as_array().unwrap().iter()
                .map(|row| row["studentName"].as_str().unwrap()).collect::<Vec<_>>();
            assert_eq!(names, expected);
            let template = serde_json::from_value(design).unwrap();
            let pdf = render_artifacts(
                &documents, OutputFormat::Pdf, BundleMode::MergedPdf, Some(&template), "test.zip", false,
            ).unwrap();
            assert!(pdf.bytes.starts_with(b"%PDF-"));
            if let Some(path) = std::env::var_os("ORBIS_ROSTER_PDF_TEST_DIR") {
                std::fs::write(std::path::PathBuf::from(path).join(format!("{kind}.pdf")), pdf.bytes).unwrap();
            }
        }
    }

    #[test]
    fn rtl_xlsx_builds_valid_openxml_zip() {
        let bytes = build_rtl_xlsx(
            "كشف تجريبي",
            "الشعبة أ",
            &["#".into(), "الاسم".into(), "المجموع".into()],
            &[vec!["1".into(), "أحمد".into(), "95".into()]],
            true,
        )
        .expect("xlsx build");

        let mut arc = ZipArchive::new(Cursor::new(bytes)).expect("valid zip");
        let mut sheet_xml = String::new();
        arc.by_name("xl/worksheets/sheet1.xml")
            .expect("sheet1.xml")
            .read_to_string(&mut sheet_xml)
            .expect("read sheet1.xml");
        assert!(sheet_xml.contains(r#"rightToLeft="1""#));
        assert!(sheet_xml.contains("أحمد"));
    }

    #[test]
    fn csv_escapes_commas_and_quotes() {
        let bytes = build_csv(
            &["Name".into(), "Note".into()],
            &[vec!["Ali, M.".into(), "He said \"ok\"".into()]],
        );
        let text = String::from_utf8(bytes).expect("utf8");
        assert!(text.contains("\"Ali, M.\""));
        assert!(text.contains("\"He said \"\"ok\"\"\""));
    }

    #[test]
    fn package_zip_deduplicates_colliding_paths() {
        let bytes = package_zip(vec![
            ("sec/file.pdf".into(), b"one".to_vec()),
            ("sec/file.pdf".into(), b"two".to_vec()),
        ])
        .expect("zip");
        let arc = ZipArchive::new(Cursor::new(bytes)).expect("valid zip");
        assert_eq!(arc.len(), 2);
    }
}
