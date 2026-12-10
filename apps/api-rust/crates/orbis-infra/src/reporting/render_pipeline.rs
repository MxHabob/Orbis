//! Unified rendering & packaging pipeline (`PDF` via DocForge, `XLSX`, `CSV`, and `ZIP`).

use docforge_engine::layout::engine::LayoutEngine;
use docforge_engine::model::document::{Orientation, TemplateDocument};
use docforge_engine::render::font_cache::FontCache;
use docforge_engine::render::pdf_renderer::{PdfRenderConfig, render_to_pdf};
use docforge_engine::render::types::LayoutResult;
use orbis_domain::entities::report::{BundleMode, OutputFormat};
use orbis_domain::errors::DomainError;
use std::collections::HashSet;
use std::io::{Cursor, Write};
use zip::write::FileOptions;
use zip::{CompressionMethod, ZipWriter};

#[derive(Debug, Clone)]
pub struct SheetArtifact {
    pub folder: String,
    pub filename_stem: String,
    pub title: String,
    pub subtitle: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub context_data: serde_json::Value,
}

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
    let opts = FileOptions::default().compression_method(CompressionMethod::Deflated);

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
        r#"<pageSetup orientation="landscape" paperSize="9" fitToWidth="1" fitToHeight="0"/></worksheet>"#,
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
    let zip_opts = FileOptions::default().compression_method(CompressionMethod::Deflated);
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

    let render_one = |item: &SheetArtifact| -> Result<Vec<u8>, DomainError> {
        match format {
            OutputFormat::Pdf => {
                let doc = base_doc.ok_or_else(|| {
                    DomainError::Internal("PDF rendering requires a TemplateDocument".into())
                })?;
                let fc = fonts.as_ref().expect("fonts initialized");
                let engine = LayoutEngine::new(fc);
                let max_rows_per_page: usize = match doc.meta.page_setup.orientation {
                    Orientation::Portrait => 35,
                    Orientation::Landscape => 22,
                };
                let full_layout = if let Some(rows_arr) =
                    item.context_data.get("rows").and_then(|v| v.as_array())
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
                    LayoutResult { pages }
                } else {
                    engine
                        .layout(doc, &item.context_data)
                        .map_err(|e| DomainError::Internal(format!("DocForge layout error: {e}")))?
                };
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
