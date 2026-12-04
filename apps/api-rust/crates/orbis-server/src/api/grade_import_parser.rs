use std::io::{Cursor, Read};
use std::str::FromStr;

use orbis_app::services::assessment_service::GradeImportInputRow;
use rust_decimal::Decimal;
use zip::ZipArchive;

pub const MAX_GRADE_IMPORT_FILE_BYTES: usize = 8 * 1024 * 1024;
const MAX_XML_PART_BYTES: u64 = 8 * 1024 * 1024;
const RELATIONSHIP_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub fn parse_grade_import_file(
    file_name: &str,
    bytes: &[u8],
) -> Result<Vec<GradeImportInputRow>, String> {
    parse_import_file(file_name, bytes, false)
}

pub fn parse_secret_grade_import_file(
    file_name: &str,
    bytes: &[u8],
) -> Result<Vec<GradeImportInputRow>, String> {
    parse_import_file(file_name, bytes, true)
}

fn parse_import_file(
    file_name: &str,
    bytes: &[u8],
    secret_number_mode: bool,
) -> Result<Vec<GradeImportInputRow>, String> {
    if bytes.is_empty() {
        return Err("ملف الاستيراد فارغ".into());
    }
    if bytes.len() > MAX_GRADE_IMPORT_FILE_BYTES {
        return Err("حجم الملف يتجاوز الحد الأقصى (8 ميغابايت)".into());
    }

    let matrix = match extension(file_name).as_str() {
        "csv" => parse_csv(bytes)?,
        "xlsx" => parse_xlsx(bytes)?,
        "json" => parse_json_rows(bytes, secret_number_mode)?,
        _ => return Err("الصيغ المدعومة هي CSV وXLSX وJSON فقط".into()),
    };
    rows_from_matrix(matrix, secret_number_mode)
}

fn parse_json_rows(bytes: &[u8], secret_number_mode: bool) -> Result<Vec<Vec<String>>, String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let document: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|error| format!("ملف JSON غير صالح: {error}"))?;
    let rows = document
        .as_array()
        .or_else(|| document.get("rows").and_then(serde_json::Value::as_array))
        .ok_or_else(|| "يجب أن يكون JSON مصفوفة صفوف أو كائنًا يحتوي على rows".to_owned())?;
    let headers = [
        if secret_number_mode {
            "secret_number"
        } else {
            "student_number"
        },
        "score",
        "max_score",
        "is_absent",
        "is_excused",
        "is_exempt",
        "is_deprived",
        "notes",
    ];
    let mut matrix = Vec::with_capacity(rows.len() + 1);
    matrix.push(headers.iter().map(|header| (*header).to_owned()).collect());
    for (index, row) in rows.iter().enumerate() {
        let object = row
            .as_object()
            .ok_or_else(|| format!("صف JSON رقم {} يجب أن يكون كائنًا", index + 1))?;
        let aliases: [&[&str]; 8] = [
            if secret_number_mode {
                &[
                    "secret_number",
                    "secretNumber",
                    "secret code",
                    "الرقم السري",
                    "رقم سري",
                ]
            } else {
                &[
                    "student_number",
                    "studentNumber",
                    "رقم الطالب",
                    "الرقم الأكاديمي",
                    "الرقم الدراسي",
                ]
            },
            &["score", "grade", "الدرجة", "العلامة"],
            &[
                "max_score",
                "maxScore",
                "maximum",
                "الدرجة العظمى",
                "الدرجة الكبرى",
            ],
            &["is_absent", "absent", "غائب", "غياب"],
            &["is_excused", "excused", "معذور"],
            &["is_exempt", "exempt", "معفى"],
            &["is_deprived", "deprived", "محروم"],
            &["notes", "note", "ملاحظات", "ملاحظة"],
        ];
        matrix.push(
            aliases
                .iter()
                .map(|keys| {
                    keys.iter()
                        .find_map(|key| object.get(*key))
                        .map(json_cell)
                        .unwrap_or_default()
                })
                .collect(),
        );
    }
    Ok(matrix)
}

fn json_cell(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(value) => value.clone(),
        serde_json::Value::Number(value) => value.to_string(),
        serde_json::Value::Bool(value) => value.to_string(),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => String::new(),
    }
}

