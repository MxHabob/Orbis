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
        match self.key {
            "control.committee_distribution" => report_code == "rep.exam.committee-distribution",
            "control.committee_door_roster" => report_code == "rep.exam.committee-door-roster",
            "control.committee_door_sign" => report_code == "rep.exam.committee-door-sign",
            "control.secret_handover" => report_code == "rep.exam.secret-handover",
            "control.secret_grade_sheet" => report_code == "rep.exam.secret-grade-sheet",
            "control.detailed_grade_sheet" => report_code == "rep.exam.control-grade-sheet",
            "control.exam_schedule" => report_code == "rep.exam.schedule-sheet",
            "control.reconciliation_audit" => report_code == "rep.exam.reconciliation-audit",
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
        let arabic = matches!(locale, ReportLocale::Ar);
        let sort_settings = load_org_student_sort(&self.db, org_id).await;
        let sort_sql = super::report_adapter::student_sort_clause(&sort_settings, "st");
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
        let report_code = self.key;
        match self.key {
            "control.committee_distribution" | "control.committee_door_roster" => {
                let mut sql = r#"SELECT
                    ec.code AS committee_code,
                    COALESCE(ec.name_ar, ec.name) AS committee_name,
                    COALESCE(ec.location, '') AS location,
                    ec.capacity,
                    eca.seat_position,
                    COALESCE(eca.subgroup_label, sec.level, '') AS subgroup_label,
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
                FROM exam_committee_assignments eca
                JOIN exam_committees ec ON ec.id = eca.committee_id
                JOIN students st ON st.id = eca.student_id
                LEFT JOIN persons p ON p.id = st.person_id
                LEFT JOIN sections sec ON sec.id = eca.section_id
                LEFT JOIN seating_numbers sn ON sn.exam_session_id = eca.exam_session_id AND sn.student_id = eca.student_id
                WHERE eca.org_id = $1 AND eca.exam_session_id = $2"#.to_string();

                let mut vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into()];
                if let Some(cid) = committee_id {
                    sql.push_str(" AND eca.committee_id = $3");
                    vals.push(cid.into());
                }
                sql.push_str(&format!(
                    " ORDER BY ec.sort_order, eca.subgroup_label, COALESCE(sn.sort_order, eca.seat_position), {sort_sql}"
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
                        r.try_get::<String>("", "committee_name")
                            .unwrap_or_default(),
                        r.try_get::<String>("", "location").unwrap_or_default(),
                        r.try_get::<String>("", "subgroup_label")
                            .unwrap_or_default(),
                        format_person_name_from_row(r, arabic),
                        r.try_get::<String>("", "seating_number")
                            .unwrap_or_default(),
                        format_section_name_from_row(r, arabic),
                    ));
                }

                if self.key == "control.committee_door_roster" {
                    // Two-column side-by-side layout (20 rows per half) matching the committee door sheet
                    let mut paired_rows = Vec::new();
                    let per_half = 20usize;
                    let page_size = per_half * 2;
                    for chunk in flat_rows.chunks(page_size) {
                        for row_idx in 0..per_half {
                            let right = chunk.get(row_idx);
                            let left = chunk.get(per_half + row_idx);
                            paired_rows.push(serde_json::json!({
                                "r_seq": row_idx + 1,
                                "r_name": right.map(|x| x.5.as_str()).unwrap_or(""),
                                "r_seat": right.map(|x| x.6.as_str()).unwrap_or(""),
                                "r_grade": right.map(|x| x.4.as_str()).unwrap_or(""),
                                "r_committee": right.map(|x| x.1.as_str()).unwrap_or(""),
                                "l_seq": row_idx + 1,
                                "l_name": left.map(|x| x.5.as_str()).unwrap_or(""),
                                "l_seat": left.map(|x| x.6.as_str()).unwrap_or(""),
                                "l_grade": left.map(|x| x.4.as_str()).unwrap_or(""),
                                "l_committee": left.map(|x| x.1.as_str()).unwrap_or(""),
                            }));
                        }
                    }
                    return Ok(ReportDataset {
                        report_code: self.key.into(),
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
                    .map(|(seq, c_code, c_name, loc, sub, name, seat, sec)| {
                        serde_json::json!({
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
                    report_code: self.key.into(),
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
                    COALESCE(ec.name_ar, ec.name) AS committee_name,
                    COALESCE(ec.location, '') AS location,
                    ec.capacity,
                    ec.committee_type,
                    COUNT(eca.id) AS assigned_count
                FROM exam_committees ec
                LEFT JOIN exam_committee_assignments eca ON eca.committee_id = ec.id
                WHERE ec.org_id = $1 AND ec.exam_session_id = $2"#
                    .to_string();
                let mut vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into()];
                if let Some(cid) = committee_id {
                    sql.push_str(" AND ec.id = $3");
                    vals.push(cid.into());
                }
                sql.push_str(" GROUP BY ec.id ORDER BY ec.sort_order");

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
                    let committee_name = r
                        .try_get::<String>("", "committee_name")
                        .unwrap_or_default();
                    let seat_label = if committee_code.is_empty() {
                        committee_name.clone()
                    } else {
                        committee_code.clone()
                    };
                    data_rows.push(serde_json::json!({
                        "seq": idx + 1,
                        "committee_code": committee_code,
                        "committee_name": committee_name,
                        "door_title": format!("اللجنة ( {seat_label} )"),
                        "location": r.try_get::<String>("", "location").unwrap_or_default(),
                        "capacity": r.try_get::<i32>("", "capacity").unwrap_or(0),
                        "assigned_count": r.try_get::<i64>("", "assigned_count").unwrap_or(0),
                    }));
                }

                Ok(ReportDataset {
                    report_code: self.key.into(),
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
                        JOIN students st ON st.id = snum.student_id
                        LEFT JOIN persons p ON p.id = st.person_id
                        LEFT JOIN seating_numbers sn ON sn.exam_session_id = snum.exam_session_id AND sn.student_id = snum.student_id
                        LEFT JOIN sections sec ON sec.id = sn.section_id
                        WHERE snum.org_id = $1 AND snum.exam_session_id = $2 AND snum.exam_schedule_id IS NULL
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
                        "delivery_status": if delivered { "تم التسليم" } else { "لم يُسلّم" },
                        "delivered_at": r.try_get::<String>("", "delivered_at").unwrap_or_default(),
                        "signature": "____________",
                    }));
                }

                Ok(ReportDataset {
                    report_code: self.key.into(),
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
                let mut vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into()];
                let sql = if let Some(sid) = schedule_id {
                    vals.push(sid.into());
                    r#"SELECT
                        snum.secret_number,
                        COALESCE(sn.seating_number, '') AS seating_number,
                        CAST(g.score AS TEXT) AS score_text
                    FROM secret_numbers snum
                    JOIN exam_schedules sch ON sch.id = $3 AND sch.exam_session_id = snum.exam_session_id
                    LEFT JOIN seating_numbers sn ON sn.exam_session_id = snum.exam_session_id AND sn.student_id = snum.student_id
                    LEFT JOIN grades g ON g.student_id = snum.student_id AND g.org_id = snum.org_id AND g.exam_schedule_id = sch.id
                    WHERE snum.org_id = $1 AND snum.exam_session_id = $2 AND snum.exam_schedule_id IS NULL
                    ORDER BY snum.secret_number"#
                        .to_string()
                } else {
                    r#"SELECT
                        snum.secret_number,
                        COALESCE(sn.seating_number, '') AS seating_number,
                        CAST(g.score AS TEXT) AS score_text
                    FROM secret_numbers snum
                    LEFT JOIN seating_numbers sn ON sn.exam_session_id = snum.exam_session_id AND sn.student_id = snum.student_id
                    LEFT JOIN grades g ON g.secret_number_id = snum.id
                    WHERE snum.org_id = $1 AND snum.exam_session_id = $2 AND snum.exam_schedule_id IS NULL
                    ORDER BY snum.secret_number"#
                        .to_string()
                };

                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(backend, &sql, vals))
                    .await
                    .map_err(|e| {
                        DomainError::Internal(format!("Secret grade sheet query failed: {e}"))
                    })?;

                let raw_items: Vec<(String, String, String)> = rows
                    .iter()
                    .map(|r| {
                        (
                            r.try_get::<String>("", "secret_number").unwrap_or_default(),
                            r.try_get::<Option<String>>("", "score_text")
                                .unwrap_or(None)
                                .unwrap_or_default(),
                            r.try_get::<String>("", "seating_number")
                                .unwrap_or_default(),
                        )
                    })
                    .collect();

                let block_rows = 35usize;
                let page_items = block_rows * 3;
                let mut data_rows = Vec::new();
                for (page_idx, chunk) in raw_items.chunks(page_items).enumerate() {
                    let base = page_idx * page_items;
                    for i in 0..block_rows {
                        let c1 = chunk.get(i);
                        let c2 = chunk.get(block_rows + i);
                        let c3 = chunk.get(block_rows * 2 + i);
                        data_rows.push(serde_json::json!({
                            "seq1": base + i + 1,
                            "secret1": c1.map(|x| x.0.as_str()).unwrap_or(""),
                            "score1": c1.map(|x| x.1.as_str()).unwrap_or(""),
                            "seat1": "",
                            "seq2": base + block_rows + i + 1,
                            "secret2": c2.map(|x| x.0.as_str()).unwrap_or(""),
                            "score2": c2.map(|x| x.1.as_str()).unwrap_or(""),
                            "seat2": "",
                            "seq3": base + block_rows * 2 + i + 1,
                            "secret3": c3.map(|x| x.0.as_str()).unwrap_or(""),
                            "score3": c3.map(|x| x.1.as_str()).unwrap_or(""),
                            "seat3": "",
                        }));
                    }
                }

                Ok(ReportDataset {
                    report_code: self.key.into(),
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
                            ColumnDataType::Text,
                            "9%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "seat1",
                            "Seat",
                            "رقم الجلوس",
                            ColumnDataType::Text,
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
                            ColumnDataType::Text,
                            "9%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "seat2",
                            "Seat",
                            "رقم الجلوس",
                            ColumnDataType::Text,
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
                            ColumnDataType::Text,
                            "9%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "seat3",
                            "Seat",
                            "رقم الجلوس",
                            ColumnDataType::Text,
                            "10%",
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
                let mut sql = r#"SELECT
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
                    COALESCE(CAST(g.score AS TEXT), '') AS score_text,
                    COALESCE(g.notes, '') AS notes
                FROM seating_numbers sn
                JOIN students st ON st.id = sn.student_id
                LEFT JOIN persons p ON p.id = st.person_id
                LEFT JOIN sections sec ON sec.id = sn.section_id
                LEFT JOIN exam_committee_assignments eca ON eca.exam_session_id = sn.exam_session_id AND eca.student_id = sn.student_id AND eca.exam_schedule_id IS NULL AND eca.org_id = sn.org_id
                LEFT JOIN exam_committees ec ON ec.id = eca.committee_id
                LEFT JOIN secret_numbers snum ON snum.exam_session_id = sn.exam_session_id AND snum.student_id = sn.student_id AND snum.exam_schedule_id IS NULL AND snum.org_id = sn.org_id
                LEFT JOIN grades g ON g.student_id = sn.student_id AND g.org_id = sn.org_id AND g.exam_session_id = sn.exam_session_id
                WHERE sn.org_id = $1 AND sn.exam_session_id = $2"#.to_string();
                let mut vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into()];
                if let Some(sid) = schedule_id {
                    sql.push_str(" AND (g.exam_schedule_id = $3 OR g.exam_schedule_id IS NULL)");
                    vals.push(sid.into());
                }
                sql.push_str(&format!(
                    " ORDER BY COALESCE(sn.sort_order, 2147483647), {sort_sql}"
                ));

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
                        "section_name": format_section_name_from_row(r, arabic),
                        "student_name": format_person_name_from_row(r, arabic),
                        "seating_number": r.try_get::<String>("", "seating_number").unwrap_or_default(),
                        "committee_code": r.try_get::<String>("", "committee_code").unwrap_or_default(),
                        "secret_number": r.try_get::<String>("", "secret_number").unwrap_or_default(),
                        "score": r.try_get::<String>("", "score_text").unwrap_or_default(),
                        "notes": r.try_get::<String>("", "notes").unwrap_or_default(),
                    }));
                }

                Ok(ReportDataset {
                    report_code: self.key.into(),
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
                            ColumnDataType::Text,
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
                // One row per scheduled exam. Proctor and room joins must not multiply it.
                let mut sql = String::from(
                    r#"SELECT es.id, CAST(es.exam_date AS TEXT) AS exam_date,
                    CAST(es.start_time AS TEXT) AS start_time, CAST(es.end_time AS TEXT) AS end_time,
                    xs.name AS session_name, xs.name_ar AS session_name_ar,
                    ap.name AS period_name, ap.name_ar AS period_name_ar,
                    sub.name AS subject_name, sub.name_ar AS subject_name_ar,
                    sub.code AS subject_code, sec.name AS section_name, sec.name_ar AS section_name_ar,
                    COALESCE(NULLIF(sec.level, ''), ou.name, '') AS grade_name,
                    COALESCE(NULLIF(sec.level, ''), ou.name_ar, ou.name, '') AS grade_name_ar,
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
                sql.push_str(" ORDER BY es.exam_date,es.start_time,es.end_time,subject_name,section_name,es.id LIMIT 5000");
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
                let mut data_rows = Vec::with_capacity(rows.len());
                for (idx, r) in rows.iter().enumerate() {
                    let id = r.try_get::<Uuid>("", "id").map_err(read_error)?;
                    let field = |k: &str| localized_field(r, k, arabic);
                    let date = r.try_get::<String>("", "exam_date").map_err(read_error)?;
                    let day = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                        .map_err(|e| DomainError::Internal(format!("Invalid exam date: {e}")))?;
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
                    let from = r.try_get::<String>("", "start_time").map_err(read_error)?;
                    let to = r.try_get::<String>("", "end_time").map_err(read_error)?;
                    let from = from.get(..5).unwrap_or(&from);
                    let to = to.get(..5).unwrap_or(&to);
                    let duration = chrono::NaiveTime::parse_from_str(to, "%H:%M")
                        .and_then(|end| {
                            chrono::NaiveTime::parse_from_str(from, "%H:%M")
                                .map(|start| (end - start).num_minutes())
                        })
                        .map_err(|e| DomainError::Internal(format!("Invalid exam time: {e}")))?;
                    let section = field("section_name");
                    let level = field("grade_name");
                    let audience = if !section.is_empty() {
                        section
                    } else if !level.is_empty() {
                        level.clone()
                    } else if arabic {
                        "كل الشعب".to_owned()
                    } else {
                        "All sections".to_owned()
                    };
                    let mut row = serde_json::json!({
                        "seq":idx+1, "session_name":field("session_name"),"period_name":field("period_name"),
                        "exam_date":date,"day_name":weekdays[chrono::Datelike::weekday(&day).num_days_from_monday() as usize],
                        "time_range":format!("{from} - {to}"),"duration_minutes":duration,
                        "subject_name":field("subject_name"),"subject_code":field("subject_code"),
                        "section_name":audience,"grade_name":level,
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
                    data_rows.push(row);
                }
                Ok(ReportDataset {
                    report_code: report_code.into(),
                    report_name: "Exam Schedule".into(),
                    report_name_ar: "جدول الاختبارات".into(),
                    org: org_context.clone(),
                    parameter_summary: Vec::new(),
                    columns: vec![
                        col(
                            "seq",
                            "No.",
                            "م",
                            ColumnDataType::Number,
                            "6%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "day_name",
                            "Day",
                            "اليوم",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "exam_date",
                            "Date",
                            "التاريخ",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "time_range",
                            "Time",
                            "الوقت",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "duration_minutes",
                            "Minutes",
                            "الدقائق",
                            ColumnDataType::Number,
                            "6%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "subject_name",
                            "Subject",
                            "المادة",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "section_name",
                            "Section",
                            "الشعبة",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "grade_name",
                            "Grade level",
                            "الصف",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "instructor_name",
                            "Instructor",
                            "مدرّس المادة",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "room_name",
                            "Halls",
                            "القاعات",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "proctor_names",
                            "Proctors",
                            "المراقبون",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "max_score",
                            "Max score",
                            "النهاية الكبرى",
                            ColumnDataType::Number,
                            "6%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "passing_score",
                            "Pass mark",
                            "درجة النجاح",
                            ColumnDataType::Number,
                            "6%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "component_code",
                            "Component",
                            "المكوّن",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "exam_type",
                            "Exam type",
                            "النوع",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "notes",
                            "Notes",
                            "الملاحظات",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "session_name",
                            "Session",
                            "الاختبار",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "period_name",
                            "Period",
                            "الفترة",
                            ColumnDataType::Text,
                            "16%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "subject_code",
                            "Subject code",
                            "رمز المادة",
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
            "control.reconciliation_audit" => {
                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(
                        backend,
                        r#"SELECT
                            es.status AS stage,
                            (SELECT COUNT(*) FROM seating_numbers sn WHERE sn.exam_session_id = es.id) AS total_candidates,
                            (SELECT COUNT(*) FROM attendances att WHERE att.exam_session_id = es.id AND att.status = 'present') AS present_count,
                            (SELECT COUNT(*) FROM attendances att WHERE att.exam_session_id = es.id AND att.status = 'absent') AS absent_count,
                            (SELECT COUNT(*) FROM grades g WHERE g.exam_session_id = es.id) AS graded_count,
                            0 AS passed_count,
                            0 AS failed_count,
                            COALESCE(CAST(es.grades_approved_at AS TEXT), '') AS approved_at
                        FROM exam_sessions es
                        WHERE es.org_id = $1 AND es.id = $2"#,
                        vec![org_id.into(), session_id.into()],
                    ))
                    .await
                    .map_err(|e| DomainError::Internal(format!("Audit report query failed: {e}")))?;

                let mut data_rows = Vec::with_capacity(rows.len());
                for (idx, r) in rows.iter().enumerate() {
                    data_rows.push(serde_json::json!({
                        "seq": idx + 1,
                        "stage": r.try_get::<String>("", "stage").unwrap_or_default(),
                        "total_candidates": r.try_get::<i64>("", "total_candidates").unwrap_or(0),
                        "present_count": r.try_get::<i64>("", "present_count").unwrap_or(0),
                        "absent_count": r.try_get::<i64>("", "absent_count").unwrap_or(0),
                        "graded_count": r.try_get::<i64>("", "graded_count").unwrap_or(0),
                        "passed_count": r.try_get::<i64>("", "passed_count").unwrap_or(0),
                        "failed_count": r.try_get::<i64>("", "failed_count").unwrap_or(0),
                        "approved_at": r.try_get::<String>("", "approved_at").unwrap_or_default(),
                    }));
                }

                Ok(ReportDataset {
                    report_code: self.key.into(),
                    report_name: "Control Reconciliation & Approval Report".into(),
                    report_name_ar: "تقرير المراجعة والتدقيق واعتماد الدرجات".into(),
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
