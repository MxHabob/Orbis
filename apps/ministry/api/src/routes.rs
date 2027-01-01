use crate::auth::{AuthUser, MinistryRole, sign_jwt};
use crate::db::{MinistryDb, OfficeSettingsDto};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, patch, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use orbis_infra::repositories::ministry_offices_catalog::list_ministry_offices;
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub db: MinistryDb,
}

type ApiErr = (StatusCode, Json<serde_json::Value>);

fn err_resp(status: StatusCode, msg: impl Into<String>) -> ApiErr {
    (status, Json(serde_json::json!({ "error": msg.into() })))
}

pub fn build_router(db: MinistryDb) -> Router {
    let state = AppState { db };
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(health))
        .route("/api/v1/auth/status", get(auth_status))
        .route("/api/v1/auth/bootstrap", post(auth_bootstrap))
        .route("/api/v1/auth/login", post(auth_login))
        .route("/api/v1/auth/me", get(auth_me))
        .route("/api/v1/sync/receive", post(sync_receive))
        .route("/api/v1/sync/receive-upstream", post(sync_receive_upstream))
        .route("/api/v1/office/catalog", get(office_catalog))
        .route(
            "/api/v1/office/settings",
            get(get_office_settings).put(save_office_settings),
        )
        .route("/api/v1/offices", get(list_offices).post(register_office))
        .route("/api/v1/offices/:id/rotate-secret", post(rotate_office_secret))
        .route("/api/v1/schools", get(list_schools).post(register_school))
        .route("/api/v1/schools/:id", patch(update_school))
        .route("/api/v1/schools/:id/rotate-secret", post(rotate_school_secret))
        .route("/api/v1/batches", get(list_batches))
        .route("/api/v1/batches/:id", get(get_batch_details))
        .route("/api/v1/batches/:id/review", post(review_batch))
        .route("/api/v1/batches/:id/forward-upstream", post(forward_upstream))
        .route("/api/v1/batches/:id/export-upstream", get(export_upstream_bundle))
        .route("/api/v1/batches/import", post(import_bundle))
        .route("/api/v1/grades/search", get(search_grades))
        .route("/api/v1/users", get(list_users).post(create_user))
        .route("/api/v1/users/:id", patch(update_user))
        .route("/api/v1/audit", get(list_audit_logs))
        .route("/api/v1/license", get(get_license))
        .route("/api/v1/license/activate", post(activate_license))
        .route("/api/v1/system/backup", get(export_backup))
        .route("/api/v1/system/restore", post(restore_backup))
        .route("/api/v1/analytics/overview", get(analytics_overview))
        .layer(cors)
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok", "service": "orbis-ministry-api" }))
}

async fn auth_status(State(state): State<AppState>) -> Result<Json<serde_json::Value>, ApiErr> {
    let needs_bootstrap = state
        .db
        .needs_bootstrap()
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let settings = state
        .db
        .get_office_settings()
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(serde_json::json!({
        "needs_bootstrap": needs_bootstrap,
        "office_code": settings.office_code,
        "office_name_ar": settings.office_name_ar,
        "office_name": settings.office_name,
    })))
}

#[derive(Deserialize)]
struct BootstrapReq {
    username: String,
    email: Option<String>,
    password: String,
    full_name_ar: String,
    full_name_en: String,
}

#[derive(Serialize)]
struct AuthResponse {
    token: String,
    user: crate::db::MinistryUserDto,
}

async fn auth_bootstrap(
    State(state): State<AppState>,
    Json(req): Json<BootstrapReq>,
) -> Result<Json<AuthResponse>, ApiErr> {
    if req.username.trim().len() < 3 || req.password.len() < 6 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Username (>=3) and password (>=6) are required",
        ));
    }
    let user = state
        .db
        .bootstrap_director(
            &req.username,
            req.email.as_deref(),
            &req.password,
            &req.full_name_ar,
            &req.full_name_en,
        )
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    let token = sign_jwt(&user.id, &user.username, MinistryRole::OfficeDirector)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .record_audit(
            &user.id,
            &user.username,
            "auth.bootstrap",
            "user",
            &user.id,
            serde_json::json!({}),
        )
        .await;
    Ok(Json(AuthResponse { token, user }))
}

