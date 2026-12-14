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

fn parse_uuid(
    params: &HashMap<String, ParamValue>,
    key: &str,
) -> Result<Option<Uuid>, DomainError> {
    match params.get(key) {
        Some(ParamValue::Text(s)) if !s.trim().is_empty() => Uuid::parse_str(s.trim())
            .map(Some)
            .map_err(|_| DomainError::Validation(format!("Invalid UUID for {key}"))),
        _ => Ok(None),
    }
}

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
    if let Some(id) = parse_uuid(params, "exam_session_id")? {
        return Ok(id);
    }
    let backend = db.get_database_backend();
    if let Some(period_id) = parse_uuid(params, "period_id")? {
        if let Some(row) = db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id FROM exam_sessions WHERE org_id = $1 AND period_id = $2 ORDER BY start_date DESC LIMIT 1",
                vec![org_id.into(), period_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
        {
            if let Ok(id) = row.try_get::<Uuid>("", "id") {
                return Ok(id);
            }
        }
    }
    if let Some(row) = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT id FROM exam_sessions WHERE org_id = $1 ORDER BY start_date DESC LIMIT 1",
            vec![org_id.into()],
        ))
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?
    {
        if let Ok(id) = row.try_get::<Uuid>("", "id") {
            return Ok(id);
        }
    }
    Err(DomainError::Validation(
        "No exam session found for the selected period".into(),
    ))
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
                    " ORDER BY ec.sort_order, eca.subgroup_label, COALESCE(sn.sort_order, eca.seat_position), {sort_sql} LIMIT 5000"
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
                        rows: paired_rows.clone(),
                        groups: None,
                        aggregations: None,
                        total_count: paired_rows.len() as u64,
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
                    rows: data_rows.clone(),
                    groups: None,
                    aggregations: None,
                    total_count: data_rows.len() as u64,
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
                    rows: data_rows.clone(),
                    groups: None,
                    aggregations: None,
                    total_count: data_rows.len() as u64,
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
                        ORDER BY COALESCE(sn.sort_order, 2147483647), {sort_sql} LIMIT 5000"#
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
                    rows: data_rows.clone(),
                    groups: None,
                    aggregations: None,
                    total_count: data_rows.len() as u64,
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
                    LEFT JOIN grades g ON g.secret_number_id = snum.id AND g.section_subject_id = sch.section_subject_id
                    WHERE snum.org_id = $1 AND snum.exam_session_id = $2 AND snum.exam_schedule_id IS NULL
                    ORDER BY snum.secret_number LIMIT 5000"#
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
                    ORDER BY snum.secret_number LIMIT 5000"#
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
                    rows: data_rows.clone(),
                    groups: None,
                    aggregations: None,
                    total_count: data_rows.len() as u64,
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
                LEFT JOIN exam_committee_assignments eca ON eca.exam_session_id = sn.exam_session_id AND eca.student_id = sn.student_id
                LEFT JOIN exam_committees ec ON ec.id = eca.committee_id
                LEFT JOIN secret_numbers snum ON snum.exam_session_id = sn.exam_session_id AND snum.student_id = sn.student_id
                LEFT JOIN grades g ON g.secret_number_id = snum.id
                WHERE sn.org_id = $1 AND sn.exam_session_id = $2"#.to_string();
                let mut vals: Vec<sea_orm::Value> = vec![org_id.into(), session_id.into()];
                if let Some(sid) = schedule_id {
                    sql.push_str(
                        " AND (snum.exam_schedule_id = $3 OR snum.exam_schedule_id IS NULL)",
                    );
                    vals.push(sid.into());
                }
                sql.push_str(&format!(
                    " ORDER BY COALESCE(sn.sort_order, 2147483647), {sort_sql} LIMIT 5000"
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
                    rows: data_rows.clone(),
                    groups: None,
                    aggregations: None,
                    total_count: data_rows.len() as u64,
                    generated_at: Utc::now(),
                    generated_by: None,
                })
            }
            "control.exam_schedule" => {
                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(
                        backend,
                        r#"SELECT
                            CAST(es.exam_date AS TEXT) AS exam_date,
                            CAST(es.start_time AS TEXT) AS start_time,
                            CAST(es.end_time AS TEXT) AS end_time,
                            COALESCE(sub.name_ar, sub.name, '') AS subject_name,
                            COALESCE(sec.name_ar, sec.name, '') AS section_name
                        FROM exam_schedules es
                        LEFT JOIN section_subjects ss ON ss.id = es.section_subject_id
                        LEFT JOIN subjects sub ON sub.id = COALESCE(es.subject_id, ss.subject_id)
                        LEFT JOIN sections sec ON sec.id = COALESCE(es.section_id, ss.section_id)
                        WHERE es.exam_session_id = $1
                        ORDER BY es.exam_date, es.start_time"#,
                        vec![session_id.into()],
                    ))
                    .await
                    .map_err(|e| {
                        DomainError::Internal(format!("Exam schedule query failed: {e}"))
                    })?;

                let mut data_rows = Vec::with_capacity(rows.len());
                for (idx, r) in rows.iter().enumerate() {
                    data_rows.push(serde_json::json!({
                        "seq": idx + 1,
                        "exam_date": r.try_get::<String>("", "exam_date").unwrap_or_default(),
                        "time_range": format!("{} - {}", r.try_get::<String>("", "start_time").unwrap_or_default(), r.try_get::<String>("", "end_time").unwrap_or_default()),
                        "subject_name": r.try_get::<String>("", "subject_name").unwrap_or_default(),
                        "section_name": r.try_get::<String>("", "section_name").unwrap_or_default(),
                    }));
                }

                Ok(ReportDataset {
                    report_code: self.key.into(),
                    report_name: "Exam Schedule".into(),
                    report_name_ar: "جدول الاختبارات".into(),
                    org: org_context.clone(),
                    parameter_summary: Vec::new(),
                    columns: vec![
                        col(
                            "exam_date",
                            "Date",
                            "اليوم والتاريخ",
                            ColumnDataType::Text,
                            "25%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "time_range",
                            "Time",
                            "الزمن",
                            ColumnDataType::Text,
                            "20%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "subject_name",
                            "Subject",
                            "المادة",
                            ColumnDataType::Text,
                            "35%",
                            ColumnAlign::Center,
                        ),
                        col(
                            "section_name",
                            "Class",
                            "الصف / الشعبة",
                            ColumnDataType::Text,
                            "20%",
                            ColumnAlign::Center,
                        ),
                    ],
                    rows: data_rows.clone(),
                    groups: None,
                    aggregations: None,
                    total_count: data_rows.len() as u64,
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
                    rows: data_rows.clone(),
                    groups: None,
                    aggregations: None,
                    total_count: data_rows.len() as u64,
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
