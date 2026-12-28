//! Orbis Live REST API handlers, enrollment verification, auto-attendance, and LiveKit webhooks.

use axum::{
    Extension, Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::livekit::{LiveKitConfig, VideoGrant, issue_access_token, verify_webhook_signature};

/// Shared state injected into `orbis-live` router.
#[derive(Clone)]
pub struct LiveState {
    pub db: DatabaseConnection,
}

/// Authenticated caller metadata injected by the host server middleware.
#[derive(Debug, Clone)]
pub struct LiveCaller {
    pub org_id: Uuid,
    pub user_id: Option<Uuid>,
    pub can_manage_sessions: bool,
    pub can_observe_sessions: bool,
    pub can_read_sessions: bool,
    pub org_unit_scope: Option<Vec<Uuid>>,
}

#[derive(Serialize)]
pub struct LiveResponse<T: Serialize> {
    pub data: T,
}

impl<T: Serialize> LiveResponse<T> {
    pub fn ok(data: T) -> Json<Self> {
        Json(Self { data })
    }
}

#[derive(Debug)]
pub struct LiveApiError {
    pub status: StatusCode,
    pub message: String,
}

impl LiveApiError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: msg.into(),
        }
    }

    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: msg.into(),
        }
    }

    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            message: msg.into(),
        }
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: msg.into(),
        }
    }

    pub fn internal(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: msg.into(),
        }
    }
}

impl IntoResponse for LiveApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({
                "code": "LIVE_ERROR",
                "message": self.message,
            })),
        )
            .into_response()
    }
}

impl From<sea_orm::DbErr> for LiveApiError {
    fn from(err: sea_orm::DbErr) -> Self {
        Self::internal(err.to_string())
    }
}

#[derive(Serialize)]
pub struct LiveModuleStatusDto {
    pub module: &'static str,
    pub status: &'static str,
    pub livekit_configured: bool,
    pub livekit_url: Option<String>,
}

#[derive(Serialize)]
pub struct LiveSessionDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub section_subject_id: Option<Uuid>,
    pub scheduled_lesson_id: Option<Uuid>,
    pub lms_lesson_id: Option<Uuid>,
    pub host_user_id: Uuid,
    pub title: String,
    pub title_ar: Option<String>,
    pub provider: String,
    pub room_name: String,
    pub external_join_url: Option<String>,
    pub status: String,
    pub scheduled_start_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub recording_storage_key: Option<String>,
    pub settings_json: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct ListSessionsQuery {
    pub section_subject_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateLiveSessionRequest {
    pub title: String,
    pub title_ar: Option<String>,
    pub provider: Option<String>,
    pub external_join_url: Option<String>,
    pub section_subject_id: Option<Uuid>,
    pub scheduled_lesson_id: Option<Uuid>,
    pub lms_lesson_id: Option<Uuid>,
    pub scheduled_start_at: Option<DateTime<Utc>>,
    pub settings_json: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateLiveSessionRequest {
    pub title: String,
    pub title_ar: Option<String>,
    pub provider: Option<String>,
    pub external_join_url: Option<String>,
    pub section_subject_id: Option<Uuid>,
    pub scheduled_lesson_id: Option<Uuid>,
    pub lms_lesson_id: Option<Uuid>,
    pub scheduled_start_at: Option<DateTime<Utc>>,
    pub settings_json: Option<String>,
}

#[derive(Deserialize)]
pub struct JoinTokenQuery {
    pub mode: Option<String>,
}

#[derive(Serialize)]
pub struct JoinTokenResponseDto {
    pub session_id: Uuid,
    pub title: Option<String>,
    pub title_ar: Option<String>,
    pub participant_name: Option<String>,
    pub host_name: Option<String>,
    pub section_name: Option<String>,
    pub section_name_ar: Option<String>,
    pub provider: String,
    pub room_name: String,
    pub role: String,
    pub is_hidden: bool,
    pub student_media_mode: String,
    pub can_publish_audio: bool,
    pub can_publish_video: bool,
    pub can_publish_screen: bool,
    pub server_url: Option<String>,
    pub token: Option<String>,
    pub external_join_url: Option<String>,
}

const VALID_PROVIDERS: [&str; 5] = [
    "livekit",
    "external_zoom",
    "external_meet",
    "external_jitsi",
    "external_url",
];

const VALID_STUDENT_MEDIA_MODES: [&str; 3] = ["listen_only", "audio_only", "audio_video"];

fn normalize_settings_json(raw: Option<&str>) -> Result<Option<String>, LiveApiError> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let parsed: serde_json::Value = serde_json::from_str(trimmed)
        .map_err(|_| LiveApiError::bad_request("settings_json must be valid JSON"))?;
    let Some(obj) = parsed.as_object() else {
        return Err(LiveApiError::bad_request(
            "settings_json must be a JSON object",
        ));
    };
    if let Some(mode) = obj.get("student_media_mode") {
        let mode_str = mode
            .as_str()
            .ok_or_else(|| LiveApiError::bad_request("student_media_mode must be a string"))?;
        if !VALID_STUDENT_MEDIA_MODES.contains(&mode_str) {
            return Err(LiveApiError::bad_request(format!(
                "Unsupported student_media_mode '{mode_str}'"
            )));
        }
    }
    Ok(Some(parsed.to_string()))
}

fn parse_student_media_mode(settings_json: Option<&str>) -> String {
    let Some(raw) = settings_json.map(str::trim).filter(|s| !s.is_empty()) else {
        return "listen_only".to_string();
    };
    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(raw)
        && let Some(mode) = parsed.get("student_media_mode").and_then(|v| v.as_str())
        && VALID_STUDENT_MEDIA_MODES.contains(&mode)
    {
        return mode.to_string();
    }
    "listen_only".to_string()
}

fn resolve_media_permissions(
    role: &str,
    student_media_mode: &str,
    is_hidden: bool,
) -> (bool, Option<Vec<String>>, bool, bool, bool, bool) {
    match role {
        "host" => (true, None, true, true, true, true),
        "observer" => (false, None, false, false, false, !is_hidden),
        _ => match student_media_mode {
            "audio_only" => (
                true,
                Some(vec!["microphone".to_string()]),
                true,
                false,
                false,
                true,
            ),
            "audio_video" => (
                true,
                Some(vec!["microphone".to_string(), "camera".to_string()]),
                true,
                true,
                false,
                true,
            ),
            _ => (false, None, false, false, false, true),
        },
    }
}

async fn teacher_owns_section_subject(
    db: &DatabaseConnection,
    org_id: Uuid,
    user_id: Uuid,
    section_subject_id: Uuid,
) -> Result<bool, LiveApiError> {
    let backend = db.get_database_backend();
    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT 1 AS ok
             FROM section_subjects ss
             INNER JOIN employees e
               ON e.org_id = ss.org_id
              AND e.user_id = $2
              AND e.is_deleted = false
             WHERE ss.org_id = $1
               AND ss.id = $3
               AND (
                   ss.instructor_id = e.id
                   OR ss.assistant_instructor_id = e.id
                   OR ss.substitute_instructor_id = e.id
               )
             LIMIT 1",
            vec![org_id.into(), user_id.into(), section_subject_id.into()],
        ))
        .await?;
    Ok(row.is_some())
}

