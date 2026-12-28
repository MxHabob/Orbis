use std::collections::HashMap;

use async_trait::async_trait;
use chrono::Utc;
use orbis_app::ports::reporting::ReportDataProvider;
use orbis_domain::entities::report::{
    ColumnAlign, ColumnDataType, ColumnDef, OrgReportContext, ParamValue, ReportDataset,
    ReportLocale,
};
use orbis_domain::errors::DomainError;
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use uuid::Uuid;

pub struct ControlReportDataProvider {
    pub db: DatabaseConnection,
    pub key: &'static str,
}

impl ControlReportDataProvider {
    fn code(&self) -> Option<&'static str> {
        Some(match self.key {
            "control.committee_distribution" => "rep.exam.committee-distribution",
            "control.committee_door_roster" => "rep.exam.committee-door-roster",
            "control.committee_door_sign" => "rep.exam.committee-door-sign",
            "control.secret_handover" => "rep.exam.secret-handover",
            "control.secret_grade_sheet" => "rep.exam.secret-grade-sheet",
            "control.detailed_grade_sheet" => "rep.exam.control-grade-sheet",
            "control.exam_schedule" => "rep.exam.schedule-sheet",
            "control.reconciliation_audit" => "rep.exam.reconciliation-audit",
            _ => return None,
        })
    }
}

fn col(
    key: &str,
    header: &str,
    header_ar: &str,
    data_type: ColumnDataType,
    width: &str,
    align: ColumnAlign,
) -> ColumnDef {
    ColumnDef {
        key: key.into(),
        header: header.into(),
        header_ar: header_ar.into(),
        data_type,
        width: Some(width.into()),
        align: Some(align),
        format: None,
        visible: true,
        total_type: None,
    }
}

fn format_person_name_from_row(r: &sea_orm::QueryResult, arabic: bool) -> String {
    let join_parts = |cols: [&str; 3]| -> String {
        cols.into_iter()
            .filter_map(|c| r.try_get::<Option<String>>("", c).ok().flatten())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut full_name = join_parts(["first_name", "middle_name", "last_name"]);
    if full_name.is_empty() {
        full_name = r
            .try_get::<Option<String>>("", "display_name")
            .ok()
            .flatten()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                r.try_get::<String>("", "student_number")
                    .unwrap_or_default()
            });
    }
    let full_name_ar = join_parts(["first_name_ar", "middle_name_ar", "last_name_ar"]);
    if arabic {
        if !full_name_ar.is_empty() {
            full_name_ar
        } else {
            full_name
        }
    } else if !full_name.is_empty() {
        full_name
    } else {
        full_name_ar
    }
}

fn format_section_name_from_row(r: &sea_orm::QueryResult, arabic: bool) -> String {
    let en = r
        .try_get::<Option<String>>("", "section_name_en")
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let ar = r
        .try_get::<Option<String>>("", "section_name_ar")
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if arabic {
        ar.or(en).unwrap_or_default()
    } else {
        en.or(ar).unwrap_or_default()
    }
}

/// Presentation only. Each assignment remains independently editable in the session.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ScheduleView {
    Shared,
    SubjectId,
    Detailed,
}

impl ScheduleView {
    fn parse(value: Option<&ParamValue>) -> Result<Self, DomainError> {
        match value.and_then(ParamValue::as_str) {
            None | Some("" | "shared") => Ok(Self::Shared),
            Some("subject") => Ok(Self::SubjectId),
            Some("detailed") => Ok(Self::Detailed),
            _ => Err(DomainError::Validation("Invalid schedule view".into())),
        }
    }
}

#[derive(Hash, PartialEq, Eq)]
struct ExamSlot {
    date: String,
    start: String,
    end: String,
    subject: String,
    exam_type: String,
    component: String,
    notes: String,
}

fn schedule_columns(detailed: bool, include_room: bool) -> Vec<ColumnDef> {
    use ColumnDataType::{Number, Text};
    // Both print and spreadsheet exports consume these field definitions.
    let columns: &[(&str, &str, &str, ColumnDataType, &str)] = if detailed {
        &[
            ("seq", "No.", "م", Number, "4%"),
            ("day_name", "Day", "اليوم", Text, "8%"),
            ("exam_date", "Date", "التاريخ", Text, "10%"),
            ("start_time", "Start", "البداية", Text, "7%"),
            ("end_time", "End", "النهاية", Text, "7%"),
            ("duration_minutes", "Minutes", "الدقائق", Number, "6%"),
            ("subject_name", "Subject", "المادة", Text, "15%"),
            ("grade_name", "Grade", "الصف", Text, "10%"),
            ("section_name", "Section", "الشعبة", Text, "10%"),
            ("room_name", "Room", "القاعة", Text, "10%"),
            ("max_score", "Max", "العظمى", Number, "7%"),
            ("passing_score", "Pass", "النجاح", Number, "6%"),
        ]
    } else {
        &[
            ("seq", "No.", "م", Number, "4%"),
            ("day_name", "Day", "اليوم", Text, "10%"),
            ("exam_date", "Date", "التاريخ", Text, "12%"),
            ("start_time", "Start", "البداية", Text, "8%"),
            ("end_time", "End", "النهاية", Text, "8%"),
            ("subject_name", "Subject", "المادة", Text, "21%"),
            ("audience", "Groups", "الصفوف والشعب", Text, "27%"),
            ("room_name", "Room", "القاعة", Text, "10%"),
        ]
    };
    columns
        .iter()
        .filter(|(field, ..)| include_room || *field != "room_name")
        .map(|(field, en, ar, kind, width)| {
            let width = match (*field, include_room) {
                ("audience", false) => "37%",
                ("section_name", false) => "20%",
                _ => *width,
            };
            col(field, en, ar, kind.clone(), width, ColumnAlign::Center)
        })
        .collect()
}

pub(crate) fn schedule_table_columns(detailed: bool, include_room: bool) -> serde_json::Value {
    schedule_columns(detailed, include_room).into_iter().map(|column|serde_json::json!({
        "field":column.key,"header":column.header,"headerAr":column.header_ar,"width":column.width,
        "alignment":"center","headerAlignment":"center"
    })).collect::<Vec<_>>().into()
}

fn normalized_subject(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .replace(['ـ', 'َ', 'ً', 'ُ', 'ٌ', 'ِ', 'ٍ', 'ّ', 'ْ'], "")
}

fn grade_index(label: &str) -> Option<usize> {
    let stripped = label
        .trim()
        .trim_start_matches("الصف ")
        .trim_start_matches("صف ")
        .trim_start_matches("الصفّ ");
    let ordinal = [
        "الأول",
        "الثاني",
        "الثالث",
        "الرابع",
        "الخامس",
        "السادس",
        "السابع",
        "الثامن",
        "التاسع",
        "العاشر",
        "الحادي عشر",
        "الثاني عشر",
    ];
    let stripped = if stripped == "الاول" {
        "الأول"
    } else {
        stripped
    };
    if let Some(index) = ordinal.iter().position(|s| *s == stripped) {
        return Some(index + 1);
    }
    let digits = stripped
        .strip_prefix("Grade ")
        .or_else(|| stripped.strip_prefix("grade_"))
        .or_else(|| stripped.strip_prefix('G'))
        .unwrap_or(stripped)
        .chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            _ => c,
        })
        .collect::<String>();
    digits
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=12).contains(n))
}

// Only compact a contiguous run of explicitly scheduled grades. A missing grade
// or a named section must never be implied by a range.
fn schedule_audience(mut labels: Vec<String>, arabic: bool) -> String {
    labels.sort_by_cached_key(|v| (grade_index(v).unwrap_or(usize::MAX), v.clone()));
    labels.dedup();
    let mut compact = Vec::with_capacity(labels.len());
    let mut remaining = labels.as_slice();
    while let Some((first, rest)) = remaining.split_first() {
        let mut end = 1;
        if let Some(start) = grade_index(first) {
            while remaining.get(end).and_then(|v| grade_index(v)) == Some(start + end) {
                end += 1;
            }
        }
        if end >= 3 {
            let last = &remaining[end - 1];
            compact.push(if arabic {
                format!("من {first} إلى {last}")
            } else {
                format!("{first} – {last}")
            });
            remaining = &remaining[end..];
        } else {
            compact.push(first.clone());
            remaining = rest;
        }
    }
    compact.join(if arabic { "، " } else { ", " })
}

struct ScheduleGroup {
    row: serde_json::Value,
    audiences: Vec<String>,
    venues: Vec<String>,
}

fn schedule_rows(
    entries: Vec<(ExamSlot, serde_json::Value)>,
    arabic: bool,
) -> Vec<serde_json::Value> {
    // Keep SQL's chronological order even when rows of another subject intervene.
    let mut index = HashMap::new();
    let mut groups: Vec<ScheduleGroup> = Vec::new();
    for (slot, row) in entries {
        let audience = row["audience"].as_str().unwrap_or_default().to_owned();
        let venue = row["room_name"].as_str().unwrap_or_default().to_owned();
        let position = *index.entry(slot).or_insert_with(|| {
            let pos = groups.len();
            groups.push(ScheduleGroup {
                row,
                audiences: vec![],
                venues: vec![],
            });
            pos
        });
        let group = &mut groups[position];
        group.audiences.push(audience);
        group.venues.push(venue);
    }
    let count = groups.len();
    let assignment_total: usize = groups.iter().map(|g| g.audiences.len()).sum();
    groups
        .into_iter()
        .enumerate()
        .map(|(idx, group)| {
            let mut row = group.row;
            let common_room = group.venues.iter().all(|room| room == &group.venues[0]);
            let grouped_audience = if common_room {
                schedule_audience(group.audiences.clone(), arabic)
            } else {
                // Keep the room beside its own audience when parallel sittings use different halls.
                row["room_name"] = "".into();
                let labels = group
                    .audiences
                    .iter()
                    .zip(&group.venues)
                    .map(|(label, hall)| {
                        if hall.is_empty() {
                            label.clone()
                        } else {
                            format!("{label} ({hall})")
                        }
                    })
                    .collect();
                schedule_audience(labels, arabic)
            };
            row["audience"] = grouped_audience.clone().into();
            row["assignment_count"] = group.audiences.len().into();
            row["slot_count"] = count.into();
            row["assignment_total"] = assignment_total.into();
            row["schedule_summary"] = if arabic {
                format!("عدد المواعيد  {count}")
            } else {
                format!("Exam slots  {count}")
            }
            .into();
            row["seq"] = (idx + 1).into();
            row["audiences"] = group.audiences.into();
            if row["assignment_count"] != 1 {
                // Older institutional designs can still bind the original field names.
                row["section_name"] = grouped_audience.into();
                for key in [
                    "grade_name",
                    "subject_code",
                    "instructor_name",
                    "proctor_names",
                    "max_score",
                    "passing_score",
                ] {
                    row[key] = serde_json::Value::Null;
                }
            }
            row
        })
        .collect()
}
fn read_error(e: sea_orm::DbErr) -> DomainError {
    DomainError::Internal(format!("Invalid exam report data: {e}"))
}