#[derive(Deserialize)]
struct LoginReq {
    username: String,
    password: String,
}

async fn auth_login(
    State(state): State<AppState>,
    Json(req): Json<LoginReq>,
) -> Result<Json<AuthResponse>, ApiErr> {
    let user = state
        .db
        .authenticate_user(&req.username, &req.password)
        .await
        .map_err(|e| err_resp(StatusCode::UNAUTHORIZED, e))?;
    let role = MinistryRole::from_str(&user.role).unwrap_or(MinistryRole::Auditor);
    let token = sign_jwt(&user.id, &user.username, role)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .record_audit(
            &user.id,
            &user.username,
            "auth.login",
            "user",
            &user.id,
            serde_json::json!({}),
        )
        .await;
    Ok(Json(AuthResponse { token, user }))
}

async fn auth_me(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<crate::db::MinistryUserDto>, ApiErr> {
    let dto = state
        .db
        .get_user_by_id(&user.user_id)
        .await
        .map_err(|e| err_resp(StatusCode::NOT_FOUND, e))?;
    Ok(Json(dto))
}

async fn sync_receive(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<crate::db::IncomingBatchDto>, ApiErr> {
    let school_code = headers
        .get("x-orbis-school-code")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| err_resp(StatusCode::BAD_REQUEST, "Missing X-Orbis-School-Code"))?;
    let timestamp = headers
        .get("x-orbis-timestamp")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| err_resp(StatusCode::BAD_REQUEST, "Missing X-Orbis-Timestamp"))?;
    let nonce = headers
        .get("x-orbis-nonce")
        .and_then(|v| v.to_str().ok())
        .unwrap_or(timestamp);
    let signature = headers
        .get("x-orbis-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| err_resp(StatusCode::UNAUTHORIZED, "Missing X-Orbis-Signature"))?;

    let batch = state
        .db
        .verify_hmac_and_ingest(school_code, timestamp, nonce, signature, &body)
        .await
        .map_err(|e| err_resp(StatusCode::UNAUTHORIZED, e))?;

    Ok(Json(batch))
}

async fn office_catalog(_user: AuthUser) -> Json<serde_json::Value> {
    let items = list_ministry_offices(None);
    Json(serde_json::to_value(items).unwrap_or_default())
}

async fn get_office_settings(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<OfficeSettingsDto>, ApiErr> {
    state
        .db
        .get_office_settings()
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn save_office_settings(
    State(state): State<AppState>,
    user: AuthUser,
    Json(dto): Json<OfficeSettingsDto>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    if !user.role.can_manage_settings() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    state
        .db
        .save_office_settings(&dto)
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "office.settings.update",
            "office",
            &dto.office_code,
            serde_json::json!({ "listen_port": dto.listen_port }),
        )
        .await;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct AnalyticsQuery {
    school_code: Option<String>,
    office_code: Option<String>,
    period_name: Option<String>,
    grade_level: Option<String>,
    subject_name: Option<String>,
}

async fn analytics_overview(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(q): Query<AnalyticsQuery>,
) -> Result<Json<crate::db::AnalyticsOverviewDto>, ApiErr> {
    state
        .db
        .get_analytics_overview(
            q.school_code.as_deref(),
            q.office_code.as_deref(),
            q.period_name.as_deref(),
            q.grade_level.as_deref(),
            q.subject_name.as_deref(),
        )
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn list_offices(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<Vec<crate::db::RegisteredOfficeDto>>, ApiErr> {
    state
        .db
        .list_offices()
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))
}

#[derive(Deserialize)]
struct RegisterOfficeReq {
    office_code: String,
    name_ar: String,
    name: Option<String>,
}

async fn register_office(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<RegisterOfficeReq>,
) -> Result<Json<crate::db::RegisteredOfficeDto>, ApiErr> {
    if !user.role.can_manage_schools() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let name = req.name.unwrap_or_else(|| req.name_ar.clone());
    let created = state
        .db
        .register_office(&req.office_code, &req.name_ar, &name)
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "office.register",
            "office",
            &created.office_code,
            serde_json::json!({ "name_ar": created.name_ar }),
        )
        .await;
    Ok(Json(created))
}

async fn rotate_office_secret(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    if !user.role.can_manage_schools() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let sync_secret = state
        .db
        .rotate_office_secret(&id)
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "office.rotate_secret",
            "office",
            &id,
            serde_json::json!({}),
        )
        .await;
    Ok(Json(serde_json::json!({ "sync_secret": sync_secret })))
}

async fn sync_receive_upstream(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<crate::db::IncomingBatchDto>, ApiErr> {
    let header_str = |k: &str| -> Result<String, ApiErr> {
        headers
            .get(k)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .ok_or_else(|| err_resp(StatusCode::BAD_REQUEST, format!("Missing header {k}")))
    };

    let office_code = header_str("x-orbis-office-code")?;
    let timestamp = header_str("x-orbis-timestamp")?;
    let nonce = header_str("x-orbis-nonce")?;
    let signature = header_str("x-orbis-signature")?;

    let batch = state
        .db
        .verify_upstream_hmac_and_ingest(&office_code, &timestamp, &nonce, &signature, &body)
        .await
        .map_err(|e| err_resp(StatusCode::UNAUTHORIZED, e))?;

    Ok(Json(batch))
}

async fn list_schools(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<Vec<crate::db::RegisteredSchoolDto>>, ApiErr> {
    state
        .db
        .list_schools()
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))
}

#[derive(Deserialize)]
struct RegisterSchoolReq {
    school_code: String,
    name_ar: String,
    name: Option<String>,
}

async fn register_school(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<RegisterSchoolReq>,
) -> Result<Json<crate::db::RegisteredSchoolDto>, ApiErr> {
    if !user.role.can_manage_schools() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let name_en = req.name.unwrap_or_else(|| req.name_ar.clone());
    let school = state
        .db
        .register_school(&req.school_code, &req.name_ar, &name_en)
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "school.register",
            "school",
            &school.school_code,
            serde_json::json!({ "name_ar": school.name_ar }),
        )
        .await;
    Ok(Json(school))
}