async fn section_subject_in_scope(
    db: &DatabaseConnection,
    org_id: Uuid,
    section_subject_id: Uuid,
    allowed_units: &[Uuid],
) -> Result<bool, LiveApiError> {
    let backend = db.get_database_backend();
    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT sec.org_unit_id
             FROM section_subjects ss
             INNER JOIN sections sec ON sec.id = ss.section_id AND sec.org_id = ss.org_id
             WHERE ss.org_id = $1 AND ss.id = $2
             LIMIT 1",
            vec![org_id.into(), section_subject_id.into()],
        ))
        .await?;
    let Some(row) = row else {
        return Ok(false);
    };
    let unit_id: Option<Uuid> = row.try_get("", "org_unit_id")?;
    Ok(match unit_id {
        Some(uid) => allowed_units.contains(&uid),
        None => true,
    })
}

async fn ensure_manage_session_ownership(
    db: &DatabaseConnection,
    caller: &LiveCaller,
    session_id: Uuid,
) -> Result<(), LiveApiError> {
    if !caller.can_manage_sessions {
        return Err(LiveApiError::forbidden(
            "Insufficient permission to manage live sessions",
        ));
    }
    if caller.can_observe_sessions {
        if let Some(ref units) = caller.org_unit_scope {
            let backend = db.get_database_backend();
            let row = db
                .query_one(Statement::from_sql_and_values(
                    backend,
                    "SELECT section_subject_id FROM live_sessions WHERE org_id = $1 AND id = $2",
                    vec![caller.org_id.into(), session_id.into()],
                ))
                .await?
                .ok_or_else(|| LiveApiError::not_found("Live session not found"))?;
            let ss_id: Option<Uuid> = row.try_get("", "section_subject_id")?;
            if let Some(ss) = ss_id
                && !section_subject_in_scope(db, caller.org_id, ss, units).await?
            {
                return Err(LiveApiError::forbidden(
                    "Session is outside your organizational unit scope",
                ));
            }
        }
        return Ok(());
    }

    let user_id = caller
        .user_id
        .ok_or_else(|| LiveApiError::unauthorized("User session required"))?;
    let backend = db.get_database_backend();
    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT host_user_id, section_subject_id FROM live_sessions WHERE org_id = $1 AND id = $2",
            vec![caller.org_id.into(), session_id.into()],
        ))
        .await?
        .ok_or_else(|| LiveApiError::not_found("Live session not found"))?;
    let host_user_id: Uuid = row.try_get("", "host_user_id")?;
    if host_user_id == user_id {
        return Ok(());
    }
    let ss_id: Option<Uuid> = row.try_get("", "section_subject_id")?;
    if let Some(ss) = ss_id
        && teacher_owns_section_subject(db, caller.org_id, user_id, ss).await?
    {
        return Ok(());
    }
    Err(LiveApiError::forbidden(
        "You can only manage your own live sessions or classes assigned to you",
    ))
}

fn row_to_session_dto(row: &sea_orm::QueryResult) -> Result<LiveSessionDto, LiveApiError> {
    Ok(LiveSessionDto {
        id: row.try_get("", "id")?,
        org_id: row.try_get("", "org_id")?,
        section_subject_id: row.try_get("", "section_subject_id")?,
        scheduled_lesson_id: row.try_get("", "scheduled_lesson_id")?,
        lms_lesson_id: row.try_get("", "lms_lesson_id")?,
        host_user_id: row.try_get("", "host_user_id")?,
        title: row.try_get("", "title")?,
        title_ar: row.try_get("", "title_ar")?,
        provider: row.try_get("", "provider")?,
        room_name: row.try_get("", "room_name")?,
        external_join_url: row.try_get("", "external_join_url")?,
        status: row.try_get("", "status")?,
        scheduled_start_at: row.try_get("", "scheduled_start_at")?,
        started_at: row.try_get("", "started_at")?,
        ended_at: row.try_get("", "ended_at")?,
        recording_storage_key: row.try_get("", "recording_storage_key")?,
        settings_json: row.try_get("", "settings_json")?,
        created_at: row.try_get("", "created_at")?,
    })
}

/// Return module readiness and LiveKit configuration presence.
pub async fn status() -> Json<LiveResponse<LiveModuleStatusDto>> {
    let lk = LiveKitConfig::from_env();
    LiveResponse::ok(LiveModuleStatusDto {
        module: "live",
        status: "ready",
        livekit_configured: lk.is_some(),
        livekit_url: lk.map(|c| c.url),
    })
}

/// List live virtual classroom sessions for the caller's organization.
pub async fn list_sessions(
    Extension(caller): Extension<LiveCaller>,
    Query(query): Query<ListSessionsQuery>,
    State(state): State<LiveState>,
) -> Result<Json<LiveResponse<Vec<LiveSessionDto>>>, LiveApiError> {
    let backend = state.db.get_database_backend();
    let rows = if caller.can_observe_sessions {
        state
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT id, org_id, section_subject_id, scheduled_lesson_id, lms_lesson_id,
                        host_user_id, title, title_ar, provider, room_name, external_join_url,
                        status, scheduled_start_at, started_at, ended_at, recording_storage_key, settings_json, created_at
                 FROM live_sessions
                 WHERE org_id = $1
                   AND ($2 IS NULL OR section_subject_id = $2)
                   AND ($3 IS NULL OR status = $3)
                 ORDER BY COALESCE(scheduled_start_at, created_at) DESC
                 LIMIT 100",
                vec![
                    caller.org_id.into(),
                    query.section_subject_id.into(),
                    query.status.into(),
                ],
            ))
            .await?
    } else if caller.can_manage_sessions {
        let user_id = caller
            .user_id
            .ok_or_else(|| LiveApiError::unauthorized("User session required"))?;
        state
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT ls.id, ls.org_id, ls.section_subject_id, ls.scheduled_lesson_id, ls.lms_lesson_id,
                        ls.host_user_id, ls.title, ls.title_ar, ls.provider, ls.room_name, ls.external_join_url,
                        ls.status, ls.scheduled_start_at, ls.started_at, ls.ended_at, ls.recording_storage_key, ls.settings_json, ls.created_at
                 FROM live_sessions ls
                 WHERE ls.org_id = $1
                   AND ($2 IS NULL OR ls.section_subject_id = $2)
                   AND ($3 IS NULL OR ls.status = $3)
                   AND (
                       ls.host_user_id = $4
                       OR ls.section_subject_id IS NULL
                       OR EXISTS (
                           SELECT 1
                           FROM section_subjects ss
                           INNER JOIN employees e ON e.org_id = ls.org_id AND e.user_id = $4 AND e.is_deleted = false
                           WHERE ss.id = ls.section_subject_id
                             AND (ss.instructor_id = e.id OR ss.assistant_instructor_id = e.id OR ss.substitute_instructor_id = e.id)
                       )
                   )
                 ORDER BY COALESCE(ls.scheduled_start_at, ls.created_at) DESC
                 LIMIT 100",
                vec![
                    caller.org_id.into(),
                    query.section_subject_id.into(),
                    query.status.into(),
                    user_id.into(),
                ],
            ))
            .await?
    } else {
        let user_id = caller
            .user_id
            .ok_or_else(|| LiveApiError::unauthorized("User session required"))?;
        state
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT ls.id, ls.org_id, ls.section_subject_id, ls.scheduled_lesson_id, ls.lms_lesson_id,
                        ls.host_user_id, ls.title, ls.title_ar, ls.provider, ls.room_name, ls.external_join_url,
                        ls.status, ls.scheduled_start_at, ls.started_at, ls.ended_at, ls.recording_storage_key, ls.settings_json, ls.created_at
                 FROM live_sessions ls
                 WHERE ls.org_id = $1
                   AND ($2 IS NULL OR ls.section_subject_id = $2)
                   AND ($3 IS NULL OR ls.status = $3)
                   AND (
                       ls.section_subject_id IS NULL
                       OR EXISTS (
                           SELECT 1
                           FROM section_subjects ss
                           INNER JOIN enrollments e ON e.org_id = ls.org_id AND e.section_id = ss.section_id
                           INNER JOIN students s ON s.id = e.student_id AND s.org_id = ls.org_id
                           WHERE ss.id = ls.section_subject_id
                             AND s.user_id = $4
                             AND s.is_deleted = false
                             AND LOWER(e.status) = 'active'
                       )
                       OR EXISTS (
                           SELECT 1
                           FROM section_subjects ss
                           INNER JOIN employees emp ON emp.org_id = ls.org_id AND emp.user_id = $4 AND emp.is_deleted = false
                           WHERE ss.id = ls.section_subject_id
                             AND (ss.instructor_id = emp.id OR ss.assistant_instructor_id = emp.id OR ss.substitute_instructor_id = emp.id)
                       )
                   )
                 ORDER BY COALESCE(ls.scheduled_start_at, ls.created_at) DESC
                 LIMIT 100",
                vec![
                    caller.org_id.into(),
                    query.section_subject_id.into(),
                    query.status.into(),
                    user_id.into(),
                ],
            ))
            .await?
    };

    let mut sessions = rows
        .iter()
        .map(row_to_session_dto)
        .collect::<Result<Vec<_>, _>>()?;

    if caller.can_observe_sessions
        && let Some(ref units) = caller.org_unit_scope
    {
        let mut filtered = Vec::with_capacity(sessions.len());
        for s in sessions {
            if let Some(ss_id) = s.section_subject_id {
                if section_subject_in_scope(&state.db, caller.org_id, ss_id, units).await? {
                    filtered.push(s);
                }
            } else {
                filtered.push(s);
            }
        }
        sessions = filtered;
    }

    Ok(LiveResponse::ok(sessions))
}

