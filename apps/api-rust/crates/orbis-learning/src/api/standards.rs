//! Standards Interoperability Endpoints: SCORM 1.2/2004, H5P xAPI, Caliper 1.2, and LTI 1.3.

use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use chrono::Utc;
use sea_orm::{ConnectionTrait, Statement};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{LearningApiError, LearningCaller, LearningResponse, LearningState};

#[derive(Deserialize)]
pub struct ScormStateQuery {
    pub student_id: Uuid,
}

#[derive(Deserialize)]
pub struct UpsertScormStateRequest {
    pub student_id: Uuid,
    pub course_id: Uuid,
    pub lesson_status: Option<String>,
    pub score_raw: Option<f64>,
    pub cmi_data: serde_json::Value,
}

#[derive(Serialize)]
pub struct ScormStateDto {
    pub lesson_id: Uuid,
    pub student_id: Uuid,
    pub status: String,
    pub progress_pct: i32,
    pub cmi_data: serde_json::Value,
}

#[derive(Serialize)]
pub struct CaliperEnvelopeDto {
    #[serde(rename = "@context")]
    pub context: &'static str,
    pub sensor: &'static str,
    pub data_version: &'static str,
    pub data: Vec<serde_json::Value>,
}

#[derive(Serialize)]
pub struct Lti13ConfigDto {
    pub protocol: &'static str,
    pub supported_services: [&'static str; 3],
    pub oidc_auth_path: &'static str,
    pub launch_path: &'static str,
}

/// Persist SCORM 1.2/2004 `cmi.*` runtime state or H5P xAPI state for a lesson.
pub async fn upsert_scorm_state(
    Extension(caller): Extension<LearningCaller>,
    Path(lesson_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<UpsertScormStateRequest>,
) -> Result<Json<LearningResponse<ScormStateDto>>, LearningApiError> {
    let raw_status = req
        .lesson_status
        .as_deref()
        .unwrap_or("incomplete")
        .to_ascii_lowercase();
    let is_completed = matches!(raw_status.as_str(), "completed" | "passed");
    let progress_pct = if is_completed { 100 } else { 50 };
    let status = if is_completed {
        "completed"
    } else {
        "in_progress"
    };
    let now = Utc::now();
    let completed_at = if is_completed { Some(now) } else { None };
    let progress_id = Uuid::new_v4();

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_lesson_progress (id, org_id, lesson_id, student_id, status, progress_pct, completed_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (org_id, lesson_id, student_id)
             DO UPDATE SET status = EXCLUDED.status, progress_pct = EXCLUDED.progress_pct, completed_at = EXCLUDED.completed_at, updated_at = EXCLUDED.updated_at",
            vec![
                progress_id.into(),
                caller.org_id.into(),
                lesson_id.into(),
                req.student_id.into(),
                status.into(),
                progress_pct.into(),
                completed_at.into(),
                now.into(),
            ],
        ))
        .await?;

    let payload = serde_json::json!({
        "standard": "scorm_h5p",
        "lesson_status": raw_status,
        "score_raw": req.score_raw,
        "cmi": req.cmi_data,
    });
    let event_id = Uuid::new_v4();
    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_activity_events (id, org_id, student_id, course_id, verb, object_type, object_id, payload_json, occurred_at)
             VALUES ($1, $2, $3, $4, $5, 'scorm_h5p', $6, $7, $8)",
            vec![
                event_id.into(),
                caller.org_id.into(),
                req.student_id.into(),
                req.course_id.into(),
                status.into(),
                lesson_id.into(),
                payload.to_string().into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(ScormStateDto {
        lesson_id,
        student_id: req.student_id,
        status: status.to_string(),
        progress_pct,
        cmi_data: req.cmi_data,
    }))
}

/// Retrieve the latest SCORM/H5P runtime state for a student on a lesson.
pub async fn get_scorm_state(
    Extension(caller): Extension<LearningCaller>,
    Path(lesson_id): Path<Uuid>,
    Query(query): Query<ScormStateQuery>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<ScormStateDto>>, LearningApiError> {
    let prog = state
        .db
        .query_one(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT status, progress_pct FROM lms_lesson_progress
             WHERE org_id = $1 AND lesson_id = $2 AND student_id = $3",
            vec![
                caller.org_id.into(),
                lesson_id.into(),
                query.student_id.into(),
            ],
        ))
        .await?;

    let (status, progress_pct) = match prog {
        Some(r) => (
            r.try_get::<String>("", "status")?,
            r.try_get::<i32>("", "progress_pct")?,
        ),
        None => ("not_started".to_string(), 0),
    };

    let ev = state
        .db
        .query_one(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT payload_json FROM lms_activity_events
             WHERE org_id = $1 AND object_id = $2 AND student_id = $3 AND object_type = 'scorm_h5p'
             ORDER BY occurred_at DESC LIMIT 1",
            vec![
                caller.org_id.into(),
                lesson_id.into(),
                query.student_id.into(),
            ],
        ))
        .await?;

    let cmi_data = ev
        .and_then(|r| {
            r.try_get::<Option<String>>("", "payload_json")
                .ok()
                .flatten()
        })
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("cmi").cloned())
        .unwrap_or_else(|| serde_json::json!({}));

    Ok(LearningResponse::ok(ScormStateDto {
        lesson_id,
        student_id: query.student_id,
        status,
        progress_pct,
        cmi_data,
    }))
}

/// Export course learning activity events as an IMS Caliper 1.2 envelope.
pub async fn export_caliper_events(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<CaliperEnvelopeDto>>, LearningApiError> {
    let rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, student_id, verb, object_type, object_id, payload_json, occurred_at
             FROM lms_activity_events
             WHERE org_id = $1 AND course_id = $2
             ORDER BY occurred_at DESC LIMIT 200",
            vec![caller.org_id.into(), course_id.into()],
        ))
        .await?;

    let mut data = Vec::with_capacity(rows.len());
    for r in rows {
        let id: Uuid = r.try_get("", "id")?;
        let student_id: Uuid = r.try_get("", "student_id")?;
        let verb: String = r.try_get("", "verb")?;
        let object_type: String = r.try_get("", "object_type")?;
        let object_id: Uuid = r.try_get("", "object_id")?;
        let occurred_at: chrono::DateTime<Utc> = r.try_get("", "occurred_at")?;

        data.push(serde_json::json!({
            "@type": "Event",
            "id": format!("urn:uuid:{id}"),
            "actor": {
                "@type": "Person",
                "id": format!("urn:orbis:student:{student_id}")
            },
            "action": verb,
            "object": {
                "@type": object_type,
                "id": format!("urn:orbis:{object_type}:{object_id}")
            },
            "eventTime": occurred_at.to_rfc3339(),
        }));
    }

    Ok(LearningResponse::ok(CaliperEnvelopeDto {
        context: "http://purl.imsglobal.org/ctx/caliper/v1p2",
        sensor: "urn:orbis:learning:sensor",
        data_version: "http://purl.imsglobal.org/ctx/caliper/v1p2",
        data,
    }))
}

/// Return LTI 1.3 Advantage configuration metadata for external tool integration.
pub async fn get_lti_config() -> Json<LearningResponse<Lti13ConfigDto>> {
    LearningResponse::ok(Lti13ConfigDto {
        protocol: "LTI-1.3-Advantage",
        supported_services: ["DeepLinking-2.0", "AGS-2.0", "NRPS-2.0"],
        oidc_auth_path: "/api/v1/learning/lti/oidc",
        launch_path: "/api/v1/learning/lti/launch",
    })
}