fn extension(file_name: &str) -> String {
    file_name
        .rsplit_once('.')
        .map(|(_, extension)| extension.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

fn parse_csv(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "ملف CSV يجب أن يكون بترميز UTF-8")?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let data = text.as_bytes();
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = Vec::new();
    let mut quoted = false;
    let mut at_cell_start = true;
    let mut after_quote = false;
    let mut index = 0;

    while index < data.len() {
        match data[index] {
            b'"' if quoted && data.get(index + 1) == Some(&b'"') => {
                cell.push(b'"');
                index += 1;
            }
            b'"' if quoted => {
                quoted = false;
                after_quote = true;
            }
            b'"' if at_cell_start => {
                quoted = true;
                at_cell_start = false;
            }
            b'"' => return Err("علامة اقتباس في موضع غير صالح بملف CSV".into()),
            b',' if !quoted => {
                row.push(decode_cell(std::mem::take(&mut cell))?);
                at_cell_start = true;
                after_quote = false;
            }
            b'\n' if !quoted => {
                row.push(decode_cell(std::mem::take(&mut cell))?);
                push_nonempty_row(&mut rows, &mut row);
                at_cell_start = true;
                after_quote = false;
            }
            b'\r' if !quoted => {
                if data.get(index + 1) == Some(&b'\n') {
                    index += 1;
                }
                row.push(decode_cell(std::mem::take(&mut cell))?);
                push_nonempty_row(&mut rows, &mut row);
                at_cell_start = true;
                after_quote = false;
            }
            b' ' | b'\t' if after_quote => {}
            _ if after_quote => return Err("نص زائد بعد إغلاق حقل CSV مقتبس".into()),
            byte => {
                cell.push(byte);
                at_cell_start = false;
            }
        }
        index += 1;
    }
    if quoted {
        return Err("ملف CSV يحتوي على حقل نصي غير مغلق بعلامة اقتباس".into());
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(decode_cell(cell)?);
        push_nonempty_row(&mut rows, &mut row);
    }
    Ok(rows)
}

fn decode_cell(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes)
        .map(|value| value.trim().to_owned())
        .map_err(|_| "ملف CSV يحتوي نصًا بترميز غير صالح".into())
}

fn push_nonempty_row(rows: &mut Vec<Vec<String>>, row: &mut Vec<String>) {
    if row.iter().any(|value| !value.is_empty()) {
        rows.push(std::mem::take(row));
    } else {
        row.clear();
    }
}

fn read_zip_text(archive: &mut ZipArchive<Cursor<&[u8]>>, path: &str) -> Result<String, String> {
    let file = archive
        .by_name(path)
        .map_err(|_| format!("ملف XLSX غير صالح: المكوّن {path} غير موجود"))?;
    if file.size() > MAX_XML_PART_BYTES {
        return Err(format!("ملف XLSX كبير جدًا: المكوّن {path}"));
    }
    let mut text = String::with_capacity(file.size() as usize);
    file.take(MAX_XML_PART_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|_| format!("تعذر قراءة مكوّن XLSX {path}"))?;
    if text.len() as u64 > MAX_XML_PART_BYTES {
        return Err(format!("ملف XLSX كبير جدًا: المكوّن {path}"));
    }
    Ok(text)
}