/// Create a new live session (Self-hosted LiveKit or External Provider URL).
pub async fn create_session(
    Extension(caller): Extension<LiveCaller>,
    State(state): State<LiveState>,
    Json(req): Json<CreateLiveSessionRequest>,
) -> Result<Json<LiveResponse<LiveSessionDto>>, LiveApiError> {
    if !caller.can_manage_sessions {
        return Err(LiveApiError::forbidden(
            "Insufficient permission to create live sessions",
        ));
    }
    let host_user_id = caller
        .user_id
        .ok_or_else(|| LiveApiError::unauthorized("User session required"))?;

    if let Some(ss_id) = req.section_subject_id
        && !caller.can_observe_sessions
        && !teacher_owns_section_subject(&state.db, caller.org_id, host_user_id, ss_id).await?
    {
        return Err(LiveApiError::forbidden(
            "You can only create sessions for classes assigned to you",
        ));
    }

    let title = req.title.trim();
    if title.is_empty() {
        return Err(LiveApiError::bad_request("Session title is required"));
    }

    let provider = req
        .provider
        .as_deref()
        .unwrap_or("livekit")
        .trim()
        .to_ascii_lowercase();
    if !VALID_PROVIDERS.contains(&provider.as_str()) {
        return Err(LiveApiError::bad_request(format!(
            "Unsupported live provider '{provider}'"
        )));
    }

    let id = Uuid::new_v4();
    let room_name = format!(
        "orbis-{}-{}",
        &caller.org_id.simple().to_string()[..8],
        &id.simple().to_string()[..12]
    );
    let mut external_join_url = req
        .external_join_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    if provider == "external_jitsi" && external_join_url.is_none() {
        external_join_url = Some(format!("https://meet.jit.si/{room_name}"));
    }
    if provider != "livekit" && external_join_url.is_none() {
        return Err(LiveApiError::bad_request(
            "external_join_url is required for external live providers",
        ));
    }
    if let Some(ref url) = external_join_url
        && !(url.starts_with("https://") || url.starts_with("http://"))
    {
        return Err(LiveApiError::bad_request(
            "external_join_url must start with https:// or http://",
        ));
    }
    let settings_json = normalize_settings_json(req.settings_json.as_deref())?;
    let now = Utc::now();

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO live_sessions (
                id, org_id, section_subject_id, scheduled_lesson_id, lms_lesson_id,
                host_user_id, title, title_ar, provider, room_name, external_join_url,
                status, scheduled_start_at, settings_json, created_at, updated_at
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'scheduled', $12, $13, $14, $15)",
            vec![
                id.into(),
                caller.org_id.into(),
                req.section_subject_id.into(),
                req.scheduled_lesson_id.into(),
                req.lms_lesson_id.into(),
                host_user_id.into(),
                title.into(),
                req.title_ar.clone().into(),
                provider.clone().into(),
                room_name.clone().into(),
                external_join_url.clone().into(),
                req.scheduled_start_at.into(),
                settings_json.clone().into(),
                now.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LiveResponse::ok(LiveSessionDto {
        id,
        org_id: caller.org_id,
        section_subject_id: req.section_subject_id,
        scheduled_lesson_id: req.scheduled_lesson_id,
        lms_lesson_id: req.lms_lesson_id,
        host_user_id,
        title: title.to_string(),
        title_ar: req.title_ar,
        provider,
        room_name,
        external_join_url,
        status: "scheduled".to_string(),
        scheduled_start_at: req.scheduled_start_at,
        started_at: None,
        ended_at: None,
        recording_storage_key: None,
        settings_json,
        created_at: now,
    }))
}

/// Start a scheduled live session.
pub async fn start_session(
    Extension(caller): Extension<LiveCaller>,
    Path(session_id): Path<Uuid>,
    State(state): State<LiveState>,
) -> Result<Json<LiveResponse<LiveSessionDto>>, LiveApiError> {
    update_session_status(caller, session_id, &state.db, "live").await
}

/// End an active live session.
pub async fn end_session(
    Extension(caller): Extension<LiveCaller>,
    Path(session_id): Path<Uuid>,
    State(state): State<LiveState>,
) -> Result<Json<LiveResponse<LiveSessionDto>>, LiveApiError> {
    update_session_status(caller, session_id, &state.db, "ended").await
}

/// Cancel a scheduled live session.
pub async fn cancel_session(
    Extension(caller): Extension<LiveCaller>,
    Path(session_id): Path<Uuid>,
    State(state): State<LiveState>,
) -> Result<Json<LiveResponse<LiveSessionDto>>, LiveApiError> {
    update_session_status(caller, session_id, &state.db, "cancelled").await
}