#[derive(Deserialize)]
struct UpdateSchoolReq {
    name_ar: String,
    name: Option<String>,
    status: Option<String>,
}

async fn update_school(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<UpdateSchoolReq>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    if !user.role.can_manage_schools() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let name_en = req.name.unwrap_or_else(|| req.name_ar.clone());
    let status = req.status.unwrap_or_else(|| "active".to_string());
    state
        .db
        .update_school(&id, &req.name_ar, &name_en, &status)
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "school.update",
            "school",
            &id,
            serde_json::json!({ "name_ar": req.name_ar, "status": status }),
        )
        .await;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn rotate_school_secret(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    if !user.role.can_manage_schools() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let new_secret = state
        .db
        .rotate_school_secret(&id)
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "school.secret.rotate",
            "school",
            &id,
            serde_json::json!({}),
        )
        .await;
    Ok(Json(serde_json::json!({ "sync_secret": new_secret })))
}

async fn list_batches(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<Vec<crate::db::IncomingBatchDto>>, ApiErr> {
    state
        .db
        .list_batches()
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn get_batch_details(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<crate::db::BatchDetailsDto>, ApiErr> {
    state
        .db
        .get_batch_details(&id)
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::NOT_FOUND, e))
}

#[derive(Deserialize)]
struct ReviewReq {
    status: String,
    notes: Option<String>,
}

async fn review_batch(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<ReviewReq>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    if !user.role.can_review_batches() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    state
        .db
        .review_batch(&id, &req.status, req.notes.clone(), &user.username)
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "batch.review",
            "batch",
            &id,
            serde_json::json!({ "status": req.status, "notes": req.notes }),
        )
        .await;
    if req.status == "approved" {
        let db_bg = state.db.clone();
        tokio::spawn(async move {
            process_outbox_once(&db_bg).await;
        });
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn forward_upstream(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    if !user.role.can_review_batches() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    state
        .db
        .queue_upstream_forward(&id)
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;

    let result = forward_batch_to_upstream(&state.db, &id).await;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "batch.forward_upstream",
            "batch",
            &id,
            serde_json::json!({ "ok": result.is_ok() }),
        )
        .await;

    match result {
        Ok(()) => Ok(Json(serde_json::json!({ "ok": true, "status": "synced" }))),
        Err(err) => {
            let _ = state.db.mark_outbox_failed(&id, &err, 0).await;
            Ok(Json(serde_json::json!({ "ok": false, "status": "queued", "error": err })))
        }
    }
}

async fn export_upstream_bundle(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    let bytes = state
        .db
        .export_upstream_bundle(&id)
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(serde_json::json!({
        "filename": format!("upstream-{id}.orbis-sync"),
        "zip_base64": STANDARD.encode(&bytes),
    })))
}