fn localized_field(row: &sea_orm::QueryResult, key: &str, arabic: bool) -> String {
    let alt = format!("{key}_ar");
    let order = if arabic {
        [alt.as_str(), key]
    } else {
        [key, alt.as_str()]
    };
    order
        .into_iter()
        .filter_map(|k| row.try_get::<Option<String>>("", k).ok().flatten())
        .find(|v| !v.trim().is_empty())
        .unwrap_or_default()
}

use super::report_adapter::parse_uuid_param as parse_uuid;

async fn load_org_student_sort(
    db: &DatabaseConnection,
    org_id: Uuid,
) -> orbis_domain::entities::settings::StudentSortSettings {
    let backend = db.get_database_backend();
    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT settings FROM organizations WHERE id = $1",
            vec![org_id.into()],
        ))
        .await
        .ok()
        .flatten();
    row.and_then(|r| {
        r.try_get::<Option<serde_json::Value>>("", "settings")
            .ok()
            .flatten()
    })
    .and_then(|val| val.get("student_sort").cloned())
    .and_then(|v| serde_json::from_value(v).ok())
    .unwrap_or_default()
}

async fn resolve_session_id(
    db: &DatabaseConnection,
    org_id: Uuid,
    params: &HashMap<String, ParamValue>,
) -> Result<Uuid, DomainError> {
    let id = parse_uuid(params, "exam_session_id")?
        .ok_or_else(|| DomainError::Validation("exam_session_id is required".into()))?;
    let found = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            "SELECT id FROM exam_sessions WHERE org_id = $1 AND id = $2",
            vec![org_id.into(), id.into()],
        ))
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    found
        .map(|_| id)
        .ok_or_else(|| DomainError::NotFound("Exam session not found".into()))
}

#[async_trait]
impl ReportDataProvider for ControlReportDataProvider {
    fn provider_key(&self) -> &str {
        self.key
    }

    fn supports_report_code(&self, report_code: &str) -> bool {
        self.code() == Some(report_code)
    }