/// Update an existing live session's metadata.
pub async fn update_session(
    Extension(caller): Extension<LiveCaller>,
    Path(session_id): Path<Uuid>,
    State(state): State<LiveState>,
    Json(req): Json<UpdateLiveSessionRequest>,
) -> Result<Json<LiveResponse<LiveSessionDto>>, LiveApiError> {
    ensure_manage_session_ownership(&state.db, &caller, session_id).await?;
    if let Some(ss_id) = req.section_subject_id
        && !caller.can_observe_sessions
    {
        let user_id = caller
            .user_id
            .ok_or_else(|| LiveApiError::unauthorized("User session required"))?;
        if !teacher_owns_section_subject(&state.db, caller.org_id, user_id, ss_id).await? {
            return Err(LiveApiError::forbidden(
                "You can only assign sessions to classes assigned to you",
            ));
        }
    }

    let title = req.title.trim().to_string();
    if title.is_empty() {
        return Err(LiveApiError::bad_request("Session title is required"));
    }

    let provider = req
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("livekit")
        .to_string();
    if !VALID_PROVIDERS.contains(&provider.as_str()) {
        return Err(LiveApiError::bad_request("Unsupported live provider"));
    }

    let external_join_url = req
        .external_join_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if provider != "livekit" && external_join_url.is_none() {
        return Err(LiveApiError::bad_request(
            "External join URL is required for external live providers",
        ));
    }

    let settings_json = normalize_settings_json(req.settings_json.as_deref())?;
    let now = Utc::now();
    let backend = state.db.get_database_backend();
    let res = state
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "UPDATE live_sessions
             SET title = $3, title_ar = $4, provider = $5, external_join_url = $6,
                 section_subject_id = $7, scheduled_lesson_id = $8, lms_lesson_id = $9,
                 scheduled_start_at = $10, settings_json = $11, updated_at = $12
             WHERE org_id = $1 AND id = $2",
            vec![
                caller.org_id.into(),
                session_id.into(),
                title.into(),
                req.title_ar
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .into(),
                provider.into(),
                external_join_url.into(),
                req.section_subject_id.into(),
                req.scheduled_lesson_id.into(),
                req.lms_lesson_id.into(),
                req.scheduled_start_at.into(),
                settings_json.into(),
                now.into(),
            ],
        ))
        .await?;
    if res.rows_affected() == 0 {
        return Err(LiveApiError::not_found("Live session not found"));
    }

    let row = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT id, org_id, section_subject_id, scheduled_lesson_id, lms_lesson_id,
                    host_user_id, title, title_ar, provider, room_name, external_join_url,
                    status, scheduled_start_at, started_at, ended_at, recording_storage_key, settings_json, created_at
             FROM live_sessions WHERE org_id = $1 AND id = $2",
            vec![caller.org_id.into(), session_id.into()],
        ))
        .await?
        .ok_or_else(|| LiveApiError::not_found("Live session not found"))?;

    Ok(LiveResponse::ok(row_to_session_dto(&row)?))
}

/// Delete a live session and its participant records.
pub async fn delete_session(
    Extension(caller): Extension<LiveCaller>,
    Path(session_id): Path<Uuid>,
    State(state): State<LiveState>,
) -> Result<Json<LiveResponse<()>>, LiveApiError> {
    ensure_manage_session_ownership(&state.db, &caller, session_id).await?;

    let backend = state.db.get_database_backend();
    state
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "DELETE FROM live_session_participants WHERE org_id = $1 AND session_id = $2",
            vec![caller.org_id.into(), session_id.into()],
        ))
        .await?;

    let res = state
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "DELETE FROM live_sessions WHERE org_id = $1 AND id = $2",
            vec![caller.org_id.into(), session_id.into()],
        ))
        .await?;
    if res.rows_affected() == 0 {
        return Err(LiveApiError::not_found("Live session not found"));
    }

    Ok(LiveResponse::ok(()))
}

async fn update_session_status(
    caller: LiveCaller,
    session_id: Uuid,
    db: &DatabaseConnection,
    next_status: &str,
) -> Result<Json<LiveResponse<LiveSessionDto>>, LiveApiError> {
    ensure_manage_session_ownership(db, &caller, session_id).await?;

    let now = Utc::now();
    let backend = db.get_database_backend();
    let sql = if next_status == "live" {
        "UPDATE live_sessions SET status = 'live', started_at = COALESCE(started_at, $3), updated_at = $3
         WHERE org_id = $1 AND id = $2"
    } else if next_status == "cancelled" {
        "UPDATE live_sessions SET status = 'cancelled', updated_at = $3
         WHERE org_id = $1 AND id = $2"
    } else {
        "UPDATE live_sessions SET status = 'ended', ended_at = COALESCE(ended_at, $3), updated_at = $3
         WHERE org_id = $1 AND id = $2"
    };

    let res = db
        .execute(Statement::from_sql_and_values(
            backend,
            sql,
            vec![caller.org_id.into(), session_id.into(), now.into()],
        ))
        .await?;
    if res.rows_affected() == 0 {
        return Err(LiveApiError::not_found("Live session not found"));
    }

    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT id, org_id, section_subject_id, scheduled_lesson_id, lms_lesson_id,
                    host_user_id, title, title_ar, provider, room_name, external_join_url,
                    status, scheduled_start_at, started_at, ended_at, recording_storage_key, settings_json, created_at
             FROM live_sessions WHERE org_id = $1 AND id = $2",
            vec![caller.org_id.into(), session_id.into()],
        ))
        .await?
        .ok_or_else(|| LiveApiError::not_found("Live session not found"))?;

    Ok(LiveResponse::ok(row_to_session_dto(&row)?))
}

/// Issue a LiveKit JWT join token or return the external meeting join URL after strict enrollment checks.
fn is_private_or_loopback_host(host: &str) -> bool {
    if host == "localhost" || host == "127.0.0.1" {
        return true;
    }
    if host.starts_with("10.") || host.starts_with("192.168.") {
        return true;
    }
    if let Some(rest) = host.strip_prefix("172.")
        && let Some((second, _)) = rest.split_once('.')
        && let Ok(octet) = second.parse::<u8>()
    {
        return (16..=31).contains(&octet);
    }
    false
}

fn resolve_livekit_client_url(configured_url: &str, headers: &HeaderMap) -> String {
    let Some(rest) = configured_url.strip_prefix("ws://") else {
        return configured_url.to_string();
    };
    let (cfg_host, port_part) = match rest.split_once(':') {
        Some((h, p)) => (h, format!(":{p}")),
        None => (rest, String::new()),
    };
    if !is_private_or_loopback_host(cfg_host) {
        return configured_url.to_string();
    }
    let Some(raw_host) = headers.get("host").and_then(|v| v.to_str().ok()) else {
        return configured_url.to_string();
    };
    let req_host = if raw_host.starts_with('[') {
        raw_host
    } else {
        raw_host.split(':').next().unwrap_or("")
    }
    .trim();
    if req_host.is_empty() {
        return configured_url.to_string();
    }
    format!("ws://{req_host}{port_part}")
}