fn parse_xlsx(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|_| "ملف XLSX غير صالح أو تالف".to_owned())?;
    let workbook = read_zip_text(&mut archive, "xl/workbook.xml")?;
    let workbook_doc = roxmltree::Document::parse(&workbook)
        .map_err(|_| "تعذر تحليل بنية المصنف XLSX".to_owned())?;
    let sheet = workbook_doc
        .descendants()
        .find(|node| node.has_tag_name("sheet"))
        .ok_or_else(|| "ملف XLSX لا يحتوي ورقة عمل".to_owned())?;
    let relationship_id = sheet
        .attribute((RELATIONSHIP_NS, "id"))
        .ok_or_else(|| "تعذر تحديد ورقة العمل الأولى في XLSX".to_owned())?;

    let relationships = read_zip_text(&mut archive, "xl/_rels/workbook.xml.rels")?;
    let relationship_doc = roxmltree::Document::parse(&relationships)
        .map_err(|_| "تعذر تحليل روابط أوراق XLSX".to_owned())?;
    let target = relationship_doc
        .descendants()
        .find(|node| {
            node.has_tag_name("Relationship") && node.attribute("Id") == Some(relationship_id)
        })
        .and_then(|node| node.attribute("Target"))
        .ok_or_else(|| "تعذر فتح ورقة العمل الأولى في XLSX".to_owned())?;
    let sheet_path = normalize_sheet_path(target)?;
    let worksheet = read_zip_text(&mut archive, &sheet_path)?;
    let worksheet_doc = roxmltree::Document::parse(&worksheet)
        .map_err(|_| "تعذر تحليل بيانات ورقة XLSX".to_owned())?;
    let shared_strings = match archive.by_name("xl/sharedStrings.xml") {
        Ok(file) => {
            if file.size() > MAX_XML_PART_BYTES {
                return Err("قاموس النصوص في XLSX يتجاوز الحد المسموح".into());
            }
            let mut xml = String::new();
            file.take(MAX_XML_PART_BYTES + 1)
                .read_to_string(&mut xml)
                .map_err(|_| "تعذر قراءة قاموس النصوص في XLSX")?;
            let document =
                roxmltree::Document::parse(&xml).map_err(|_| "تعذر تحليل قاموس النصوص في XLSX")?;
            document
                .descendants()
                .filter(|node| node.has_tag_name("si"))
                .map(|item| {
                    item.descendants()
                        .filter(|node| node.has_tag_name("t"))
                        .filter_map(|node| node.text())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
        }
        Err(_) => Vec::new(),
    };

    let sheet_data = worksheet_doc
        .descendants()
        .find(|node| node.has_tag_name("sheetData"))
        .ok_or_else(|| "ورقة XLSX لا تحتوي بيانات صفوف".to_owned())?;
    let mut matrix = Vec::new();
    for row in sheet_data
        .children()
        .filter(|node| node.has_tag_name("row"))
    {
        let mut cells = Vec::new();
        for cell in row.children().filter(|node| node.has_tag_name("c")) {
            let reference = cell.attribute("r").unwrap_or_default();
            let column = cell_column_index(reference)
                .ok_or_else(|| "مرجع خلية غير صالح في ورقة XLSX".to_owned())?;
            if column > 255 {
                return Err("ورقة XLSX تتجاوز 256 عمودًا".into());
            }
            if cells.len() <= column {
                cells.resize(column + 1, String::new());
            }
            let cell_type = cell.attribute("t").unwrap_or_default();
            let value = match cell_type {
                "inlineStr" => cell
                    .descendants()
                    .filter(|node| node.has_tag_name("t"))
                    .filter_map(|node| node.text())
                    .collect::<String>(),
                "s" => {
                    let index = cell
                        .children()
                        .find(|node| node.has_tag_name("v"))
                        .and_then(|node| node.text())
                        .and_then(|text| text.parse::<usize>().ok())
                        .ok_or_else(|| "فهرس نص غير صالح في XLSX".to_owned())?;
                    shared_strings
                        .get(index)
                        .cloned()
                        .ok_or_else(|| "فهرس نص خارج النطاق في XLSX".to_owned())?
                }
                _ => cell
                    .children()
                    .find(|node| node.has_tag_name("v"))
                    .and_then(|node| node.text())
                    .unwrap_or_default()
                    .to_owned(),
            };
            cells[column] = value.trim().to_owned();
        }
        if cells.iter().any(|cell| !cell.is_empty()) {
            matrix.push(cells);
            if matrix.len() > 5001 {
                return Err("عدد الصفوف يتجاوز الحد الأقصى (5000 صف)".into());
            }
        }
    }
    Ok(matrix)
}

fn normalize_sheet_path(target: &str) -> Result<String, String> {
    let target = target.trim_start_matches('/');
    if target.split('/').any(|part| part == "..") {
        return Err("مسار ورقة XLSX غير صالح".into());
    }
    let path = if target.starts_with("xl/") {
        target.to_owned()
    } else {
        format!("xl/{target}")
    };
    if path.len() > 240 {
        return Err("مسار ورقة XLSX غير صالح".into());
    }
    Ok(path)
}

fn cell_column_index(reference: &str) -> Option<usize> {
    let mut value = 0usize;
    let mut found = false;
    for byte in reference.bytes().take_while(u8::is_ascii_alphabetic) {
        found = true;
        value = value.checked_mul(26)? + usize::from(byte.to_ascii_uppercase() - b'A' + 1);
    }
    found.then_some(value.checked_sub(1)?)
}

fn rows_from_matrix(
    mut matrix: Vec<Vec<String>>,
    secret_number_mode: bool,
) -> Result<Vec<GradeImportInputRow>, String> {
    if matrix.is_empty() {
        return Err("الملف لا يحتوي صفوفًا".into());
    }
    let headers = matrix.remove(0);
    let student_number_aliases: &[&str] = if secret_number_mode {
        &[
            "secret_number",
            "secretnumber",
            "secret code",
            "الرقم السري",
            "رقم سري",
        ]
    } else {
        &[
            "student_number",
            "studentnumber",
            "رقم الطالب",
            "الرقم الأكاديمي",
            "الرقم الدراسي",
        ]
    };
    let student_number = find_header(&headers, student_number_aliases).ok_or_else(|| {
        if secret_number_mode {
            "العمود الإلزامي الرقم السري غير موجود".to_owned()
        } else {
            "العمود الإلزامي رقم الطالب غير موجود".to_owned()
        }
    })?;
    let score = find_header(&headers, &["score", "grade", "الدرجة", "العلامة"])
        .ok_or_else(|| "العمود الإلزامي الدرجة غير موجود".to_owned())?;
    let max_score = find_header(
        &headers,
        &["max_score", "maximum", "الدرجة العظمى", "الدرجة الكبرى"],
    );
    let absent = find_header(&headers, &["is_absent", "absent", "غائب", "غياب"]);
    let excused = find_header(&headers, &["is_excused", "excused", "معذور"]);
    let exempt = find_header(&headers, &["is_exempt", "exempt", "معفى"]);
    let deprived = find_header(&headers, &["is_deprived", "deprived", "محروم"]);
    let notes = find_header(&headers, &["notes", "note", "ملاحظات", "ملاحظة"]);

    let mut rows = Vec::with_capacity(matrix.len().min(5000));
    for (index, cells) in matrix.into_iter().enumerate() {
        if cells.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        if rows.len() == 5000 {
            return Err("عدد الصفوف يتجاوز الحد الأقصى (5000 صف)".into());
        }
        let value = |column: Option<usize>| {
            column
                .and_then(|column| cells.get(column))
                .map(String::as_str)
                .unwrap_or_default()
                .trim()
        };
        let mut input_errors = Vec::new();
        let score_value = parse_decimal(value(Some(score))).unwrap_or_else(|| {
            input_errors.push(format!("الصف {}: الدرجة ليست رقمًا صالحًا", index + 2));
            Decimal::ZERO
        });
        let max_score_value = value(max_score);
        let max_score_value = if max_score_value.is_empty() {
            None
        } else {
            match parse_decimal(max_score_value) {
                Some(value) => Some(value),
                None => {
                    input_errors.push(format!("الصف {}: الدرجة العظمى ليست رقمًا صالحًا", index + 2));
                    None
                }
            }
        };
        let note = value(notes);
        rows.push(GradeImportInputRow {
            student_number: value(Some(student_number)).to_owned(),
            score: score_value,
            max_score: max_score_value,
            is_absent: parse_bool(value(absent), "الغياب", index + 2, &mut input_errors),
            is_excused: parse_bool(value(excused), "العذر", index + 2, &mut input_errors),
            is_exempt: parse_bool(value(exempt), "الإعفاء", index + 2, &mut input_errors),
            is_deprived: parse_bool(value(deprived), "الحرمان", index + 2, &mut input_errors),
            notes: (!note.is_empty()).then(|| note.to_owned()),
            input_errors,
        });
    }
    if rows.is_empty() {
        return Err("الملف لا يحتوي درجات لإدخالها".into());
    }
    Ok(rows)
}

fn find_header(headers: &[String], aliases: &[&str]) -> Option<usize> {
    headers.iter().position(|header| {
        let normalized = normalize_header(header);
        aliases
            .iter()
            .any(|alias| normalized == normalize_header(alias))
    })
}

fn normalize_header(header: &str) -> String {
    header
        .chars()
        .filter(|character| {
            !character.is_whitespace() && !matches!(character, '_' | '-' | '.' | ':')
        })
        .flat_map(char::to_lowercase)
        .collect()
}

fn parse_decimal(value: &str) -> Option<Decimal> {
    let normalized = value
        .chars()
        .filter_map(|character| match character {
            '٠' | '۰' => Some('0'),
            '١' | '۱' => Some('1'),
            '٢' | '۲' => Some('2'),
            '٣' | '۳' => Some('3'),
            '٤' | '۴' => Some('4'),
            '٥' | '۵' => Some('5'),
            '٦' | '۶' => Some('6'),
            '٧' | '۷' => Some('7'),
            '٨' | '۸' => Some('8'),
            '٩' | '۹' => Some('9'),
            '٫' => Some('.'),
            ',' => Some(','),
            '٬' | ' ' => None,
            other => Some(other),
        })
        .collect::<String>();
    Decimal::from_str(&normalized).ok()
}

fn parse_bool(value: &str, label: &str, row: usize, errors: &mut Vec<String>) -> bool {
    if value.is_empty() {
        return false;
    }
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "y" | "نعم" | "ن" => true,
        "0" | "false" | "no" | "n" | "لا" => false,
        "غائب" | "غياب" if label == "الغياب" => true,
        "معذور" if label == "العذر" => true,
        "معفى" if label == "الإعفاء" => true,
        "محروم" if label == "الحرمان" => true,
        _ => {
            errors.push(format!("الصف {row}: قيمة {label} غير مفهومة"));
            false
        }
    }
}