    async fn fetch_data(
        &self,
        org_id: Uuid,
        org_context: &OrgReportContext,
        parameters: &HashMap<String, ParamValue>,
        locale: &ReportLocale,
    ) -> Result<ReportDataset, DomainError> {
        let arabic = matches!(locale, ReportLocale::Ar);
        let sort_settings = load_org_student_sort(&self.db, org_id).await;
        let sort_sql = super::report_adapter::student_sort_clause(&sort_settings, "st");
        let code = self
            .code()
            .ok_or_else(|| DomainError::Validation("Unknown control report".into()))?;
        let session_id = resolve_session_id(&self.db, org_id, parameters).await?;
        let schedule_id = parse_uuid(parameters, "exam_schedule_id")?;
        let committee_id = parse_uuid(parameters, "committee_id")?;
        let backend = self.db.get_database_backend();

        if let Some(schedule) = schedule_id {
            let found=self.db.query_one(Statement::from_sql_and_values(backend,
                "SELECT id FROM exam_schedules WHERE exam_session_id = $1 AND id = $2 AND (org_id = $3 OR org_id IS NULL)",
                vec![session_id.into(), schedule.into(),org_id.into()])).await
                .map_err(|error|DomainError::Internal(error.to_string()))?;
            if found.is_none() {
                return Err(DomainError::Validation(
                    "Schedule does not belong to this exam session".into(),
                ));
            }
        }
        let section_id = parse_uuid(parameters, "section_id")?;
        let teacher_id = parse_uuid(parameters, "teacher_id")?;
        let subject_id = parse_uuid(parameters, "subject_id")?;
        let date = parameters
            .get("date")
            .and_then(ParamValue::as_str)
            .filter(|v| !v.trim().is_empty())
            .map(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d"))
            .transpose()
            .map_err(|_| DomainError::Validation("Invalid exam date".into()))?;
        match self.key {
            "control.committee_distribution" | "control.committee_door_roster" => {
                // Session assignments take precedence over the committee saved on a seat.
                // Keep students with an assignment even before their number is generated.
                let mut sql = r#"WITH placements AS (
                    SELECT org_id, exam_session_id, student_id, committee_id, section_id,
                           seat_position, subgroup_label
                    FROM exam_committee_assignments
                    WHERE org_id=$1 AND exam_session_id=$2 AND exam_schedule_id IS NULL
                    UNION ALL
                    SELECT $1, sn.exam_session_id, sn.student_id, sn.committee_id, sn.section_id,
                           NULL, NULL
                    FROM seating_numbers sn
                    WHERE sn.exam_session_id=$2 AND (sn.org_id=$1 OR sn.org_id IS NULL)
                      AND sn.committee_id IS NOT NULL
                      AND NOT EXISTS (
                          SELECT 1 FROM exam_committee_assignments a
                          WHERE a.org_id=$1 AND a.exam_session_id=$2
                            AND a.student_id=sn.student_id AND a.exam_schedule_id IS NULL
                      )
                )
                SELECT
                    ec.id AS committee_id,ec.code AS committee_code,
                    ec.name AS committee_name,ec.name_ar AS committee_name_ar,
                    COALESCE(ec.location, '') AS location,
                    ec.capacity,
                    eca.seat_position,
                    COALESCE(NULLIF(eca.subgroup_label,''), sec.level, sec.name_ar, sec.name, '') AS subgroup_label,
                    p.first_name,
                    p.middle_name,
                    p.last_name,
                    p.first_name_ar,
                    p.middle_name_ar,
                    p.last_name_ar,
                    p.display_name,
                    st.student_number,
                    COALESCE(sn.seating_number, '') AS seating_number,
                    sec.name AS section_name_en,
                    sec.name_ar AS section_name_ar
                FROM placements eca
                JOIN exam_committees ec ON ec.id = eca.committee_id AND ec.exam_session_id=eca.exam_session_id AND ec.org_id=eca.org_id
                JOIN students st ON st.id = eca.student_id AND st.org_id=eca.org_id
                LEFT JOIN persons p ON p.id = st.person_id AND (p.org_id=st.org_id OR p.org_id IS NULL)
                LEFT JOIN seating_numbers sn ON sn.exam_session_id = eca.exam_session_id AND sn.student_id = eca.student_id AND (sn.org_id=eca.org_id OR sn.org_id IS NULL)
                LEFT JOIN sections sec ON sec.id = COALESCE(eca.section_id,sn.section_id) AND sec.org_id=eca.org_id
                WHERE eca.org_id = $1 AND eca.exam_session_id = $2"#.to_string();

                let mut vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into()];
                if let Some(cid) = committee_id {
                    sql.push_str(" AND eca.committee_id = $3");
                    vals.push(cid.into());
                }
                sql.push_str(&format!(
                    " ORDER BY ec.sort_order,ec.id,eca.subgroup_label, COALESCE(sn.sort_order, eca.seat_position), {sort_sql}"
                ));

                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(backend, &sql, vals))
                    .await
                    .map_err(|e| DomainError::Internal(format!("Committee query failed: {e}")))?;

                let mut flat_rows = Vec::with_capacity(rows.len());
                for (idx, r) in rows.iter().enumerate() {
                    flat_rows.push((
                        idx + 1,
                        r.try_get::<String>("", "committee_code")
                            .unwrap_or_default(),
                        localized_field(r, "committee_name", arabic),
                        r.try_get::<String>("", "location").unwrap_or_default(),
                        r.try_get::<String>("", "subgroup_label")
                            .unwrap_or_default(),
                        format_person_name_from_row(r, arabic),
                        r.try_get::<String>("", "seating_number")
                            .unwrap_or_default(),
                        format_section_name_from_row(r, arabic),
                        r.try_get::<Uuid>("", "committee_id").map_err(read_error)?,
                    ));
                }

                if self.key == "control.committee_door_roster" {
                    // Two-column side-by-side layout (20 rows per half) matching the committee door sheet
                    let mut paired_rows = Vec::new();
                    let per_half = 20usize;
                    let page_size = per_half * 2;
                    for committee in flat_rows.chunk_by(|a, b| a.8 == b.8) {
                        for chunk in committee.chunks(page_size) {
                            for row_idx in 0..per_half.min(chunk.len()) {
                                let right = chunk.get(row_idx);
                                let left = chunk.get(per_half + row_idx);
                                paired_rows.push(serde_json::json!({
                                    "r_committee_id":right.map(|x| x.8),
                                    "r_committee_name": right.map(|x| x.2.as_str()).unwrap_or(""),
                                    "r_seq":right.map(|x|x.0),
                                    "r_name": right.map(|x| x.5.as_str()).unwrap_or(""),
                                    "r_seat": right.map(|x| x.6.as_str()).unwrap_or(""),
                                    "r_grade": right.map(|x| x.4.as_str()).unwrap_or(""),
                                    "r_committee": right.map(|x| x.1.as_str()).unwrap_or(""),
                                    "l_seq":left.map(|x|x.0),
                                    "l_name": left.map(|x| x.5.as_str()).unwrap_or(""),
                                    "l_seat": left.map(|x| x.6.as_str()).unwrap_or(""),
                                    "l_grade": left.map(|x| x.4.as_str()).unwrap_or(""),
                                    "l_committee": left.map(|x| x.1.as_str()).unwrap_or(""),
                                }));
                            }
                        }
                    }
                    return Ok(ReportDataset {
                        report_code: code.into(),
                        report_name: "Committee Door Call Sheet".into(),
                        report_name_ar: "كشف المناداة المعلق على باب اللجنة".into(),
                        org: org_context.clone(),
                        parameter_summary: Vec::new(),
                        columns: vec![
                            col(
                                "r_seq",
                                "#",
                                "م",
                                ColumnDataType::Sequence,
                                "4%",
                                ColumnAlign::Center,
                            ),
                            col(
                                "r_name",
                                "Name",
                                "الاسم",
                                ColumnDataType::Text,
                                "28%",
                                ColumnAlign::Start,
                            ),
                            col(
                                "r_seat",
                                "Seat",
                                "رقم الجلوس",
                                ColumnDataType::Text,
                                "10%",
                                ColumnAlign::Center,
                            ),
                            col(
                                "r_grade",
                                "Grade",
                                "الصف",
                                ColumnDataType::Text,
                                "8%",
                                ColumnAlign::Center,
                            ),
                            col(
                                "l_seq",
                                "#",
                                "م",
                                ColumnDataType::Sequence,
                                "4%",
                                ColumnAlign::Center,
                            ),
                            col(
                                "l_name",
                                "Name",
                                "الاسم",
                                ColumnDataType::Text,
                                "28%",
                                ColumnAlign::Start,
                            ),
                            col(
                                "l_seat",
                                "Seat",
                                "رقم الجلوس",
                                ColumnDataType::Text,
                                "10%",
                                ColumnAlign::Center,
                            ),
                            col(
                                "l_grade",
                                "Grade",
                                "الصف",
                                ColumnDataType::Text,
                                "8%",
                                ColumnAlign::Center,
                            ),
                        ],
                        total_count: paired_rows.len() as u64,
                        rows: paired_rows,
                        groups: None,
                        aggregations: None,
                        generated_at: Utc::now(),
                        generated_by: None,
                    });
                }

                let data_rows: Vec<serde_json::Value> = flat_rows
                    .iter()
                    .map(|(seq, c_code, c_name, loc, sub, name, seat, sec, c_id)| {
                        serde_json::json!({
                            "r_committee_id": c_id,
                            "seq": seq,
                            "committee_code": c_code,
                            "committee_name": c_name,
                            "location": loc,
                            "subgroup_label": sub,
                            "student_name": name,
                            "seating_number": seat,
                            "section_name": sec,
                        })
                    })
                    .collect();

                Ok(ReportDataset {
                    report_code: code.into(),
                    report_name: "Committee Distribution Roster".into(),
                    report_name_ar: "كشف توزيع الطلاب على اللجان".into(),
                    org: org_context.clone(),
                    parameter_summary: Vec::new(),
                    columns: vec![
                        col(
                            "seq",
                            "#",
                            "م",
                            ColumnDataType::Sequence,
                            "6%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "committee_code",
                            "Committee",
                            "اللجنة",
                            ColumnDataType::Text,
                            "10%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "subgroup_label",
                            "Grade",
                            "الصف",
                            ColumnDataType::Text,
                            "14%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "seating_number",
                            "Seat No.",
                            "رقم الجلوس",
                            ColumnDataType::Text,
                            "14%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "student_name",
                            "Student Name",
                            "الاسم",
                            ColumnDataType::Text,
                            "38%",
                            ColumnAlign::Start,
                        ),
                        col(
                            "section_name",
                            "Section",
                            "الشعبة",
                            ColumnDataType::Text,
                            "18%",
                            ColumnAlign::Center,
                        ),
                    ],
                    total_count: data_rows.len() as u64,
                    rows: data_rows,
                    groups: None,
                    aggregations: None,
                    generated_at: Utc::now(),
                    generated_by: None,
                })
            }
            "control.committee_door_sign" => {
                let mut sql = r#"SELECT
                    ec.code AS committee_code,
                    ec.name AS committee_name,ec.name_ar AS committee_name_ar,
                    COALESCE(ec.location, '') AS location,
                    ec.capacity,
                    ec.committee_type,
                    COUNT(DISTINCT eca.student_id) AS assigned_count
                FROM exam_committees ec
                LEFT JOIN exam_committee_assignments eca ON eca.committee_id = ec.id AND eca.org_id=ec.org_id AND eca.exam_session_id=ec.exam_session_id AND eca.exam_schedule_id IS NULL
                WHERE ec.org_id = $1 AND ec.exam_session_id = $2"#
                    .to_string();
                let mut vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into()];
                if let Some(cid) = committee_id {
                    sql.push_str(" AND ec.id = $3");
                    vals.push(cid.into());
                }
                sql.push_str(" GROUP BY ec.id,ec.code,ec.name,ec.name_ar,ec.location,ec.capacity,ec.committee_type,ec.sort_order ORDER BY ec.sort_order,ec.code");

                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(backend, &sql, vals))
                    .await
                    .map_err(|e| {
                        DomainError::Internal(format!("Committee sign query failed: {e}"))
                    })?;

                let mut data_rows = Vec::with_capacity(rows.len());
                for (idx, r) in rows.iter().enumerate() {
                    let committee_code = r
                        .try_get::<String>("", "committee_code")
                        .unwrap_or_default();
                    let committee_name = localized_field(r, "committee_name", arabic);
                    let seat_label = if committee_code.is_empty() {
                        committee_name.clone()
                    } else {
                        committee_code.clone()
                    };
                    data_rows.push(serde_json::json!({
                        "seq": idx + 1,
                        "committee_code": committee_code,
                        "committee_name": committee_name,
                        "door_title":if arabic{format!("اللجنة ( {seat_label} )")}else{format!("Committee {seat_label}")},
                        "location": r.try_get::<String>("", "location").unwrap_or_default(),
                        "capacity": r.try_get::<i32>("", "capacity").unwrap_or(0),
                        "assigned_count": r.try_get::<i64>("", "assigned_count").unwrap_or(0),
                    }));
                }

                Ok(ReportDataset {
                    report_code: code.into(),
                    report_name: "Committee Door Sign".into(),
                    report_name_ar: "بطاقة باب اللجنة".into(),
                    org: org_context.clone(),
                    parameter_summary: Vec::new(),
                    columns: vec![
                        col(
                            "committee_code",
                            "Committee",
                            "رقم اللجنة",
                            ColumnDataType::Text,
                            "20%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "committee_name",
                            "Title",
                            "اسم اللجنة",
                            ColumnDataType::Text,
                            "35%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "location",
                            "Location",
                            "الموقع",
                            ColumnDataType::Text,
                            "25%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "assigned_count",
                            "Students",
                            "عدد الطلاب",
                            ColumnDataType::Number,
                            "20%",
                            ColumnAlign::Center,
                        ),
                    ],
                    total_count: data_rows.len() as u64,
                    rows: data_rows,
                    groups: None,
                    aggregations: None,
                    generated_at: Utc::now(),
                    generated_by: None,
                })
            }
            "control.secret_handover" => {
                let sql = format!(
                    r#"SELECT
                            p.first_name,
                            p.middle_name,
                            p.last_name,
                            p.first_name_ar,
                            p.middle_name_ar,
                            p.last_name_ar,
                            p.display_name,
                            st.student_number,
                            sec.name AS section_name_en,
                            sec.name_ar AS section_name_ar,
                            COALESCE(sn.seating_number, '') AS seating_number,
                            snum.is_delivered,
                            COALESCE(CAST(snum.delivered_at AS TEXT), '') AS delivered_at
                        FROM secret_numbers snum
                        JOIN students st ON st.id = snum.student_id AND st.org_id=$1
                        LEFT JOIN persons p ON p.id = st.person_id AND (p.org_id=st.org_id OR p.org_id IS NULL)
                        LEFT JOIN seating_numbers sn ON sn.exam_session_id = snum.exam_session_id AND sn.student_id = snum.student_id AND (sn.org_id=$1 OR sn.org_id IS NULL)
                        LEFT JOIN sections sec ON sec.id = sn.section_id AND sec.org_id = st.org_id
                        WHERE (snum.org_id=$1 OR snum.org_id IS NULL) AND snum.exam_session_id = $2 AND snum.exam_schedule_id IS NULL
                        ORDER BY COALESCE(sn.sort_order, 2147483647), {sort_sql}"#
                );
                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(
                        backend,
                        &sql,
                        vec![org_id.into(), session_id.into()],
                    ))
                    .await
                    .map_err(|e| {
                        DomainError::Internal(format!("Secret handover query failed: {e}"))
                    })?;

                let mut data_rows = Vec::with_capacity(rows.len());
                for (idx, r) in rows.iter().enumerate() {
                    let delivered = r.try_get::<bool>("", "is_delivered").unwrap_or(false);
                    data_rows.push(serde_json::json!({
                        "seq": idx + 1,
                        "student_name": format_person_name_from_row(r, arabic),
                        "section_name": format_section_name_from_row(r, arabic),
                        "seating_number": r.try_get::<String>("", "seating_number").unwrap_or_default(),
                        "delivery_status": match (arabic,delivered) {
                            (true,true)=>"تم التسليم",(true,false)=>"لم يُسلّم",
                            (false,true)=>"Delivered",(false,false)=>"Pending",
                        },
                        "delivered_at": r.try_get::<String>("", "delivered_at").unwrap_or_default(),
                        "signature": "____________",
                    }));
                }

                Ok(ReportDataset {
                    report_code: code.into(),
                    report_name: "Secret Number Handover Report".into(),
                    report_name_ar: "كشف تسليم الأرقام السرية للطلاب".into(),
                    org: org_context.clone(),
                    parameter_summary: Vec::new(),
                    columns: vec![
                        col(
                            "seq",
                            "#",
                            "م",
                            ColumnDataType::Sequence,
                            "6%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "seating_number",
                            "Seat No.",
                            "رقم الجلوس",
                            ColumnDataType::Text,
                            "14%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "student_name",
                            "Student Name",
                            "اسم الطالب",
                            ColumnDataType::Text,
                            "34%",
                            ColumnAlign::Start,
                        ),
                        col(
                            "section_name",
                            "Section",
                            "الصف / الشعبة",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "delivery_status",
                            "Status",
                            "حالة التسليم",
                            ColumnDataType::Text,
                            "14%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "signature",
                            "Signature",
                            "التوقيع",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                    ],
                    total_count: data_rows.len() as u64,
                    rows: data_rows,
                    groups: None,
                    aggregations: None,
                    generated_at: Utc::now(),
                    generated_by: None,
                })
            }
            "control.secret_grade_sheet" => {
                let sid = schedule_id.ok_or_else(|| {
                    DomainError::Validation("exam_schedule_id is required for a grade sheet".into())
                })?;
                let vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into(), sid.into()];
                let sql = r#"SELECT snum.secret_number,sub.name AS subject_name,sub.name_ar AS subject_name_ar,CAST(sch.exam_date AS TEXT) AS exam_date,
                    CASE WHEN g.is_absent OR g.is_deprived OR g.is_excused OR COALESCE(g.is_exempt,FALSE)
                        THEN NULL ELSE CAST(g.score AS DOUBLE PRECISION) END AS score_value
                    FROM secret_numbers snum
                    JOIN exam_schedules sch ON sch.id=$3 AND sch.exam_session_id=$2
                      AND (sch.org_id=$1 OR sch.org_id IS NULL)
                    LEFT JOIN section_subjects ss ON ss.id=sch.section_subject_id AND ss.org_id=$1
                    LEFT JOIN subjects sub ON sub.id=COALESCE(sch.subject_id,ss.subject_id) AND sub.org_id=$1
                    JOIN seating_numbers sn ON sn.exam_session_id=$2 AND sn.student_id=snum.student_id
                        AND (sn.org_id=$1 OR sn.org_id IS NULL)
                    LEFT JOIN (
                    SELECT student_id,is_absent,is_deprived,is_excused,is_exempt,score,
                        ROW_NUMBER() OVER (PARTITION BY student_id ORDER BY updated_at DESC,id DESC) AS rn
                    FROM grades WHERE org_id=$1 AND exam_session_id=$2 AND exam_schedule_id=$3
                ) g ON g.rn=1 AND g.student_id=snum.student_id
                    WHERE (snum.org_id=$1 OR snum.org_id IS NULL) AND snum.exam_session_id=$2
                      AND (snum.exam_schedule_id=sch.id OR (snum.exam_schedule_id IS NULL AND NOT EXISTS (
                          SELECT 1 FROM secret_numbers specific WHERE specific.exam_session_id=$2
                          AND specific.exam_schedule_id=sch.id AND specific.student_id=snum.student_id AND (specific.org_id=$1 OR specific.org_id IS NULL))))
                      AND (COALESCE(sch.section_id,ss.section_id) IS NULL OR sn.section_id=COALESCE(sch.section_id,ss.section_id))
                      AND (sch.grade_level_id IS NULL OR sn.grade_level_id=sch.grade_level_id)
                    ORDER BY snum.secret_number"#;
                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(backend, sql, vals))
                    .await
                    .map_err(|e| {
                        DomainError::Internal(format!("Secret grade sheet query failed: {e}"))
                    })?;

                let raw_items: Vec<(String, Option<f64>)> = rows
                    .iter()
                    .map(|r| {
                        let number = r
                            .try_get::<String>("", "secret_number")
                            .map_err(read_error)?;
                        let score = r
                            .try_get::<Option<f64>>("", "score_value")
                            .map_err(read_error)?;
                        Ok((number, score))
                    })
                    .collect::<Result<_, DomainError>>()?;

                let block_rows = 35usize;
                let page_items = block_rows * 3;
                let mut data_rows = Vec::new();
                for (page_idx, chunk) in raw_items.chunks(page_items).enumerate() {
                    let base = page_idx * page_items;
                    for i in 0..block_rows.min(chunk.len()) {
                        let c1 = chunk.get(i);
                        let c2 = chunk.get(block_rows + i);
                        let c3 = chunk.get(block_rows * 2 + i);
                        data_rows.push(serde_json::json!({
                            "subject_name":localized_field(&rows[0],"subject_name",arabic),"exam_date":rows[0].try_get::<String>("","exam_date").map_err(read_error)?,
                            "seq1": c1.map(|_|base + i + 1),
                            "secret1": c1.map(|x| x.0.as_str()).unwrap_or(""),
                            "score1": c1.and_then(|x| x.1),
                            "seq2": c2.map(|_|base + block_rows + i + 1),
                            "secret2": c2.map(|x| x.0.as_str()).unwrap_or(""),
                            "score2": c2.and_then(|x| x.1),
                            "seq3": c3.map(|_|base + block_rows * 2 + i + 1),
                            "secret3": c3.map(|x| x.0.as_str()).unwrap_or(""),
                            "score3": c3.and_then(|x| x.1),
                        }));
                    }
                }

                Ok(ReportDataset {
                    report_code: code.into(),
                    report_name: "Control Secret Grade Entry Sheet".into(),
                    report_name_ar: "كشف رصد الدرجات السري للكنترول".into(),
                    org: org_context.clone(),
                    parameter_summary: Vec::new(),
                    columns: vec![
                        col(
                            "seq1",
                            "#",
                            "م",
                            ColumnDataType::Sequence,
                            "4%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "secret1",
                            "Secret",
                            "الرقم السري",
                            ColumnDataType::Text,
                            "11%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "score1",
                            "Score",
                            "الدرجة",
                            ColumnDataType::Number,
                            "9%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "seq2",
                            "#",
                            "م",
                            ColumnDataType::Sequence,
                            "4%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "secret2",
                            "Secret",
                            "الرقم السري",
                            ColumnDataType::Text,
                            "11%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "score2",
                            "Score",
                            "الدرجة",
                            ColumnDataType::Number,
                            "9%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "seq3",
                            "#",
                            "م",
                            ColumnDataType::Sequence,
                            "4%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "secret3",
                            "Secret",
                            "الرقم السري",
                            ColumnDataType::Text,
                            "11%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "score3",
                            "Score",
                            "الدرجة",
                            ColumnDataType::Number,
                            "9%",
                            ColumnAlign::Center,
                        ),
                    ],
                    total_count: data_rows.len() as u64,
                    rows: data_rows,
                    groups: None,
                    aggregations: None,
                    generated_at: Utc::now(),
                    generated_by: None,
                })
            }
            "control.detailed_grade_sheet" => {
                let sid = schedule_id.ok_or_else(|| {
                    DomainError::Validation("exam_schedule_id is required for a grade sheet".into())
                })?;
                let vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into(), sid.into()];
                let sql = format!(
                    r#"SELECT
                    sub.name AS subject_name,sub.name_ar AS subject_name_ar,CAST(sch.exam_date AS TEXT) AS exam_date,
                    sec.name AS section_name_en,
                    sec.name_ar AS section_name_ar,
                    p.first_name,
                    p.middle_name,
                    p.last_name,
                    p.first_name_ar,
                    p.middle_name_ar,
                    p.last_name_ar,
                    p.display_name,
                    st.student_number,
                    COALESCE(sn.seating_number, '') AS seating_number,
                    COALESCE(ec.code, '') AS committee_code,
                    COALESCE(snum.secret_number, '') AS secret_number,
                    CASE WHEN g.is_absent OR g.is_deprived OR g.is_excused OR COALESCE(g.is_exempt,FALSE) THEN NULL ELSE CAST(g.score AS DOUBLE PRECISION) END AS score_value,
                    COALESCE(g.notes, '') AS notes
                FROM seating_numbers sn
                JOIN exam_schedules sch ON sch.id=$3 AND sch.exam_session_id=sn.exam_session_id
                    AND (sch.org_id=$1 OR sch.org_id IS NULL)
                JOIN students st ON st.id=sn.student_id AND st.org_id=$1
                LEFT JOIN persons p ON p.id=st.person_id AND (p.org_id=$1 OR p.org_id IS NULL)
                LEFT JOIN section_subjects ss ON ss.id=sch.section_subject_id AND ss.org_id=$1
                LEFT JOIN subjects sub ON sub.id=COALESCE(sch.subject_id,ss.subject_id) AND sub.org_id=$1
                LEFT JOIN sections sec ON sec.id=sn.section_id AND sec.org_id=$1
                LEFT JOIN exam_committee_assignments eca ON eca.exam_session_id=sn.exam_session_id
                    AND eca.student_id=sn.student_id AND eca.org_id=$1
                    AND (eca.exam_schedule_id=sch.id OR (eca.exam_schedule_id IS NULL AND NOT EXISTS (
                      SELECT 1 FROM exam_committee_assignments a WHERE a.exam_schedule_id=sch.id
                      AND a.student_id=sn.student_id AND a.org_id=$1 AND a.exam_session_id=sn.exam_session_id)))
                LEFT JOIN exam_committees ec ON ec.id=COALESCE(eca.committee_id,sn.committee_id)
                    AND ec.org_id=$1 AND ec.exam_session_id=sn.exam_session_id
                LEFT JOIN secret_numbers snum ON snum.exam_session_id=sn.exam_session_id
                    AND snum.student_id=sn.student_id AND (snum.org_id=$1 OR snum.org_id IS NULL)
                    AND (snum.exam_schedule_id=sch.id OR (snum.exam_schedule_id IS NULL AND NOT EXISTS (
                      SELECT 1 FROM secret_numbers n WHERE n.exam_schedule_id=sch.id AND n.student_id=sn.student_id
                      AND (n.org_id=$1 OR n.org_id IS NULL) AND n.exam_session_id=sn.exam_session_id)))
                LEFT JOIN (
                    SELECT student_id,is_absent,is_deprived,is_excused,is_exempt,score,notes,
                        ROW_NUMBER() OVER (PARTITION BY student_id ORDER BY updated_at DESC,id DESC) AS rn
                    FROM grades WHERE org_id=$1 AND exam_session_id=$2 AND exam_schedule_id=$3
                ) g ON g.rn=1 AND g.student_id=sn.student_id
                WHERE (sn.org_id=$1 OR sn.org_id IS NULL) AND sn.exam_session_id=$2
                  AND (COALESCE(sch.section_id,ss.section_id) IS NULL OR sn.section_id=COALESCE(sch.section_id,ss.section_id))
                  AND (sch.grade_level_id IS NULL OR sn.grade_level_id=sch.grade_level_id)
                ORDER BY COALESCE(sn.sort_order, 2147483647), {sort_sql}"#
                );
                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(backend, &sql, vals))
                    .await
                    .map_err(|e| {
                        DomainError::Internal(format!("Detailed grade sheet query failed: {e}"))
                    })?;

                let mut data_rows = Vec::with_capacity(rows.len());
                for (idx, r) in rows.iter().enumerate() {
                    data_rows.push(serde_json::json!({
                        "seq": idx + 1,
                        "subject_name":localized_field(r,"subject_name",arabic),"exam_date":r.try_get::<String>("","exam_date").map_err(read_error)?,
                        "section_name": format_section_name_from_row(r, arabic),
                        "student_name": format_person_name_from_row(r, arabic),
                        "seating_number": r.try_get::<String>("", "seating_number").unwrap_or_default(),
                        "committee_code": r.try_get::<String>("", "committee_code").unwrap_or_default(),
                        "secret_number": r.try_get::<String>("", "secret_number").unwrap_or_default(),
                        "score": r.try_get::<Option<f64>>("", "score_value").map_err(read_error)?,
                        "notes": r.try_get::<String>("", "notes").unwrap_or_default(),
                    }));
                }

                Ok(ReportDataset {
                    report_code: code.into(),
                    report_name: "Detailed Control Grade Sheet".into(),
                    report_name_ar: "كشف درجات الكنترول التفصيلي".into(),
                    org: org_context.clone(),
                    parameter_summary: Vec::new(),
                    columns: vec![
                        col(
                            "seq",
                            "#",
                            "م",
                            ColumnDataType::Sequence,
                            "5%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "section_name",
                            "Grade",
                            "الصف",
                            ColumnDataType::Text,
                            "12%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "student_name",
                            "Student Name",
                            "الاسم",
                            ColumnDataType::Text,
                            "28%",
                            ColumnAlign::Start,
                        ),
                        col(
                            "seating_number",
                            "Seat No.",
                            "رقم الجلوس",
                            ColumnDataType::Text,
                            "11%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "committee_code",
                            "Comm.",
                            "اللجنة",
                            ColumnDataType::Text,
                            "9%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "secret_number",
                            "Secret No.",
                            "الرقم السري",
                            ColumnDataType::Text,
                            "11%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "score",
                            "Score",
                            "الدرجة",
                            ColumnDataType::Number,
                            "10%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "notes",
                            "Notes",
                            "ملاحظة",
                            ColumnDataType::Text,
                            "14%",
                            ColumnAlign::Start,
                        ),
                    ],
                    total_count: data_rows.len() as u64,
                    rows: data_rows,
                    groups: None,
                    aggregations: None,
                    generated_at: Utc::now(),
                    generated_by: None,
                })
            }
            "control.exam_schedule" => {
                let view = ScheduleView::parse(parameters.get("schedule_view"))?;
                let mut sql = String::from(
                    r#"SELECT es.id, CAST(es.exam_date AS TEXT) AS exam_date,
                    CAST(es.start_time AS TEXT) AS start_time, CAST(es.end_time AS TEXT) AS end_time,
                    xs.name AS session_name, xs.name_ar AS session_name_ar,
                    ap.name AS period_name, ap.name_ar AS period_name_ar,
                    sub.name AS subject_name, sub.name_ar AS subject_name_ar,
                    COALESCE(es.subject_id,ss.subject_id) AS resolved_subject_id,sub.code AS subject_code, sec.name AS section_name, sec.name_ar AS section_name_ar,
                    COALESCE(NULLIF(ou.name, ''),NULLIF(sec.level, ''), '') AS grade_name,
                    COALESCE(NULLIF(ou.name_ar, ''),NULLIF(ou.name, ''),NULLIF(sec.level, ''), '') AS grade_name_ar,
                    COALESCE(es.notes,'') AS notes, es.exam_type, es.component_code,
                    es.max_score, es.passing_score,
                    p.first_name, p.middle_name, p.last_name, p.first_name_ar, p.middle_name_ar,
                    p.last_name_ar, p.display_name, emp.employee_number AS student_number
                    FROM exam_schedules es
                    JOIN exam_sessions xs ON xs.id=es.exam_session_id AND xs.org_id=$1
                    LEFT JOIN academic_periods ap ON ap.id=xs.period_id AND ap.org_id=xs.org_id
                    LEFT JOIN section_subjects ss ON ss.id=es.section_subject_id AND ss.org_id=xs.org_id
                    LEFT JOIN subjects sub ON sub.id=COALESCE(es.subject_id,ss.subject_id) AND sub.org_id=xs.org_id
                    LEFT JOIN sections sec ON sec.id=COALESCE(es.section_id,ss.section_id) AND sec.org_id=xs.org_id
                    LEFT JOIN org_units ou ON ou.id=es.grade_level_id AND ou.org_id=xs.org_id
                    LEFT JOIN employees emp ON emp.id=ss.instructor_id AND emp.org_id=xs.org_id
                    LEFT JOIN persons p ON p.id=emp.person_id
                    WHERE es.exam_session_id=$2 AND (es.org_id=xs.org_id OR es.org_id IS NULL)"#,
                );
                let mut vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into()];
                for (field, value) in [
                    ("es.id", schedule_id),
                    ("COALESCE(es.section_id,ss.section_id)", section_id),
                    ("COALESCE(es.subject_id,ss.subject_id)", subject_id),
                    ("ss.instructor_id", teacher_id),
                ] {
                    if let Some(id) = value {
                        vals.push(id.into());
                        sql.push_str(&format!(" AND {field} = ${}", vals.len()));
                    }
                }
                if let Some(date) = date {
                    vals.push(date.into());
                    sql.push_str(&format!(" AND es.exam_date = ${}", vals.len()));
                }
                sql.push_str(" ORDER BY es.exam_date,es.start_time,es.end_time,subject_name,section_name,es.id");
                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(backend, sql, vals))
                    .await
                    .map_err(|e| {
                        DomainError::Internal(format!("Exam schedule query failed: {e}"))
                    })?;
                let mut halls: HashMap<Uuid, Vec<String>> = HashMap::new();
                let mut supervisors: HashMap<Uuid, Vec<String>> = HashMap::new();
                let duties=self.db.query_all(Statement::from_sql_and_values(backend,
                    "SELECT ep.exam_schedule_id, r.name AS room_name, r.name_ar AS room_name_ar,
                        p.first_name,p.middle_name,p.last_name,p.first_name_ar,p.middle_name_ar,p.last_name_ar,
                        p.display_name,e.employee_number AS student_number,ep.is_chief
                     FROM exam_proctors ep JOIN exam_schedules sch ON sch.id=ep.exam_schedule_id
                     JOIN exam_sessions xs ON xs.id=sch.exam_session_id
                     JOIN employees e ON e.id=ep.teacher_id AND e.org_id=xs.org_id
                     JOIN rooms r ON r.id=ep.room_id AND r.org_id=xs.org_id
                     LEFT JOIN persons p ON p.id=e.person_id
                     WHERE xs.org_id=$1 AND xs.id=$2 ORDER BY ep.is_chief DESC,r.name,e.employee_number",
                    vec![org_id.into(),session_id.into()])).await
                    .map_err(|e|DomainError::Internal(format!("Exam duty query failed: {e}")))?;
                for duty in duties {
                    let id = duty
                        .try_get::<Uuid>("", "exam_schedule_id")
                        .map_err(read_error)?;
                    let rooms = halls.entry(id).or_default();
                    let room = localized_field(&duty, "room_name", arabic);
                    if !rooms.contains(&room) {
                        rooms.push(room);
                    }
                    let mut teacher = format_person_name_from_row(&duty, arabic);
                    if duty.try_get::<bool>("", "is_chief").map_err(read_error)? {
                        teacher.push_str(if arabic { " (رئيس)" } else { " (Chief)" });
                    }
                    supervisors.entry(id).or_default().push(teacher);
                }
                let weekdays = if arabic {
                    [
                        "الإثنين",
                        "الثلاثاء",
                        "الأربعاء",
                        "الخميس",
                        "الجمعة",
                        "السبت",
                        "الأحد",
                    ]
                } else {
                    [
                        "Monday",
                        "Tuesday",
                        "Wednesday",
                        "Thursday",
                        "Friday",
                        "Saturday",
                        "Sunday",
                    ]
                };
                let mut entries = Vec::with_capacity(rows.len());
                for r in &rows {
                    let id = r.try_get::<Uuid>("", "id").map_err(read_error)?;
                    let field = |k: &str| localized_field(r, k, arabic);
                    let date = r.try_get::<String>("", "exam_date").map_err(read_error)?;
                    let day = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                        .map_err(|e| DomainError::Internal(format!("Invalid exam date: {e}")))?;
                    let slot_start = r.try_get::<String>("", "start_time").map_err(read_error)?;
                    let slot_end = r.try_get::<String>("", "end_time").map_err(read_error)?;
                    let from = slot_start.get(..5).unwrap_or(&slot_start);
                    let to = slot_end.get(..5).unwrap_or(&slot_end);
                    let duration = chrono::NaiveTime::parse_from_str(to, "%H:%M")
                        .and_then(|end| {
                            chrono::NaiveTime::parse_from_str(from, "%H:%M")
                                .map(|start| (end - start).num_minutes())
                        })
                        .map_err(|e| DomainError::Internal(format!("Invalid exam time: {e}")))?;
                    let section = field("section_name");
                    let level = field("grade_name");
                    let section = section.trim();
                    let grade = level.trim();
                    let audience = match (grade.is_empty(), section.is_empty()) {
                        (true, true) => if arabic {
                            "جميع الشعب"
                        } else {
                            "All sections"
                        }
                        .to_owned(),
                        (false, true) => grade.to_owned(),
                        (true, false) => section.to_owned(),
                        (false, false)
                            if section == grade
                                || section.starts_with(&format!("{grade} "))
                                || grade_index(grade)
                                    .is_some_and(|g| grade_index(section) == Some(g)) =>
                        {
                            section.to_owned()
                        }
                        _ => format!("{grade} ({section})"),
                    };
                    let subject_id = r
                        .try_get::<Option<Uuid>>("", "resolved_subject_id")
                        .map_err(read_error)?;
                    let mut subject = field("subject_name");
                    let normalized = normalized_subject(&subject);
                    if subject.trim().is_empty() {
                        subject = field("subject_code");
                        if subject.trim().is_empty() {
                            subject = if arabic {
                                "مادة غير محددة"
                            } else {
                                "Unspecified subject"
                            }
                            .to_owned();
                        }
                    }
                    let identity = match view {
                        ScheduleView::Shared if !normalized.is_empty() => normalized,
                        ScheduleView::Shared | ScheduleView::SubjectId => {
                            subject_id.unwrap_or(id).to_string()
                        }
                        ScheduleView::Detailed => id.to_string(),
                    };
                    let slot = ExamSlot {
                        date: date.clone(),
                        start: slot_start.clone(),
                        end: slot_end.clone(),
                        subject: identity,
                        exam_type: field("exam_type"),
                        component: field("component_code"),
                        notes: field("notes").trim().to_owned(),
                    };
                    let mut row = serde_json::json!({
                        "session_name":field("session_name"),"period_name":field("period_name"),
                        "exam_date":date,"day_name":weekdays[chrono::Datelike::weekday(&day).num_days_from_monday() as usize],
                        "start_time":from,"end_time":to,"duration_minutes":duration,
                        "subject_name":subject,"subject_code":field("subject_code"),
                        "section_name":if section.is_empty() && grade.is_empty(){audience.as_str()}else{section},"grade_name":grade,"audience":audience,
                        "detailed": view==ScheduleView::Detailed,
                        "schedule_heading":if arabic {"جدول الاختبارات"} else {"Examination schedule"},
                        "signature_left":if arabic {"الاعتماد"} else {"Approved by"},
                        "signature_right":if arabic {"إعداد"} else {"Prepared by"},
                        "instructor_name":format_person_name_from_row(r,arabic),
                        "room_name":halls.get(&id).map(|v|v.join("، ")).unwrap_or_default(),
                        "proctor_names":supervisors.get(&id).map(|v|v.join("، ")).unwrap_or_default(),
                        "exam_type":field("exam_type"),"component_code":field("component_code"),"notes":field("notes"),
                    });
                    for key in ["max_score", "passing_score"] {
                        row[key] = serde_json::json!(
                            r.try_get::<Option<f64>>("", key).map_err(read_error)?
                        );
                    }
                    entries.push((slot, row));
                }
                let data_rows = schedule_rows(entries, arabic);
                let has_rooms = data_rows.iter().any(|row| {
                    row["room_name"]
                        .as_str()
                        .is_some_and(|v| !v.trim().is_empty())
                });
                let mut columns = schedule_columns(view == ScheduleView::Detailed, has_rooms);
                if view == ScheduleView::Detailed {
                    columns.extend([
                        col(
                            "subject_code",
                            "Subject code",
                            "رمز المادة",
                            ColumnDataType::Text,
                            "12%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "instructor_name",
                            "Instructor",
                            "المعلم",
                            ColumnDataType::Text,
                            "18%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "proctor_names",
                            "Proctors",
                            "المراقبون",
                            ColumnDataType::Text,
                            "24%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "exam_type",
                            "Exam type",
                            "نوع الاختبار",
                            ColumnDataType::Text,
                            "12%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "component_code",
                            "Component",
                            "المكوّن",
                            ColumnDataType::Text,
                            "12%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "notes",
                            "Notes",
                            "ملاحظات",
                            ColumnDataType::Text,
                            "22%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "session_name",
                            "Session",
                            "الجلسة",
                            ColumnDataType::Text,
                            "20%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "period_name",
                            "Period",
                            "الفترة",
                            ColumnDataType::Text,
                            "20%",
                            ColumnAlign::Center,
                        ),
                    ]);
                }
                Ok(ReportDataset {
                    report_code: code.into(),
                    report_name: "Exam Schedule".into(),
                    report_name_ar: "جدول الاختبارات".into(),
                    org: org_context.clone(),
                    parameter_summary: Vec::new(),
                    columns,
                    total_count: data_rows.len() as u64,
                    rows: data_rows,
                    groups: None,
                    aggregations: None,
                    generated_at: Utc::now(),
                    generated_by: None,
                })
            }
            "control.reconciliation_audit" => {
                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(
                        backend,
                        r#"WITH candidates AS (
                    SELECT DISTINCT sch.id AS exam_id, sn.student_id, sch.exam_date, sch.start_time,
                        COALESCE(NULLIF(sub.name_ar,''),sub.name,'') AS subject_name,
                        COALESCE(NULLIF(sec.name_ar,''),sec.name,'') AS section_name,
                        COALESCE(sch.passing_score,sch.max_score / 2.0,50.0) AS pass_mark,
                        xs.status AS stage, COALESCE(CAST(xs.grades_approved_at AS TEXT),'') AS approved_at
                    FROM exam_sessions xs
                    JOIN exam_schedules sch ON sch.exam_session_id=xs.id AND (sch.org_id=xs.org_id OR sch.org_id IS NULL)
                    LEFT JOIN section_subjects ss ON ss.id=sch.section_subject_id AND ss.org_id=xs.org_id
                    LEFT JOIN subjects sub ON sub.id=COALESCE(sch.subject_id,ss.subject_id) AND sub.org_id=xs.org_id
                    LEFT JOIN sections sec ON sec.id=COALESCE(sch.section_id,ss.section_id) AND sec.org_id=xs.org_id
                    JOIN seating_numbers sn ON sn.exam_session_id=xs.id AND (sn.org_id=xs.org_id OR sn.org_id IS NULL)
                        AND (COALESCE(sch.section_id,ss.section_id) IS NULL OR sn.section_id=COALESCE(sch.section_id,ss.section_id))
                        AND (sch.grade_level_id IS NULL OR sn.grade_level_id=sch.grade_level_id)
                    WHERE xs.org_id=$1 AND xs.id=$2
                ), marks AS (
                    SELECT exam_schedule_id,student_id,
                       ROW_NUMBER() OVER (PARTITION BY exam_schedule_id,student_id ORDER BY updated_at DESC,id DESC) AS rn,
                       CASE WHEN is_absent OR is_deprived OR is_excused OR COALESCE(is_exempt,FALSE)
                            THEN NULL ELSE CAST(score AS DOUBLE PRECISION) END AS mark
                    FROM grades WHERE org_id=$1 AND exam_session_id=$2
                ), attendance AS (
                    SELECT exam_schedule_id,student_id,status,
                        ROW_NUMBER() OVER (PARTITION BY exam_schedule_id,student_id ORDER BY updated_at DESC,id DESC) AS rn
                    FROM attendances WHERE org_id=$1 AND exam_session_id=$2
                )
                SELECT c.stage,c.approved_at,c.subject_name,c.section_name,CAST(c.exam_date AS TEXT) AS exam_date,
                    COUNT(*) AS total_candidates,
                    COUNT(CASE WHEN a.status='present' THEN 1 END) AS present_count,
                    COUNT(CASE WHEN a.status='absent' THEN 1 END) AS absent_count,
                    COUNT(g.mark) AS graded_count,
                    COUNT(CASE WHEN g.mark>=c.pass_mark THEN 1 END) AS passed_count,
                    COUNT(CASE WHEN g.mark<c.pass_mark THEN 1 END) AS failed_count
                FROM candidates c
                LEFT JOIN marks g ON g.exam_schedule_id=c.exam_id AND g.student_id=c.student_id AND g.rn=1
                LEFT JOIN attendance a ON a.exam_schedule_id=c.exam_id AND a.student_id=c.student_id AND a.rn=1
                GROUP BY c.exam_id,c.stage,c.approved_at,c.exam_date,c.start_time,c.subject_name,c.section_name
                ORDER BY c.exam_date,c.start_time,c.subject_name,c.section_name,c.exam_id"#,
                        vec![org_id.into(), session_id.into()],
                    ))
                    .await
                    .map_err(|e| DomainError::Internal(format!("Audit report query failed: {e}")))?;

                let mut data_rows = Vec::with_capacity(rows.len());
                for (idx, r) in rows.iter().enumerate() {
                    data_rows.push(serde_json::json!({
                        "seq": idx + 1,
                        "subject_name": r.try_get::<String>("","subject_name").map_err(read_error)?,
                        "section_name": r.try_get::<String>("","section_name").map_err(read_error)?,
                        "exam_date": r.try_get::<String>("","exam_date").map_err(read_error)?,
                        "stage": r.try_get::<String>("", "stage").unwrap_or_default(),
                        "total_candidates": r.try_get::<i64>("","total_candidates").map_err(read_error)?,
                        "present_count": r.try_get::<i64>("","present_count").map_err(read_error)?,
                        "absent_count": r.try_get::<i64>("","absent_count").map_err(read_error)?,
                        "graded_count": r.try_get::<i64>("","graded_count").map_err(read_error)?,
                        "passed_count": r.try_get::<i64>("","passed_count").map_err(read_error)?,
                        "failed_count": r.try_get::<i64>("","failed_count").map_err(read_error)?,
                        "approved_at": r.try_get::<String>("", "approved_at").unwrap_or_default(),
                    }));
                }

                Ok(ReportDataset {
                    report_code: code.into(),
                    report_name: "Control Reconciliation & Approval Report".into(),
                    report_name_ar: "تقرير المراجعة والتدقيق واعتماد الدرجات".into(),
                    org: org_context.clone(),
                    parameter_summary: Vec::new(),
                    columns: vec![
                        col(
                            "exam_date",
                            "Exam date",
                            "تاريخ الاختبار",
                            ColumnDataType::Text,
                            "11%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "subject_name",
                            "Subject",
                            "المادة",
                            ColumnDataType::Text,
                            "14%",
                            ColumnAlign::Start,
                        ),
                        col(
                            "section_name",
                            "Section",
                            "الشعبة",
                            ColumnDataType::Text,
                            "11%",
                            ColumnAlign::Start,
                        ),
                        col(
                            "seq",
                            "#",
                            "م",
                            ColumnDataType::Sequence,
                            "6%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "stage",
                            "Stage",
                            "المرحلة",
                            ColumnDataType::Text,
                            "12%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "total_candidates",
                            "Candidates",
                            "المتقدمون",
                            ColumnDataType::Number,
                            "11%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "present_count",
                            "Present",
                            "الحضور",
                            ColumnDataType::Number,
                            "10%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "absent_count",
                            "Absent",
                            "الغياب",
                            ColumnDataType::Number,
                            "10%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "graded_count",
                            "Graded",
                            "المرصود",
                            ColumnDataType::Number,
                            "10%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "passed_count",
                            "Passed",
                            "الناجحون",
                            ColumnDataType::Number,
                            "10%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "failed_count",
                            "Failed",
                            "الراسبون",
                            ColumnDataType::Number,
                            "10%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "approved_at",
                            "Approved At",
                            "تاريخ الاعتماد",
                            ColumnDataType::Text,
                            "21%",
                            ColumnAlign::Center,
                        ),
                    ],
                    total_count: data_rows.len() as u64,
                    rows: data_rows,
                    groups: None,
                    aggregations: None,
                    generated_at: Utc::now(),
                    generated_by: None,
                })
            }
            _ => Err(DomainError::NotFound(
                "Unknown control report provider".into(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audience_never_expands_missing_grades_or_ambiguous_sections() {
        let audience =
            |names: &[&str]| schedule_audience(names.iter().map(|s| s.to_string()).collect(), true);
        assert_eq!(
            audience(&["السادس", "الأول", "الثالث", "الأول"]),
            "الأول، الثالث، السادس"
        );
        assert_eq!(audience(&["الأول (ب)", "الأول (أ)"]), "الأول (أ)، الأول (ب)");
        assert_eq!(
            audience(&["الأول", "الثاني", "الثالث", "الخامس"]),
            "من الأول إلى الثالث، الخامس"
        );
        assert_eq!(grade_index("G01"), Some(1));
        assert_eq!(grade_index("G01 (أ)"), None);
        assert_eq!(grade_index("G002-A"), None);
        assert_eq!(audience(&["٥", "٣", "٤"]), "من ٣ إلى ٥");
    }

    #[test]
    fn shared_slots_keep_exam_components_times_and_room_assignments_separate() {
        let entry = |section: &str, hall: &str, end: &str, component: &str| {
            let slot = ExamSlot {
                date: "2026-04-15".into(),
                start: "08:00".into(),
                end: end.into(),
                subject: normalized_subject("التربية الإسلامية"),
                exam_type: "written".into(),
                component: component.into(),
                notes: String::new(),
            };
            (
                slot,
                serde_json::json!({"audience":section,"room_name":hall}),
            )
        };
        let rows = schedule_rows(
            vec![
                entry("الأول", "قاعة أ", "10:00", "final"),
                entry("الثاني", "قاعة ب", "10:00", "final"),
                entry("الثالث", "قاعة ج", "09:30", "final"),
                entry("الرابع", "قاعة د", "10:00", "oral"),
            ],
            true,
        );
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["audience"], "الأول (قاعة أ)، الثاني (قاعة ب)");
        assert_eq!(rows[0]["room_name"], "");
        assert_eq!(rows[0]["assignment_total"], 4);
        assert_eq!(rows[1]["room_name"], "قاعة ج");
        assert_eq!(rows[2]["seq"], 3);
    }

    #[tokio::test]
    async fn schedule_and_audit_respect_scope_and_latest_marks() {
        let db = sea_orm::Database::connect("sqlite::memory:").await.unwrap();
        let org = Uuid::new_v4();
        let session = Uuid::new_v4();
        let section = Uuid::new_v4();
        let subject = Uuid::new_v4();
        let exam = Uuid::new_v4();
        let teacher = Uuid::new_v4();
        for ddl in [
            "CREATE TABLE exam_sessions(id BLOB,org_id BLOB,name,name_ar,period_id,status,grades_approved_at)",
            "CREATE TABLE exam_schedules(id BLOB,exam_session_id BLOB,org_id BLOB,exam_date,start_time,end_time,notes,exam_type,component_code,max_score REAL,passing_score REAL,section_subject_id,subject_id,section_id,grade_level_id)",
            "CREATE TABLE academic_periods(id,org_id,name,name_ar)",
            "CREATE TABLE section_subjects(id,org_id,subject_id,section_id,instructor_id)",
            "CREATE TABLE subjects(id,org_id,name,name_ar,code)",
            "CREATE TABLE sections(id,org_id,name,name_ar,level)",
            "CREATE TABLE org_units(id,org_id,name,name_ar)",
            "CREATE TABLE employees(id,org_id,person_id,employee_number)",
            "CREATE TABLE persons(id,org_id,first_name,middle_name,last_name,first_name_ar,middle_name_ar,last_name_ar,display_name,normalized_name)",
            "CREATE TABLE exam_proctors(exam_schedule_id,teacher_id,room_id,is_chief)",
            "CREATE TABLE rooms(id,org_id,name,name_ar)",
            "CREATE TABLE secret_numbers(org_id,exam_session_id,exam_schedule_id,student_id,secret_number)",
            "CREATE TABLE grades(id,org_id,exam_session_id,exam_schedule_id,student_id,updated_at,is_absent,is_deprived,is_excused,is_exempt,score,notes)",
            "CREATE TABLE attendances(id,org_id,exam_session_id,exam_schedule_id,student_id,updated_at,status)",
            "CREATE TABLE seating_numbers(org_id,exam_session_id,student_id,section_id,grade_level_id,seating_number,room_id,committee_id,sort_order)",
        ] {
            db.execute_unprepared(ddl).await.unwrap();
        }
        for sql in [
            "INSERT INTO exam_sessions VALUES ($2,$1,'Final','النهائي',NULL,'approved',NULL)",
            "CREATE TABLE students(id,org_id,person_id,student_number,created_at)",
            "CREATE TABLE exam_committee_assignments(org_id,exam_session_id,exam_schedule_id,student_id,committee_id,section_id,seat_position,subgroup_label)",
            "CREATE TABLE exam_committees(id BLOB,org_id,exam_session_id,code,room_id,name,name_ar,location,capacity,sort_order)",
            "INSERT INTO students VALUES (1,$1,NULL,'001',1),(2,$1,NULL,'002',2),(3,$1,NULL,'003',3),(4,$1,NULL,'004',4)",
            "INSERT INTO rooms VALUES ($4,$1,'Room A','قاعة أ')",
            "INSERT INTO employees VALUES ($6,$1,NULL,'T10')",
            "INSERT INTO exam_proctors VALUES ($5,$6,$4,1)",
            "INSERT INTO exam_committees VALUES ($3,$1,$2,'C1',$4,'First','اللجنة الأولى','A',40,1)",
            "INSERT INTO subjects VALUES ($4,$1,'Math','رياضيات','M')",
            "INSERT INTO sections VALUES ($3,$1,'A','أ','9')",
            "INSERT INTO section_subjects VALUES (1,$1,$4,$3,$6)",
            "INSERT INTO exam_schedules VALUES ($5,$2,$1,'2026-04-12','08:30:00','10:00:00',NULL,'written','final',100,65,1,NULL,NULL,NULL)",
            "INSERT INTO seating_numbers(org_id,exam_session_id,student_id,section_id,grade_level_id,seating_number,room_id) VALUES ($1,$2,1,$3,NULL,'101',NULL),($1,$2,2,$3,NULL,'102',NULL),($1,$2,3,$3,NULL,'103',NULL),($1,$2,4,9,NULL,'104',NULL)",
            "INSERT INTO secret_numbers VALUES ($1,$2,NULL,1,'A'),($1,$2,$5,1,'B'),($1,$2,NULL,2,'C'),($1,$2,NULL,4,'D')",
            "INSERT INTO grades(id,org_id,exam_session_id,exam_schedule_id,student_id,updated_at,is_absent,is_deprived,is_excused,is_exempt,score) VALUES (1,$1,$2,$5,1,1,0,0,0,0,35),(2,$1,$2,$5,1,2,0,0,0,0,65),(3,$1,$2,$5,2,1,0,0,0,0,60),(4,$1,$2,$5,3,1,1,0,0,0,0),(5,$1,$2,8,2,2,0,0,0,0,95)",
            "INSERT INTO attendances VALUES (1,$1,$2,$5,1,1,'present'),(2,$1,$2,$5,3,1,'absent')",
        ] {
            let count = (1..=6)
                .rev()
                .find(|n| sql.contains(&format!("${n}")))
                .unwrap_or(0);
            db.execute(Statement::from_sql_and_values(
                db.get_database_backend(),
                sql.replace('$', "?"),
                [org, session, section, subject, exam, teacher]
                    .into_iter()
                    .take(count)
                    .map(sea_orm::Value::from),
            ))
            .await
            .unwrap();
        }
        let mut params = HashMap::from([(
            "exam_session_id".to_owned(),
            ParamValue::Id(session.to_string()),
        )]);
        let mut provider = ControlReportDataProvider {
            db,
            key: "control.reconciliation_audit",
        };
        let ctx = OrgReportContext {
            id: org,
            ..Default::default()
        };
        let audit = provider
            .fetch_data(org, &ctx, &params, &ReportLocale::Ar)
            .await
            .unwrap();
        assert_eq!(audit.rows.len(), 1);
        let row = &audit.rows[0];
        for (key, expected) in [
            ("total_candidates", 3),
            ("present_count", 1),
            ("absent_count", 1),
            ("graded_count", 2),
            ("passed_count", 1),
            ("failed_count", 1),
        ] {
            assert_eq!(row[key], expected, "{key}");
        }
        let roster = super::super::report_adapter::SecretNumberReportDataProvider {
            db: provider.db.clone(),
            key: "exam.secret_marking_roster",
            reveal_identity: false,
        };
        let mut scoped = params.clone();
        scoped.insert("exam_schedule_id".into(), ParamValue::Id(exam.to_string()));
        let register = roster
            .fetch_data(org, &ctx, &scoped, &ReportLocale::Ar)
            .await
            .unwrap();
        assert_eq!(register.rows.len(), 2);
        assert_eq!(register.rows[0]["secret_number"], "B");
        assert_eq!(register.rows[1]["secret_number"], "C");
        for hidden in ["student_name", "student_id", "room_name", "seating_number"] {
            assert!(register.rows.iter().all(|row| row.get(hidden).is_none()));
            assert!(register.columns.iter().all(|col| col.key != hidden));
        }
        provider.key = "control.secret_grade_sheet";
        let sheet = provider
            .fetch_data(org, &ctx, &scoped, &ReportLocale::Ar)
            .await
            .unwrap();
        assert_eq!(sheet.rows.len(), 2);
        assert_eq!(sheet.rows[0]["secret1"], "B");
        assert_eq!(sheet.rows[0]["score1"], 65.0);
        assert_eq!(sheet.rows[1]["score1"], 60.0);
        assert_eq!(sheet.rows[0]["subject_name"], "رياضيات");
        provider.key = "control.detailed_grade_sheet";
        let detailed = provider
            .fetch_data(org, &ctx, &scoped, &ReportLocale::Ar)
            .await
            .unwrap();
        assert_eq!(detailed.rows.len(), 3);
        let by_seat = |seat: &str| {
            detailed
                .rows
                .iter()
                .find(|row| row["seating_number"] == seat)
                .unwrap()
        };
        assert_eq!(by_seat("101")["score"], 65.0);
        assert_eq!(by_seat("102")["score"], 60.0);
        assert!(by_seat("103")["score"].is_null());
        assert_eq!(by_seat("101")["secret_number"], "B");
        scoped.insert(
            "exam_session_id".into(),
            ParamValue::Id(Uuid::new_v4().to_string()),
        );
        assert!(
            roster
                .fetch_data(org, &ctx, &scoped, &ReportLocale::Ar)
                .await
                .unwrap()
                .rows
                .is_empty()
        );
        let roster = super::super::report_adapter::ExamOperationsReportDataProvider {
            db: provider.db.clone(),
            key: "exam.proctor_roster",
        };
        let mut criteria = params.clone();
        criteria.insert("committee_id".into(), ParamValue::Id(section.to_string()));
        criteria.insert("teacher_id".into(), ParamValue::Id(teacher.to_string()));
        criteria.insert("date".into(), ParamValue::Date("2026-04-12".into()));
        let duties = roster
            .fetch_data(org, &ctx, &criteria, &ReportLocale::Ar)
            .await
            .unwrap();
        assert_eq!(duties.rows.len(), 1);
        assert_eq!(duties.rows[0]["room"], "قاعة أ");
        criteria.insert("date".into(), ParamValue::Date("2026-04-13".into()));
        assert!(
            roster
                .fetch_data(org, &ctx, &criteria, &ReportLocale::Ar)
                .await
                .unwrap()
                .rows
                .is_empty()
        );
        provider.key = "control.committee_door_roster";
        let mut door = HashMap::from([
            (
                "exam_session_id".into(),
                ParamValue::Id(session.to_string()),
            ),
            ("committee_id".into(), ParamValue::Id(section.to_string())),
        ]);
        for sql in [
            "UPDATE seating_numbers SET committee_id=$3 WHERE org_id=$1 AND exam_session_id=$2 AND student_id IN (1,2)",
            "INSERT INTO exam_committee_assignments VALUES ($1,$2,NULL,1,$3,$3,1,'أ')",
        ] {
            provider
                .db
                .execute(Statement::from_sql_and_values(
                    provider.db.get_database_backend(),
                    sql.replace('$', "?"),
                    [org, session, section]
                        .into_iter()
                        .map(sea_orm::Value::from),
                ))
                .await
                .unwrap();
        }
        let roster = provider
            .fetch_data(org, &ctx, &door, &ReportLocale::Ar)
            .await
            .unwrap();
        assert_eq!(roster.rows.len(), 2, "one entry per assigned student");
        assert_eq!(roster.rows[0]["r_committee_name"], "اللجنة الأولى");
        let mut seats = roster
            .rows
            .iter()
            .map(|row| row["r_seat"].as_str().unwrap())
            .collect::<Vec<_>>();
        seats.sort_unstable();
        assert_eq!(seats, ["101", "102"]);
        door.insert(
            "committee_id".into(),
            ParamValue::Id(Uuid::new_v4().to_string()),
        );
        assert!(
            provider
                .fetch_data(org, &ctx, &door, &ReportLocale::Ar)
                .await
                .unwrap()
                .rows
                .is_empty()
        );

        provider.key = "control.exam_schedule";
        params.insert("teacher_id".into(), ParamValue::Id(teacher.to_string()));
        let table = provider
            .fetch_data(org, &ctx, &params, &ReportLocale::Ar)
            .await
            .unwrap();
        assert_eq!(table.rows.len(), 1);
        assert_eq!(table.rows[0]["duration_minutes"], 90);
        assert_eq!(table.rows[0]["start_time"], "08:30");
        assert_eq!(table.rows[0]["end_time"], "10:00");
        assert!(table.columns.iter().any(|c| c.key == "room_name"));
        assert_eq!(table.rows[0]["room_name"], "قاعة أ");
        assert_eq!(table.rows[0]["subject_name"], "رياضيات");
        let mut school = HashMap::from([(
            "exam_session_id".to_string(),
            ParamValue::Id(session.to_string()),
        )]);
        let grades = ["الأول", "الثاني", "الثالث", "الرابع", "الخامس", "السادس"];
        for (index, grade) in grades.iter().enumerate() {
            let level = Uuid::new_v4();
            let course = Uuid::new_v4();
            let records: [(&str, Vec<sea_orm::Value>); 4] = [
                (
                    "INSERT INTO org_units VALUES (?1,?2,NULL,?3)",
                    vec![level.into(), org.into(), format!("الصف {grade}").into()],
                ),
                (
                    "INSERT INTO sections VALUES (?1,?2,?3,?3,?4)",
                    vec![
                        level.into(),
                        org.into(),
                        format!("الصف {grade}").into(),
                        format!("G{:02}", index + 1).into(),
                    ],
                ),
                (
                    "INSERT INTO subjects VALUES (?1,?2,'Islamic Studies','التربية الإسلامية',?3)",
                    vec![course.into(), org.into(), (*grade).into()],
                ),
                (
                    "INSERT INTO exam_schedules VALUES (?1,?2,?3,'2026-04-15','08:30:00','10:00:00',NULL,'written','final',100,65,NULL,?4,?5,NULL)",
                    vec![
                        Uuid::new_v4().into(),
                        session.into(),
                        org.into(),
                        course.into(),
                        level.into(),
                    ],
                ),
            ];
            for (sql, values) in records {
                provider
                    .db
                    .execute(Statement::from_sql_and_values(
                        provider.db.get_database_backend(),
                        sql,
                        values,
                    ))
                    .await
                    .unwrap();
            }
        }
        school.insert("date".into(), ParamValue::Date("2026-04-15".into()));
        let shared = provider
            .fetch_data(org, &ctx, &school, &ReportLocale::Ar)
            .await
            .unwrap();
        assert_eq!(shared.rows.len(), 1);
        assert_eq!(shared.rows[0]["audience"], "من الصف الأول إلى الصف السادس");
        assert!(!shared.columns.iter().any(|c| c.key == "room_name"));
        assert_eq!(shared.rows[0]["day_name"], "الأربعاء");
        assert_eq!(shared.rows[0]["assignment_count"], 6);
        assert_eq!(shared.rows[0]["subject_name"], "التربية الإسلامية");
        for mode in ["subject", "detailed"] {
            school.insert("schedule_view".into(), ParamValue::Text(mode.into()));
            let split = provider
                .fetch_data(org, &ctx, &school, &ReportLocale::Ar)
                .await
                .unwrap();
            assert_eq!(split.rows.len(), 6);
        }
        school.insert("schedule_view".into(), ParamValue::Text("invalid".into()));
        assert!(
            provider
                .fetch_data(org, &ctx, &school, &ReportLocale::Ar)
                .await
                .is_err()
        );
        params.insert(
            "teacher_id".into(),
            ParamValue::Id(Uuid::new_v4().to_string()),
        );
        assert!(
            provider
                .fetch_data(org, &ctx, &params, &ReportLocale::Ar)
                .await
                .unwrap()
                .rows
                .is_empty()
        );
        assert!(
            provider
                .fetch_data(Uuid::new_v4(), &ctx, &params, &ReportLocale::Ar)
                .await
                .is_err()
        );
    }
}