pub async fn join_token(
    Extension(caller): Extension<LiveCaller>,
    headers: HeaderMap,
    Query(query): Query<JoinTokenQuery>,
    Path(session_id): Path<Uuid>,
    State(state): State<LiveState>,
) -> Result<Json<LiveResponse<JoinTokenResponseDto>>, LiveApiError> {
    let user_id = caller
        .user_id
        .ok_or_else(|| LiveApiError::unauthorized("User session required"))?;
    let backend = state.db.get_database_backend();

    let session_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT ls.id, ls.section_subject_id, ls.scheduled_lesson_id, ls.host_user_id,
                    ls.provider, ls.room_name, ls.external_join_url, ls.status, ls.started_at,
                    ls.settings_json, ls.title, ls.title_ar,
                    sec.name AS section_name, sec.name_ar AS section_name_ar,
                    COALESCE(NULLIF(TRIM(host.display_name), ''),
                        NULLIF(CONCAT_WS(' ', NULLIF(TRIM(host.first_name_ar), ''), NULLIF(TRIM(host.last_name_ar), '')), ''),
                        NULLIF(CONCAT_WS(' ', NULLIF(TRIM(host.first_name), ''), NULLIF(TRIM(host.last_name), '')), '')
                    ) AS host_name,
                    (SELECT COALESCE(
                        NULLIF(TRIM(p.display_name), ''),
                        NULLIF(CONCAT_WS(' ', NULLIF(TRIM(p.first_name_ar), ''), NULLIF(TRIM(p.middle_name_ar), ''), NULLIF(TRIM(p.last_name_ar), '')), ''),
                        NULLIF(CONCAT_WS(' ', NULLIF(TRIM(p.first_name), ''), NULLIF(TRIM(p.middle_name), ''), NULLIF(TRIM(p.last_name), '')), '')
                     ) FROM users u JOIN persons p ON p.id = u.person_id
                       WHERE u.id = $3) AS participant_name
             FROM live_sessions ls
             LEFT JOIN users hu ON hu.id = ls.host_user_id
             LEFT JOIN persons host ON host.id = hu.person_id
             LEFT JOIN section_subjects ss ON ss.id = ls.section_subject_id AND ss.org_id = ls.org_id
             LEFT JOIN sections sec ON sec.id = ss.section_id AND sec.org_id = ls.org_id
             WHERE ls.org_id = $1 AND ls.id = $2",
            vec![caller.org_id.into(), session_id.into(), user_id.into()],
        ))
        .await?
        .ok_or_else(|| LiveApiError::not_found("Live session not found"))?;

    let status: String = session_row.try_get("", "status")?;
    if status == "ended" || status == "cancelled" {
        return Err(LiveApiError::bad_request(
            "This live session has already ended",
        ));
    }

    let host_user_id: Uuid = session_row.try_get("", "host_user_id")?;
    let section_subject_id: Option<Uuid> = session_row.try_get("", "section_subject_id")?;
    let scheduled_lesson_id: Option<Uuid> = session_row.try_get("", "scheduled_lesson_id")?;
    let started_at: Option<DateTime<Utc>> = session_row.try_get("", "started_at")?;

    let is_assigned_teacher = match section_subject_id {
        Some(ss_id) => {
            teacher_owns_section_subject(&state.db, caller.org_id, user_id, ss_id).await?
        }
        None => false,
    };
    let is_session_host = host_user_id == user_id || is_assigned_teacher;
    let requested_mode = query.mode.as_deref().unwrap_or("auto");

    let (role, is_hidden) = if caller.can_observe_sessions
        && (requested_mode == "observer_hidden"
            || requested_mode == "observer_visible"
            || !is_session_host)
    {
        if let (Some(units), Some(ss_id)) = (caller.org_unit_scope.as_deref(), section_subject_id)
            && !section_subject_in_scope(&state.db, caller.org_id, ss_id, units).await?
        {
            return Err(LiveApiError::forbidden(
                "Session is outside your organizational unit scope",
            ));
        }
        if status != "live" && !is_session_host {
            return Err(LiveApiError::bad_request(
                "This live session has not started yet",
            ));
        }
        ("observer", requested_mode == "observer_hidden")
    } else if is_session_host {
        ("host", false)
    } else {
        if status != "live" {
            return Err(LiveApiError::bad_request(
                "This live session has not started yet",
            ));
        }
        ("student", false)
    };

    // Only enforce student enrollment & record student_id when joining as a student.
    let student_id = if role == "student" {
        resolve_and_authorize_student(&state.db, caller.org_id, user_id, section_subject_id, false)
            .await?
    } else {
        None
    };

    let now = Utc::now();
    let provider: String = session_row.try_get("", "provider")?;
    let room_name: String = session_row.try_get("", "room_name")?;
    let external_join_url: Option<String> = session_row.try_get("", "external_join_url")?;
    let settings_json: Option<String> = session_row.try_get("", "settings_json")?;
    let student_media_mode = parse_student_media_mode(settings_json.as_deref());
    let chat_locked = parse_chat_locked(settings_json.as_deref());
    let (
        can_publish,
        can_publish_sources,
        can_publish_audio,
        can_publish_video,
        can_publish_screen,
        mut can_publish_data,
    ) = resolve_media_permissions(role, &student_media_mode, is_hidden);
    if chat_locked && role != "host" {
        can_publish_data = false;
    }

    // Upsert participant record
    let participant_id = Uuid::new_v4();
    let joined_at_initial = if provider == "livekit" {
        None
    } else {
        Some(now)
    };
    state
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO live_session_participants (
                id, org_id, session_id, user_id, student_id, role, joined_at, created_at, updated_at
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (org_id, session_id, user_id)
             DO UPDATE SET student_id = COALESCE(EXCLUDED.student_id, live_session_participants.student_id),
                           role = EXCLUDED.role,
                           joined_at = COALESCE(live_session_participants.joined_at, EXCLUDED.joined_at),
                           updated_at = EXCLUDED.updated_at",
            vec![
                participant_id.into(),
                caller.org_id.into(),
                session_id.into(),
                user_id.into(),
                student_id.into(),
                role.into(),
                joined_at_initial.into(),
                now.into(),
                now.into(),
            ],
        ))
        .await?;

    let participant_name: Option<String> = session_row.try_get("", "participant_name")?;
    if provider == "livekit" {
        let cfg = LiveKitConfig::from_env().ok_or_else(|| {
            LiveApiError::internal(
                "LiveKit is not configured (LIVEKIT_URL / LIVEKIT_API_KEY / LIVEKIT_API_SECRET)",
            )
        })?;
        let token = issue_access_token(
            &cfg,
            &user_id.to_string(),
            participant_name.as_deref(),
            VideoGrant {
                room_join: true,
                room: room_name.clone(),
                room_admin: role == "host",
                can_publish,
                can_publish_sources,
                can_subscribe: true,
                can_publish_data,
                hidden: if is_hidden { Some(true) } else { None },
            },
            900,
        )
        .map_err(LiveApiError::internal)?;

        let resolved_url = resolve_livekit_client_url(&cfg.url, &headers);

        Ok(LiveResponse::ok(JoinTokenResponseDto {
            session_id,
            title: session_row.try_get("", "title")?,
            title_ar: session_row.try_get("", "title_ar")?,
            participant_name,
            host_name: session_row.try_get("", "host_name")?,
            section_name: session_row.try_get("", "section_name")?,
            section_name_ar: session_row.try_get("", "section_name_ar")?,
            provider,
            room_name,
            role: role.to_string(),
            is_hidden,
            student_media_mode,
            can_publish_audio,
            can_publish_video,
            can_publish_screen,
            server_url: Some(resolved_url),
            token: Some(token),
            external_join_url: None,
        }))
    } else {
        // External provider: mark attendance on verified join click if student & academic link exist.
        if let Some(sid) = student_id {
            let _ = record_live_attendance(
                &state.db,
                caller.org_id,
                session_id,
                sid,
                section_subject_id,
                scheduled_lesson_id,
                started_at,
                now,
            )
            .await;
        }
        Ok(LiveResponse::ok(JoinTokenResponseDto {
            session_id,
            title: session_row.try_get("", "title")?,
            title_ar: session_row.try_get("", "title_ar")?,
            participant_name,
            host_name: session_row.try_get("", "host_name")?,
            section_name: session_row.try_get("", "section_name")?,
            section_name_ar: session_row.try_get("", "section_name_ar")?,
            provider,
            room_name,
            role: role.to_string(),
            is_hidden,
            student_media_mode,
            can_publish_audio,
            can_publish_video,
            can_publish_screen,
            server_url: None,
            token: None,
            external_join_url,
        }))
    }
}