pub async fn forward_batch_to_upstream(db: &MinistryDb, batch_id: &str) -> Result<(), String> {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;

    let settings = db.get_office_settings().await?;
    let base_url = settings
        .upstream_url
        .as_deref()
        .map(|u| u.trim().trim_end_matches('/').to_string())
        .filter(|u| !u.is_empty())
        .ok_or_else(|| "Upstream server URL is not configured".to_string())?;
    let secret = settings
        .upstream_secret
        .as_deref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Upstream sync secret is not configured".to_string())?;

    let envelope = db.build_upstream_envelope(batch_id).await?;
    let raw_body = serde_json::to_vec(&envelope)
        .map_err(|e| format!("Failed serializing upstream envelope: {e}"))?;

    let ts = chrono::Utc::now().timestamp().to_string();
    let nonce = uuid::Uuid::new_v4().to_string();
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
        .map_err(|e| format!("HMAC init error: {e}"))?;
    mac.update(&raw_body);
    let sig_hex = hex::encode(mac.finalize().into_bytes());

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let res = client
        .post(format!("{base_url}/api/v1/sync/receive-upstream"))
        .header("content-type", "application/json")
        .header("x-orbis-office-code", &settings.office_code)
        .header("x-orbis-timestamp", &ts)
        .header("x-orbis-nonce", &nonce)
        .header("x-orbis-signature", &sig_hex)
        .body(raw_body)
        .send()
        .await
        .map_err(|e| format!("Upstream connection failed: {e}"))?;

    if !res.status().is_success() {
        let status = res.status();
        let text = res.text().await.unwrap_or_default();
        return Err(format!("Upstream HTTP {status}: {text}"));
    }

    db.mark_outbox_synced(batch_id).await?;
    Ok(())
}

pub async fn process_outbox_once(db: &MinistryDb) {
    if let Ok(due) = db.list_due_outbox_batch_ids().await {
        for (batch_id, attempts) in due {
            if let Err(err) = forward_batch_to_upstream(db, &batch_id).await {
                let _ = db.mark_outbox_failed(&batch_id, &err, attempts).await;
            }
        }
    }
}

pub fn spawn_outbox_worker(db: MinistryDb) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
        loop {
            interval.tick().await;
            process_outbox_once(&db).await;
        }
    });
}

#[derive(Deserialize)]
struct ImportBundleReq {
    zip_base64: String,
}

async fn import_bundle(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<ImportBundleReq>,
) -> Result<Json<crate::db::IncomingBatchDto>, ApiErr> {
    if !user.role.can_manage_schools() && !user.role.can_review_batches() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let bytes = STANDARD
        .decode(req.zip_base64.trim())
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, format!("Invalid base64: {e}")))?;
    let batch = state
        .db
        .ingest_offline_bundle(&bytes)
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "batch.import_offline",
            "batch",
            &batch.id,
            serde_json::json!({ "school_code": batch.school_code }),
        )
        .await;
    Ok(Json(batch))
}