async fn resolve_and_authorize_student(
    db: &DatabaseConnection,
    org_id: Uuid,
    user_id: Uuid,
    section_subject_id: Option<Uuid>,
    is_host: bool,
) -> Result<Option<Uuid>, LiveApiError> {
    let backend = db.get_database_backend();
    let student_row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT id FROM students WHERE org_id = $1 AND user_id = $2 AND is_deleted = false LIMIT 1",
            vec![org_id.into(), user_id.into()],
        ))
        .await?;
    let student_id = student_row.and_then(|r| r.try_get::<Uuid>("", "id").ok());

    if is_host {
        return Ok(student_id);
    }

    if let Some(ss_id) = section_subject_id {
        let sid = student_id.ok_or_else(|| {
            LiveApiError::forbidden("Only enrolled students or instructors can join this session")
        })?;
        let enrolled = db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT 1 AS ok
                 FROM section_subjects ss
                 INNER JOIN enrollments e ON e.org_id = $1 AND e.section_id = ss.section_id
                 WHERE ss.id = $2 AND e.student_id = $3 AND LOWER(e.status) = 'active'
                 LIMIT 1",
                vec![org_id.into(), ss_id.into(), sid.into()],
            ))
            .await?;
        if enrolled.is_none() {
            return Err(LiveApiError::forbidden(
                "You are not actively enrolled in this section",
            ));
        }
    }

    Ok(student_id)
}

#[derive(Deserialize)]
struct LiveKitWebhookPayload {
    event: String,
    room: Option<LiveKitWebhookRoom>,
    participant: Option<LiveKitWebhookParticipant>,
}

#[derive(Deserialize)]
struct LiveKitWebhookRoom {
    name: String,
}

#[derive(Deserialize)]
struct LiveKitWebhookParticipant {
    identity: String,
    sid: Option<String>,
}

const PARTICIPANT_JOIN: &str = "UPDATE live_session_participants
    SET joined_at = CASE WHEN left_at IS NULL THEN COALESCE(joined_at, $4) ELSE $4 END,
    left_at = NULL, updated_at = $4, connection_sid = $5
    WHERE org_id = $1 AND session_id = $2 AND user_id = $3
    AND (connection_sid IS NULL OR connection_sid <> $5)";

const PARTICIPANT_LEAVE: &str = "UPDATE live_session_participants
    SET left_at = $4, duration_secs = duration_secs + $5, updated_at = $4
    WHERE org_id = $1 AND session_id = $2 AND user_id = $3
    AND left_at IS NULL AND joined_at IS NOT NULL
    AND (connection_sid = $6 OR (connection_sid IS NULL AND $6 IS NULL))";

/// Handle signed LiveKit Server Webhooks (`participant_joined`, `participant_left`).
pub async fn handle_livekit_webhook(
    State(state): State<LiveState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, LiveApiError> {
    let cfg = LiveKitConfig::from_env()
        .ok_or_else(|| LiveApiError::internal("LiveKit webhook secret not configured"))?;
    let auth_header = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| LiveApiError::unauthorized("Missing Authorization header"))?;

    verify_webhook_signature(&cfg, auth_header, &body).map_err(LiveApiError::unauthorized)?;

    let payload: LiveKitWebhookPayload = serde_json::from_slice(&body)
        .map_err(|e| LiveApiError::bad_request(format!("Invalid webhook JSON: {e}")))?;

    let room_name = match payload.room.map(|r| r.name) {
        Some(name) => name,
        None => return Ok(StatusCode::OK),
    };
    let Some(participant) = payload.participant else {
        return Ok(StatusCode::OK);
    };
    let identity_str = participant.identity;
    let sid = participant.sid.filter(|s| !s.is_empty());
    let Ok(user_id) = Uuid::parse_str(&identity_str) else {
        return Ok(StatusCode::OK);
    };

    let backend = state.db.get_database_backend();
    let Some(session_row) = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT id, org_id, section_subject_id, scheduled_lesson_id, lms_lesson_id, started_at
             FROM live_sessions WHERE room_name = $1 LIMIT 1",
            vec![room_name.into()],
        ))
        .await?
    else {
        return Ok(StatusCode::OK);
    };

    let session_id: Uuid = session_row.try_get("", "id")?;
    let org_id: Uuid = session_row.try_get("", "org_id")?;
    let section_subject_id: Option<Uuid> = session_row.try_get("", "section_subject_id")?;
    let scheduled_lesson_id: Option<Uuid> = session_row.try_get("", "scheduled_lesson_id")?;
    let lms_lesson_id: Option<Uuid> = session_row.try_get("", "lms_lesson_id")?;
    let started_at: Option<DateTime<Utc>> = session_row.try_get("", "started_at")?;
    let now = Utc::now();

    match payload.event.as_str() {
        "participant_joined" => {
            // When LiveKit replaces a duplicate identity the old leave may arrive
            // after the new join. Keep the open interval and transfer ownership.
            let result = state
                .db
                .execute(Statement::from_sql_and_values(
                    backend,
                    PARTICIPANT_JOIN,
                    vec![
                        org_id.into(),
                        session_id.into(),
                        user_id.into(),
                        now.into(),
                        sid.into(),
                    ],
                ))
                .await?;
            if result.rows_affected() == 0 {
                return Ok(StatusCode::OK);
            }

            if let Some(p_row) = state
                .db
                .query_one(Statement::from_sql_and_values(
                    backend,
                    "SELECT student_id FROM live_session_participants
                     WHERE org_id = $1 AND session_id = $2 AND user_id = $3 LIMIT 1",
                    vec![org_id.into(), session_id.into(), user_id.into()],
                ))
                .await?
                && let Ok(Some(student_id)) = p_row.try_get::<Option<Uuid>>("", "student_id")
            {
                let _ = record_live_attendance(
                    &state.db,
                    org_id,
                    session_id,
                    student_id,
                    section_subject_id,
                    scheduled_lesson_id,
                    started_at,
                    now,
                )
                .await;
            }
        }
        "participant_left" => {
            if let Some(p_row) = state
                .db
                .query_one(Statement::from_sql_and_values(
                    backend,
                    "SELECT student_id, joined_at, duration_secs FROM live_session_participants
                     WHERE org_id = $1 AND session_id = $2 AND user_id = $3 LIMIT 1",
                    vec![org_id.into(), session_id.into(), user_id.into()],
                ))
                .await?
            {
                let joined_at: Option<DateTime<Utc>> = p_row.try_get("", "joined_at")?;
                let delta_secs = joined_at
                    .map(|j| (now - j).num_seconds().max(0) as i32)
                    .unwrap_or(0);
                let result = state
                    .db
                    .execute(Statement::from_sql_and_values(
                        backend,
                        PARTICIPANT_LEAVE,
                        vec![
                            org_id.into(),
                            session_id.into(),
                            user_id.into(),
                            now.into(),
                            delta_secs.into(),
                            sid.into(),
                        ],
                    ))
                    .await?;

                if result.rows_affected() == 0 {
                    return Ok(StatusCode::OK);
                }
                let total_secs = p_row
                    .try_get::<i32>("", "duration_secs")?
                    .saturating_add(delta_secs);

                if let (Some(lesson_id), Ok(Some(student_id))) = (
                    lms_lesson_id,
                    p_row.try_get::<Option<Uuid>>("", "student_id"),
                ) && total_secs >= 60
                {
                    let _ = record_lms_live_completion(
                        &state.db, org_id, lesson_id, student_id, session_id, now,
                    )
                    .await;
                }
            }
        }
        _ => {}
    }

    Ok(StatusCode::OK)
}