#[derive(Deserialize)]
struct SearchParams {
    q: Option<String>,
}

async fn search_grades(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(params): Query<SearchParams>,
) -> Result<Json<Vec<crate::db::SyncedGradeRowDto>>, ApiErr> {
    state
        .db
        .search_grades(&params.q.unwrap_or_default())
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn list_users(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Vec<crate::db::MinistryUserDto>>, ApiErr> {
    if !user.role.can_manage_users() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    state
        .db
        .list_users()
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))
}

#[derive(Deserialize)]
struct CreateUserReq {
    username: String,
    email: Option<String>,
    password: String,
    full_name_ar: String,
    full_name_en: String,
    role: String,
}

async fn create_user(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateUserReq>,
) -> Result<Json<crate::db::MinistryUserDto>, ApiErr> {
    if !user.role.can_manage_users() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let role = MinistryRole::from_str(&req.role)
        .ok_or_else(|| err_resp(StatusCode::BAD_REQUEST, "Invalid role"))?;
    let created = state
        .db
        .create_user(
            &req.username,
            req.email.as_deref(),
            &req.password,
            &req.full_name_ar,
            &req.full_name_en,
            role,
        )
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "user.create",
            "user",
            &created.id,
            serde_json::json!({ "username": created.username, "role": created.role }),
        )
        .await;
    Ok(Json(created))
}

#[derive(Deserialize)]
struct UpdateUserReq {
    full_name_ar: Option<String>,
    full_name_en: Option<String>,
    role: String,
    is_active: bool,
}

async fn update_user(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<UpdateUserReq>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    if !user.role.can_manage_users() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let role = MinistryRole::from_str(&req.role)
        .ok_or_else(|| err_resp(StatusCode::BAD_REQUEST, "Invalid role"))?;
    state
        .db
        .update_user_status_and_role(
            &id,
            req.full_name_ar.as_deref(),
            req.full_name_en.as_deref(),
            role,
            req.is_active,
        )
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "user.update",
            "user",
            &id,
            serde_json::json!({ "role": req.role, "is_active": req.is_active }),
        )
        .await;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn list_audit_logs(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Vec<crate::db::AuditLogDto>>, ApiErr> {
    if !user.role.can_view_audit() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    state
        .db
        .list_audit_logs(150)
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn get_license(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<crate::db::LicenseStatusDto>, ApiErr> {
    state
        .db
        .get_license_status()
        .await
        .map(Json)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))
}

#[derive(Deserialize)]
struct ActivateLicenseReq {
    license_key: String,
}

async fn activate_license(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<ActivateLicenseReq>,
) -> Result<Json<crate::db::LicenseStatusDto>, ApiErr> {
    if !user.role.can_manage_settings() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let status = state
        .db
        .activate_license(&req.license_key)
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "license.activate",
            "license",
            &status.office_code,
            serde_json::json!({ "plan": status.plan, "max_schools": status.max_schools }),
        )
        .await;
    Ok(Json(status))
}

async fn export_backup(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<serde_json::Value>, ApiErr> {
    if !user.role.can_manage_settings() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let snapshot = state
        .db
        .export_backup()
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "system.backup.export",
            "system",
            "backup",
            serde_json::json!({}),
        )
        .await;
    Ok(Json(snapshot))
}

async fn restore_backup(
    State(state): State<AppState>,
    user: AuthUser,
    Json(snapshot): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiErr> {
    if !user.role.can_manage_settings() {
        return Err(err_resp(StatusCode::FORBIDDEN, "Forbidden"));
    }
    state
        .db
        .restore_backup(snapshot)
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    state
        .db
        .record_audit(
            &user.user_id,
            &user.username,
            "system.backup.restore",
            "system",
            "backup",
            serde_json::json!({}),
        )
        .await;
    Ok(Json(serde_json::json!({ "ok": true })))
}