#[allow(clippy::too_many_arguments)]
async fn record_live_attendance(
    db: &DatabaseConnection,
    org_id: Uuid,
    session_id: Uuid,
    student_id: Uuid,
    section_subject_id: Option<Uuid>,
    scheduled_lesson_id: Option<Uuid>,
    started_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Result<(), sea_orm::DbErr> {
    if section_subject_id.is_none() && scheduled_lesson_id.is_none() {
        return Ok(());
    }
    let backend = db.get_database_backend();
    let section_id: Option<Uuid> = if let Some(ss_id) = section_subject_id {
        db.query_one(Statement::from_sql_and_values(
            backend,
            "SELECT section_id FROM section_subjects WHERE id = $1 LIMIT 1",
            vec![ss_id.into()],
        ))
        .await?
        .and_then(|r| r.try_get::<Option<Uuid>>("", "section_id").ok())
        .flatten()
    } else {
        None
    };

    let status = match started_at {
        Some(start) if (now - start).num_minutes() > 10 => "late",
        _ => "present",
    };
    let attendance_date = now.date_naive();
    let att_id = Uuid::new_v4();

    if let Some(lesson_id) = scheduled_lesson_id {
        db.execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO attendances (
                id, org_id, student_id, section_id, section_subject_id, scheduled_lesson_id,
                attendance_date, status, notes, created_at, updated_at
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'Auto-marked via Orbis Live', $9, $9)
             ON CONFLICT (student_id, scheduled_lesson_id, attendance_date)
             WHERE scheduled_lesson_id IS NOT NULL
             DO NOTHING",
            vec![
                att_id.into(),
                org_id.into(),
                student_id.into(),
                section_id.into(),
                section_subject_id.into(),
                lesson_id.into(),
                attendance_date.into(),
                status.into(),
                now.into(),
            ],
        ))
        .await?;
    } else if let Some(ss_id) = section_subject_id {
        db.execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO attendances (
                id, org_id, student_id, section_id, section_subject_id, scheduled_lesson_id,
                attendance_date, status, notes, created_at, updated_at
             ) VALUES ($1, $2, $3, $4, $5, NULL, $6, $7, 'Auto-marked via Orbis Live', $8, $8)
             ON CONFLICT (student_id, section_subject_id, attendance_date)
             WHERE scheduled_lesson_id IS NULL
             DO NOTHING",
            vec![
                att_id.into(),
                org_id.into(),
                student_id.into(),
                section_id.into(),
                ss_id.into(),
                attendance_date.into(),
                status.into(),
                now.into(),
            ],
        ))
        .await?;
    }

    db.execute(Statement::from_sql_and_values(
        backend,
        "UPDATE live_session_participants SET attendance_marked = true, updated_at = $4
         WHERE org_id = $1 AND session_id = $2 AND student_id = $3",
        vec![
            org_id.into(),
            session_id.into(),
            student_id.into(),
            now.into(),
        ],
    ))
    .await?;

    Ok(())
}

async fn record_lms_live_completion(
    db: &DatabaseConnection,
    org_id: Uuid,
    lesson_id: Uuid,
    student_id: Uuid,
    session_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), sea_orm::DbErr> {
    let backend = db.get_database_backend();
    let progress_id = Uuid::new_v4();
    db.execute(Statement::from_sql_and_values(
        backend,
        "INSERT INTO lms_lesson_progress (id, org_id, lesson_id, student_id, status, progress_pct, completed_at, updated_at)
         VALUES ($1, $2, $3, $4, 'completed', 100, $5, $5)
         ON CONFLICT (org_id, lesson_id, student_id)
         DO UPDATE SET status = 'completed', progress_pct = 100, completed_at = COALESCE(lms_lesson_progress.completed_at, EXCLUDED.completed_at), updated_at = EXCLUDED.updated_at",
        vec![progress_id.into(), org_id.into(), lesson_id.into(), student_id.into(), now.into()],
    ))
    .await?;

    if let Some(course_row) = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT m.course_id FROM lms_lessons l
             INNER JOIN lms_modules m ON m.id = l.module_id
             WHERE l.org_id = $1 AND l.id = $2 LIMIT 1",
            vec![org_id.into(), lesson_id.into()],
        ))
        .await?
    {
        let course_id: Uuid = course_row.try_get("", "course_id")?;
        let event_id = Uuid::new_v4();
        let payload = serde_json::json!({ "live_session_id": session_id });
        db.execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO lms_activity_events (id, org_id, student_id, course_id, verb, object_type, object_id, payload_json, occurred_at)
             VALUES ($1, $2, $3, $4, 'attended', 'live_session', $5, $6, $7)",
            vec![
                event_id.into(),
                org_id.into(),
                student_id.into(),
                course_id.into(),
                lesson_id.into(),
                payload.to_string().into(),
                now.into(),
            ],
        ))
        .await?;
    }

    Ok(())
}

fn parse_chat_locked(settings_json: Option<&str>) -> bool {
    settings_json
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .and_then(|v| v.get("chat_locked").and_then(|b| b.as_bool()))
        .unwrap_or(false)
}

#[derive(Debug, Deserialize)]
pub struct ModerateParticipantRequest {
    pub identity: String,
    #[serde(default)]
    pub remove: bool,
    pub can_publish_audio: Option<bool>,
    pub can_publish_video: Option<bool>,
    pub can_publish_data: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct RoomModerationRequest {
    pub chat_locked: bool,
    #[serde(default)]
    pub slow_mode_seconds: u32,
}

#[derive(Debug, Serialize)]
pub struct MuteAllResponseDto {
    pub muted_count: usize,
}

#[derive(Debug, Serialize)]
pub struct RoomModerationResponseDto {
    pub chat_locked: bool,
    pub slow_mode_seconds: u32,
}

async fn load_livekit_room_for_moderation(
    db: &DatabaseConnection,
    caller: &LiveCaller,
    session_id: Uuid,
) -> Result<(String, Option<String>, LiveKitConfig), LiveApiError> {
    ensure_manage_session_ownership(db, caller, session_id).await?;
    let backend = db.get_database_backend();
    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT provider, room_name, settings_json FROM live_sessions WHERE org_id = $1 AND id = $2",
            vec![caller.org_id.into(), session_id.into()],
        ))
        .await?
        .ok_or_else(|| LiveApiError::not_found("Live session not found"))?;
    let provider: String = row.try_get("", "provider")?;
    if provider != "livekit" {
        return Err(LiveApiError::bad_request(
            "In-room moderation is only supported for Orbis Live sessions",
        ));
    }
    let room_name: String = row.try_get("", "room_name")?;
    let settings_json: Option<String> = row.try_get("", "settings_json")?;
    let cfg = LiveKitConfig::from_env().ok_or_else(|| {
        LiveApiError::internal(
            "LiveKit is not configured (LIVEKIT_URL / LIVEKIT_API_KEY / LIVEKIT_API_SECRET)",
        )
    })?;
    Ok((room_name, settings_json, cfg))
}

/// Host moderation for an individual participant (grant/revoke speak, mute, or remove).
pub async fn moderate_participant(
    Extension(caller): Extension<LiveCaller>,
    Path(session_id): Path<Uuid>,
    State(state): State<LiveState>,
    Json(req): Json<ModerateParticipantRequest>,
) -> Result<Json<LiveResponse<()>>, LiveApiError> {
    let identity = req.identity.trim();
    if identity.is_empty() {
        return Err(LiveApiError::bad_request(
            "Participant identity is required",
        ));
    }
    if caller.user_id.map(|u| u.to_string()).as_deref() == Some(identity) && req.remove {
        return Err(LiveApiError::bad_request(
            "Cannot remove yourself from the session",
        ));
    }
    let (room_name, settings_json, cfg) =
        load_livekit_room_for_moderation(&state.db, &caller, session_id).await?;
    let client = reqwest::Client::new();
    if req.remove {
        crate::livekit::remove_participant(&client, &cfg, &room_name, identity)
            .await
            .map_err(LiveApiError::internal)?;
    } else {
        let chat_locked = parse_chat_locked(settings_json.as_deref());
        let audio = req.can_publish_audio.unwrap_or(false);
        let video = req.can_publish_video.unwrap_or(false);
        let data = req.can_publish_data.unwrap_or(!chat_locked);
        crate::livekit::update_participant_permission(
            &client, &cfg, &room_name, identity, audio, video, false, data,
        )
        .await
        .map_err(LiveApiError::internal)?;
    }
    Ok(LiveResponse::ok(()))
}

/// Mute all non-host participants' published audio tracks in the room.
pub async fn mute_all(
    Extension(caller): Extension<LiveCaller>,
    Path(session_id): Path<Uuid>,
    State(state): State<LiveState>,
) -> Result<Json<LiveResponse<MuteAllResponseDto>>, LiveApiError> {
    let (room_name, _, cfg) =
        load_livekit_room_for_moderation(&state.db, &caller, session_id).await?;
    let except = caller.user_id.map(|u| u.to_string());
    let client = reqwest::Client::new();
    let muted_count =
        crate::livekit::mute_all_participants(&client, &cfg, &room_name, except.as_deref())
            .await
            .map_err(LiveApiError::internal)?;
    Ok(LiveResponse::ok(MuteAllResponseDto { muted_count }))
}

/// Update room-wide moderation settings (chat lock & slow mode) in DB and LiveKit metadata.
pub async fn update_room_moderation(
    Extension(caller): Extension<LiveCaller>,
    Path(session_id): Path<Uuid>,
    State(state): State<LiveState>,
    Json(req): Json<RoomModerationRequest>,
) -> Result<Json<LiveResponse<RoomModerationResponseDto>>, LiveApiError> {
    let (room_name, settings_json, cfg) =
        load_livekit_room_for_moderation(&state.db, &caller, session_id).await?;
    let slow_mode_seconds = req.slow_mode_seconds.min(120);
    let mut settings_map = settings_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(s).ok())
        .unwrap_or_default();
    settings_map.insert(
        "chat_locked".to_string(),
        serde_json::Value::Bool(req.chat_locked),
    );
    settings_map.insert(
        "slow_mode_seconds".to_string(),
        serde_json::Value::Number(serde_json::Number::from(slow_mode_seconds)),
    );
    let next_settings = serde_json::Value::Object(settings_map).to_string();

    let backend = state.db.get_database_backend();
    state
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "UPDATE live_sessions SET settings_json = $3, updated_at = $4 WHERE org_id = $1 AND id = $2",
            vec![
                caller.org_id.into(),
                session_id.into(),
                next_settings.into(),
                Utc::now().into(),
            ],
        ))
        .await?;

    let metadata = serde_json::json!({
        "chatLocked": req.chat_locked,
        "slowModeSeconds": slow_mode_seconds,
    })
    .to_string();
    let client = reqwest::Client::new();
    crate::livekit::update_room_metadata(&client, &cfg, &room_name, &metadata)
        .await
        .map_err(LiveApiError::internal)?;

    Ok(LiveResponse::ok(RoomModerationResponseDto {
        chat_locked: req.chat_locked,
        slow_mode_seconds,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn device_transfer_keeps_one_attendance_interval_and_ignores_stale_leaves() {
        let db = sea_orm::Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        db.execute_unprepared(
            "CREATE TABLE live_session_participants (
             org_id BLOB, session_id BLOB, user_id BLOB, joined_at TEXT, left_at TEXT,
             updated_at TEXT, duration_secs INTEGER DEFAULT 0, connection_sid TEXT)",
        )
        .await
        .unwrap();
        let org = Uuid::new_v4();
        let session = Uuid::new_v4();
        let user = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(backend,
            "INSERT INTO live_session_participants (org_id, session_id, user_id) VALUES ($1, $2, $3)",
            vec![org.into(), session.into(), user.into()])).await.unwrap();
        let now = Utc::now();
        let event = |sid: &str, seconds: Option<i32>| {
            let mut params = vec![org.into(), session.into(), user.into(), now.into()];
            if let Some(delta) = seconds {
                params.push(delta.into());
            }
            params.push(sid.to_owned().into());
            Statement::from_sql_and_values(
                backend,
                if seconds.is_some() {
                    PARTICIPANT_LEAVE
                } else {
                    PARTICIPANT_JOIN
                },
                params,
            )
        };
        for (sid, seconds, expected) in [
            ("desktop", None, 1),
            ("mobile", None, 1),
            ("desktop", Some(45), 0),
            ("mobile", Some(90), 1),
            ("mobile", Some(90), 0),
            ("mobile", None, 0),
            ("new", None, 1),
            ("new", Some(30), 1),
        ] {
            assert_eq!(
                db.execute(event(sid, seconds))
                    .await
                    .unwrap()
                    .rows_affected(),
                expected
            );
        }
        let row = db
            .query_one(Statement::from_string(
                backend,
                "SELECT duration_secs FROM live_session_participants",
            ))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.try_get::<i32>("", "duration_secs").unwrap(), 120);
    }

    #[test]
    fn student_media_mode_parsing_and_permissions() {
        assert_eq!(parse_student_media_mode(None), "listen_only");
        assert_eq!(parse_student_media_mode(Some("{}")), "listen_only");
        assert_eq!(
            parse_student_media_mode(Some(r#"{"student_media_mode":"audio_only"}"#)),
            "audio_only"
        );
        assert_eq!(
            parse_student_media_mode(Some(r#"{"student_media_mode":"audio_video"}"#)),
            "audio_video"
        );

        assert_eq!(
            resolve_media_permissions("host", "listen_only", false),
            (true, None, true, true, true, true)
        );
        assert_eq!(
            resolve_media_permissions("observer", "audio_video", true),
            (false, None, false, false, false, false)
        );
        assert_eq!(
            resolve_media_permissions("observer", "audio_video", false),
            (false, None, false, false, false, true)
        );
        assert_eq!(
            resolve_media_permissions("student", "listen_only", false),
            (false, None, false, false, false, true)
        );
        assert_eq!(
            resolve_media_permissions("student", "audio_only", false),
            (
                true,
                Some(vec!["microphone".to_string()]),
                true,
                false,
                false,
                true
            )
        );
        assert_eq!(
            resolve_media_permissions("student", "audio_video", false),
            (
                true,
                Some(vec!["microphone".to_string(), "camera".to_string()]),
                true,
                true,
                false,
                true
            )
        );
    }
}
