//! IAM routes — Authentication, users, roles, permissions.

use axum::{
    Extension, Json, Router,
    extract::State,
    http::HeaderMap,
    routing::{get, post},
};
use orbis_app::services::{SessionClientMetadata, SessionMetadataDto as ServiceSessionMetadataDto};
use orbis_domain::entities::session::ClientPlatform;
use orbis_infra::adapters::iam::role_administration::{
    protect_administrator, replace_organization_roles, require_role_administrator,
    validate_role_change,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::employee_routes::AccountProvisioningResultDto;
use super::extractors::{AuthContext, AuthenticatedSessionInfo};
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_domain::iam::permission::Permission;

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct LinkedDependentDto {
    pub student_id: Uuid,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub relationship: String,
    pub is_primary_contact: bool,
    pub is_emergency_contact: bool,
    pub is_fee_payer: bool,
    pub current_grade_level: Option<String>,
    pub current_section_name: Option<String>,
}

impl From<orbis_app::services::auth_service::LinkedDependentDto> for LinkedDependentDto {
    fn from(d: orbis_app::services::auth_service::LinkedDependentDto) -> Self {
        Self {
            student_id: d.student_id,
            full_name: d.full_name,
            full_name_ar: d.full_name_ar,
            relationship: d.relationship,
            is_primary_contact: d.is_primary_contact,
            is_emergency_contact: d.is_emergency_contact,
            is_fee_payer: d.is_fee_payer,
            current_grade_level: d.current_grade_level,
            current_section_name: d.current_section_name,
        }
    }
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct EffectiveContextDto {
    pub effective_role: String,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    pub active_period_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub dependents: Vec<LinkedDependentDto>,
    pub teaching_classes: Vec<TeachingClassDto>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct TeachingClassDto {
    pub section_id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub level: Option<String>,
}

impl From<orbis_app::services::auth_service::EffectiveContextDto> for EffectiveContextDto {
    fn from(c: orbis_app::services::auth_service::EffectiveContextDto) -> Self {
        Self {
            effective_role: c.effective_role,
            roles: c.roles,
            permissions: c.permissions,
            active_period_id: c.active_period_id,
            student_id: c.student_id,
            dependents: c.dependents.into_iter().map(Into::into).collect(),
            teaching_classes: c
                .teaching_classes
                .into_iter()
                .map(|class| TeachingClassDto {
                    section_id: class.section_id,
                    name: class.name,
                    name_ar: class.name_ar,
                    level: class.level,
                })
                .collect(),
        }
    }
}

// ── DTOs ────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct SessionMetadataDto {
    pub session_id: Uuid,
    pub platform: ClientPlatform,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub idle_expires_at: Option<chrono::DateTime<chrono::Utc>>,
    pub absolute_expires_at: chrono::DateTime<chrono::Utc>,
    pub idle_timeout_minutes: u32,
    pub warning_before_expiry_seconds: u32,
    pub server_time: chrono::DateTime<chrono::Utc>,
}

impl From<ServiceSessionMetadataDto> for SessionMetadataDto {
    fn from(s: ServiceSessionMetadataDto) -> Self {
        Self {
            session_id: s.session_id,
            platform: s.platform,
            expires_at: s.expires_at,
            idle_expires_at: s.idle_expires_at,
            absolute_expires_at: s.absolute_expires_at,
            idle_timeout_minutes: s.idle_timeout_minutes,
            warning_before_expiry_seconds: s.warning_before_expiry_seconds,
            server_time: s.server_time,
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub stay_signed_in: Option<bool>,
    #[serde(default)]
    pub client_platform: Option<ClientPlatform>,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub device_name: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct LoginResponse {
    pub token: Option<String>,
    pub refresh_token: Option<String>,
    pub user: UserDto,
    pub effective_context: Option<EffectiveContextDto>,
    pub mfa_required: bool,
    pub mfa_token: Option<String>,
    #[serde(default)]
    pub mfa_enrollment_required: bool,
    pub session: Option<SessionMetadataDto>,
}

#[derive(Deserialize, ToSchema)]
pub struct RefreshTokenRequest {
    pub refresh_token: String,
}

#[derive(Serialize, ToSchema)]
pub struct RefreshTokenResponse {
    pub token: String,
    pub refresh_token: String,
    pub session: SessionMetadataDto,
}

#[derive(Deserialize, ToSchema, Default)]
pub struct LogoutRequest {
    #[serde(default)]
    pub all_sessions: bool,
}

#[derive(Serialize, ToSchema)]
pub struct ActiveSessionDto {
    pub id: Uuid,
    pub platform: ClientPlatform,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
    pub device_browser: Option<String>,
    pub client_ip: Option<String>,
    pub is_current: bool,
    pub is_trusted: bool,
    pub is_mfa_verified: bool,
    pub last_active_at: Option<chrono::DateTime<chrono::Utc>>,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub absolute_expires_at: chrono::DateTime<chrono::Utc>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct RevokeSessionsResponse {
    pub revoked_count: u64,
}

#[derive(Deserialize, ToSchema)]
pub struct RegisterUserRequest {
    pub email: String,
    pub full_name: String,
    pub password: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct ProvisionUserRequest {
    pub person_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub guardian_id: Option<Uuid>,
    pub actor_type: Option<String>,
    pub full_name: Option<String>,
    pub full_name_ar: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub preferred_username: Option<String>,
    pub custom_password: Option<String>,
    pub roles: Vec<String>,
    #[serde(default)]
    pub group_ids: Vec<Uuid>,
    pub delivery_channel: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct UserDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub person_id: Uuid,
    pub email: Option<String>,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub avatar_url: Option<String>,
    pub status: String,
    pub is_email_verified: bool,
    pub is_phone_verified: bool,
    pub is_mfa_enabled: bool,
    #[serde(default)]
    pub roles: Vec<String>,
    pub phone: Option<String>,
    pub national_id: Option<String>,
    pub gender: Option<String>,
    pub birth_date: Option<String>,
    pub address: Option<String>,
    pub is_active: bool,
    #[serde(default)]
    pub failed_login_attempts: i32,
    pub locked_until: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<Uuid>,
    pub updated_by: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

pub fn user_to_dto(
    u: orbis_domain::entities::user::User,
    p: Option<&orbis_domain::entities::person::Person>,
    roles: Vec<String>,
) -> UserDto {
    let (full_name, full_name_ar, avatar_url, phone, national_id, gender, birth_date, address) =
        match p {
            Some(person) => (
                person.full_name(),
                person.full_name_ar(),
                person.avatar_url.clone(),
                person.phone.clone(),
                person.national_id.clone(),
                person.gender.clone(),
                person.birth_date.map(|d| d.to_string()),
                person.address.clone(),
            ),
            None => (String::new(), None, None, None, None, None, None, None),
        };
    let is_active = u.status == "active";
    let failed_login_attempts = u.failed_login_attempts;
    let locked_until = u.locked_until;
    UserDto {
        id: u.id,
        org_id: u.org_id,
        person_id: u.person_id,
        email: u.email,
        full_name,
        full_name_ar,
        avatar_url,
        status: u.status,
        is_email_verified: u.is_email_verified,
        is_phone_verified: u.is_phone_verified,
        is_mfa_enabled: u.is_mfa_enabled,
        roles,
        phone,
        national_id,
        gender,
        birth_date,
        address,
        is_active,
        failed_login_attempts,
        locked_until,
        created_by: u.created_by,
        updated_by: u.updated_by,
        created_at: u.created_at,
        updated_at: u.updated_at,
    }
}

#[derive(Serialize, ToSchema)]
pub struct SessionResponse {
    #[serde(default)]
    pub mfa_enrollment_required: bool,
    pub user: UserDto,
    pub org_id: Uuid,
    pub effective_context: EffectiveContextDto,
    pub session: Option<SessionMetadataDto>,
}

fn header_str(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn extract_client_metadata(
    headers: &HeaderMap,
    explicit_platform: Option<ClientPlatform>,
    device_id: Option<String>,
    device_name: Option<String>,
) -> SessionClientMetadata {
    let user_agent = header_str(headers, "user-agent");
    let platform_header = header_str(headers, "x-orbis-client");
    let platform = explicit_platform.unwrap_or_else(|| {
        ClientPlatform::from_header_or_ua(platform_header.as_deref(), user_agent.as_deref())
    });
    let client_ip = header_str(headers, "x-forwarded-for")
        .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
        .or_else(|| header_str(headers, "x-real-ip"));

    SessionClientMetadata {
        platform,
        device_id: device_id.or_else(|| header_str(headers, "x-orbis-device-id")),
        device_name: device_name.or_else(|| header_str(headers, "x-orbis-device-name")),
        device_os: header_str(headers, "x-orbis-device-os"),
        device_browser: header_str(headers, "x-orbis-device-browser"),
        client_ip,
        user_agent,
    }
}

fn canonicalize_resource(res: &str) -> String {
    match res {
        "OrgUnit" => "org_unit".to_string(),
        "FeeTemplate" => "fee_template".to_string(),
        "DiscountTemplate" => "discount_template".to_string(),
        "StudentFee" => "student_fee".to_string(),
        "JournalEntry" => "journal_entry".to_string(),
        "ExamSession" => "exam_session".to_string(),
        "ExamSchedule" => "exam_schedule".to_string(),
        "SeatingNumber" => "seating_number".to_string(),
        "SecretNumber" => "secret_number".to_string(),
        "AcademicAdvisor" => "academic_advisor".to_string(),
        "DepartmentHead" => "department_head".to_string(),
        other => other.to_lowercase(),
    }
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct RoleDto {
    pub id: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub is_system: bool,
    pub permissions: std::collections::HashMap<String, Vec<String>>,
}

#[derive(Deserialize, ToSchema)]
pub struct SaveRoleRequest {
    pub id: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub permissions: Option<std::collections::HashMap<String, Vec<String>>>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct PermissionRuleDto {
    pub id: Option<String>,
    pub role: String,
    pub document_type: String,
    pub level: Option<i32>,
    pub only_if_creator: Option<bool>,
    pub actions: Vec<String>,
}

// ── Handlers ────────────────────────────────────────────────────

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Login successful", body = LoginResponse),
        (status = 401, description = "Invalid credentials"),
        (status = 423, description = "Account temporarily locked")
    ),
    tag = "Auth"
)]
async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<ApiResponse<LoginResponse>>, ApiError> {
    let ctx = orbis_app::context::RequestContext {
        tenant_id: Uuid::default(),
        actor: orbis_domain::iam::actor::Actor::System,
        request_id: Uuid::new_v4().to_string(),
        source: orbis_app::context::ActionSource::Api,
        org_unit_path: None,
    };
    let client_meta = extract_client_metadata(
        &headers,
        payload.client_platform,
        payload.device_id,
        payload.device_name,
    );

    let res = state
        .auth_service
        .login_with_meta_opts(
            &ctx,
            &payload.email,
            &payload.password,
            &client_meta,
            payload.stay_signed_in.unwrap_or(true),
        )
        .await?;
    let roles = res
        .effective_context
        .as_ref()
        .map(|context| context.roles.clone())
        .unwrap_or_default();
    let user_dto = user_to_dto(res.user, res.person.as_ref(), roles);

    Ok(ApiResponse::ok(LoginResponse {
        token: res.token,
        refresh_token: res.refresh_token,
        user: user_dto,
        effective_context: res.effective_context.map(Into::into),
        mfa_required: res.mfa_required,
        mfa_token: res.mfa_token,
        mfa_enrollment_required: res.mfa_enrollment_required,
        session: res.session.map(Into::into),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/session",
    responses(
        (status = 200, description = "Current session info", body = SessionResponse),
        (status = 401, description = "Not authenticated")
    ),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn get_session(
    ctx: AuthContext,
    Extension(session_info): Extension<AuthenticatedSessionInfo>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<SessionResponse>>, ApiError> {
    let user_id = ctx
        .actor
        .id()
        .ok_or_else(|| ApiError::unauthorized("No user identity in token"))?;

    let user = state
        .auth_service
        .get_user(user_id)
        .await?
        .ok_or_else(|| ApiError::not_found("User not found"))?;

    let session_meta = if let Some(s) = state
        .session_repo
        .find_by_id(session_info.session_id)
        .await?
    {
        Some(
            state
                .auth_service
                .session_metadata_for(&user, &s)
                .await
                .into(),
        )
    } else {
        None
    };

    let person = state.person_repo.find_by_id(user.person_id).await?;
    let effective_context = state
        .auth_service
        .build_effective_context(&user, person.as_ref())
        .await?;
    let mfa_enrollment_required = !user.is_mfa_enabled
        && matches!(
            effective_context.effective_role.as_str(),
            "super_admin" | "org_admin" | "admin" | "principal"
        )
        && state
            .auth_service
            .resolve_security_settings(ctx.tenant_id)
            .await
            .require_mfa_for_admins;
    let roles = effective_context.roles.clone();
    let user_dto = user_to_dto(user, person.as_ref(), roles);

    Ok(ApiResponse::ok(SessionResponse {
        mfa_enrollment_required,
        org_id: ctx.tenant_id,
        user: user_dto,
        effective_context: effective_context.into(),
        session: session_meta,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/refresh",
    request_body = RefreshTokenRequest,
    responses(
        (status = 200, description = "Session refreshed and rotated", body = RefreshTokenResponse),
        (status = 401, description = "Refresh token expired, revoked, or reused")
    ),
    tag = "Auth"
)]
async fn refresh_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<RefreshTokenRequest>,
) -> Result<Json<ApiResponse<RefreshTokenResponse>>, ApiError> {
    let client_meta = extract_client_metadata(&headers, None, None, None);
    let res = state
        .auth_service
        .refresh_session(&payload.refresh_token, &client_meta)
        .await?;
    Ok(ApiResponse::ok(RefreshTokenResponse {
        token: res.token,
        refresh_token: res.refresh_token,
        session: res.session.into(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/heartbeat",
    responses(
        (status = 200, description = "Session activity extended", body = SessionMetadataDto),
        (status = 401, description = "Session expired or revoked")
    ),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn heartbeat_session(
    _ctx: AuthContext,
    Extension(session_info): Extension<AuthenticatedSessionInfo>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<SessionMetadataDto>>, ApiError> {
    let meta = state
        .auth_service
        .heartbeat(&session_info.raw_token)
        .await?;
    Ok(ApiResponse::ok(meta.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    request_body = Option<LogoutRequest>,
    responses(
        (status = 200, description = "Session invalidated", body = bool)
    ),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn logout_session(
    _ctx: AuthContext,
    Extension(session_info): Extension<AuthenticatedSessionInfo>,
    State(state): State<AppState>,
    payload: Option<Json<LogoutRequest>>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    let all_sessions = payload.is_some_and(|p| p.all_sessions);
    state
        .auth_service
        .logout_with_scope(&session_info.raw_token, all_sessions)
        .await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/sessions",
    responses(
        (status = 200, description = "Active sessions for current user", body = Vec<ActiveSessionDto>)
    ),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn list_sessions(
    ctx: AuthContext,
    Extension(session_info): Extension<AuthenticatedSessionInfo>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<ActiveSessionDto>>>, ApiError> {
    let user_id = ctx
        .actor
        .id()
        .ok_or_else(|| ApiError::unauthorized("Not authenticated"))?;
    let sessions = state
        .auth_service
        .list_sessions(user_id, Some(session_info.session_id))
        .await?;
    Ok(ApiResponse::ok(
        sessions
            .into_iter()
            .map(|s| ActiveSessionDto {
                id: s.id,
                platform: s.platform,
                device_name: s.device_name,
                device_os: s.device_os,
                device_browser: s.device_browser,
                client_ip: s.client_ip,
                is_current: s.is_current,
                is_trusted: s.is_trusted,
                is_mfa_verified: s.is_mfa_verified,
                last_active_at: s.last_active_at,
                expires_at: s.expires_at,
                absolute_expires_at: s.absolute_expires_at,
                created_at: s.created_at,
            })
            .collect(),
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/auth/sessions/{id}",
    params(("id" = Uuid, Path, description = "Session ID to revoke")),
    responses((status = 200, description = "Session revoked", body = bool)),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn revoke_session(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    let user_id = ctx
        .actor
        .id()
        .ok_or_else(|| ApiError::unauthorized("Not authenticated"))?;
    let revoked = state.auth_service.revoke_session_by_id(user_id, id).await?;
    Ok(ApiResponse::ok(revoked))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/sessions/revoke-others",
    responses((status = 200, description = "Other sessions revoked", body = RevokeSessionsResponse)),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn revoke_other_sessions(
    ctx: AuthContext,
    Extension(session_info): Extension<AuthenticatedSessionInfo>,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<RevokeSessionsResponse>>, ApiError> {
    let user_id = ctx
        .actor
        .id()
        .ok_or_else(|| ApiError::unauthorized("Not authenticated"))?;
    let revoked_count = state
        .auth_service
        .revoke_other_sessions(user_id, session_info.session_id)
        .await?;
    Ok(ApiResponse::ok(RevokeSessionsResponse { revoked_count }))
}

#[utoipa::path(
    post,
    path = "/api/v1/iam/users",
    request_body = RegisterUserRequest,
    responses(
        (status = 201, description = "User registered", body = UserDto),
        (status = 409, description = "Email already exists")
    ),
    security(("bearer" = [])),
    tag = "IAM"
)]
async fn register_user(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(payload): Json<RegisterUserRequest>,
) -> Result<Json<ApiResponse<UserDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx.0, Permission::UserWrite)
        .await?;
    let roles = payload.role.as_slice();
    let assigner = if roles.is_empty() {
        None
    } else {
        Some(
            validate_role_change(
                &state.db,
                state.permission_checker.as_ref(),
                &ctx,
                None,
                roles,
            )
            .await?,
        )
    };
    let user = state
        .auth_service
        .register_user(
            &ctx,
            payload.full_name,
            Some(payload.email),
            payload.password,
            payload.role.clone(),
            Some(ctx.tenant_id),
        )
        .await?;

    if let Some(actor) = assigner {
        replace_organization_roles(&state.db, ctx.tenant_id, user.id, actor, roles).await?;
    }

    let person = state.person_repo.find_by_id(user.person_id).await?;
    let roles = state
        .permission_checker
        .get_user_roles(user.id, user.org_id)
        .await
        .unwrap_or_default();

    Ok(ApiResponse::ok(user_to_dto(user, person.as_ref(), roles)))
}

#[utoipa::path(
    post,
    path = "/api/v1/iam/users/provision",
    request_body = ProvisionUserRequest,
    responses(
        (status = 200, description = "User account provisioned successfully", body = AccountProvisioningResultDto),
        (status = 400, description = "Validation error"),
        (status = 409, description = "User already exists")
    ),
    security(("bearer" = [])),
    tag = "IAM"
)]
async fn provision_user(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(payload): Json<ProvisionUserRequest>,
) -> Result<Json<ApiResponse<AccountProvisioningResultDto>>, ApiError> {
    use orbis_app::services::identity_provisioning_service::ProvisionAccountInput;
    use orbis_domain::entities::identity_provisioning::{ActorType, DeliveryChannel};

    state
        .permission_checker
        .check(&ctx.0, Permission::UserWrite)
        .await?;
    if !payload.roles.is_empty() {
        state
            .permission_checker
            .check(&ctx.0, Permission::UserRoleWrite)
            .await?;
    }

    // 1. Resolve Person ID & Actor Type
    let mut resolved_person_id = payload.person_id;
    let mut actor_type = payload
        .actor_type
        .as_deref()
        .map(ActorType::from)
        .unwrap_or(ActorType::Custom);

    if let Some(emp_id) = payload.employee_id {
        let emp = state
            .employee_repo
            .find_by_id(emp_id)
            .await?
            .ok_or_else(|| ApiError::not_found(format!("Employee {} not found", emp_id)))?;
        if emp.org_id != ctx.tenant_id {
            return Err(ApiError::forbidden(
                "Employee belongs to another organization",
            ));
        }
        resolved_person_id = Some(emp.person_id);
        actor_type = ActorType::Employee;
    } else if let Some(std_id) = payload.student_id {
        let std = state
            .student_repo
            .find_by_id(std_id)
            .await?
            .ok_or_else(|| ApiError::not_found(format!("Student {} not found", std_id)))?;
        if std.org_id != ctx.tenant_id {
            return Err(ApiError::forbidden(
                "Student belongs to another organization",
            ));
        }
        resolved_person_id = Some(std.person_id);
        actor_type = ActorType::Student;
    } else if let Some(g_id) = payload.guardian_id {
        resolved_person_id = Some(g_id);
        actor_type = ActorType::Guardian;
    }

    let person_id = if let Some(pid) = resolved_person_id {
        pid
    } else {
        // Create new person
        let full_name = payload
            .full_name
            .clone()
            .unwrap_or_else(|| "User".to_string());
        let parts: Vec<&str> = full_name.split_whitespace().collect();
        let first_name = parts.first().copied().unwrap_or("User").to_string();
        let last_name = if parts.len() > 1 {
            parts[1..].join(" ")
        } else {
            String::new()
        };

        let new_person = orbis_domain::entities::person::Person {
            id: Uuid::new_v4(),
            org_id: Some(ctx.tenant_id),
            first_name,
            middle_name: None,
            last_name,
            first_name_ar: payload.full_name_ar.clone(),
            middle_name_ar: None,
            last_name_ar: None,
            display_name: payload.full_name.clone(),
            national_id: None,
            passport_number: None,
            birth_date: None,
            place_of_birth: None,
            gender: None,
            nationality: None,
            blood_type: None,
            marital_status: None,
            medical_notes: None,
            special_needs_notes: None,
            email: payload.email.clone(),
            phone: payload.phone.clone(),
            address: None,
            avatar_url: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        state.person_repo.save(&new_person).await?;
        new_person.id
    };

    let delivery_channel = match payload.delivery_channel.as_deref() {
        Some("email") => Some(DeliveryChannel::Email),
        Some("sms") => Some(DeliveryChannel::Sms),
        Some("whatsapp") => Some(DeliveryChannel::WhatsApp),
        _ => Some(DeliveryChannel::Manual),
    };

    let input = ProvisionAccountInput {
        person_id,
        actor_type,
        preferred_username: payload.preferred_username,
        email: payload.email,
        phone: payload.phone,
        roles: payload.roles,
        group_ids: payload.group_ids,
        delivery_channel,
        custom_password: payload.custom_password,
    };

    let result = state
        .identity_provisioning_service
        .provision_account(&ctx, ctx.tenant_id, input)
        .await?;

    // If employee_id was provided, update employee.user_id
    if let Some(emp_id) = payload.employee_id {
        if let Ok(Some(mut emp)) = state.employee_repo.find_by_id(emp_id).await {
            emp.user_id = Some(result.user_id);
            emp.updated_at = chrono::Utc::now();
            let _ = state.employee_repo.save(&emp).await;
        }
    }

    // If student_id was provided, update student.user_id
    if let Some(std_id) = payload.student_id {
        if let Ok(Some(mut std)) = state.student_repo.find_by_id(std_id).await {
            std.user_id = Some(result.user_id);
            std.updated_at = chrono::Utc::now();
            let _ = state.student_repo.save(&std).await;
        }
    }

    Ok(ApiResponse::ok(AccountProvisioningResultDto::from(result)))
}

#[utoipa::path(
    get,
    path = "/api/v1/iam/users",
    responses(
        (status = 200, description = "List of users", body = Vec<UserDto>)
    ),
    security(("bearer" = [])),
    tag = "IAM"
)]
async fn list_users(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<UserDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx.0, Permission::UserRead)
        .await?;
    let users = state.user_repo.find_by_org(ctx.tenant_id).await?;
    let mut dtos = Vec::new();
    for u in users {
        let p = state
            .person_repo
            .find_by_id(u.person_id)
            .await
            .unwrap_or(None);
        let roles = state
            .permission_checker
            .get_user_roles(u.id, u.org_id)
            .await
            .unwrap_or_default();
        dtos.push(user_to_dto(u, p.as_ref(), roles));
    }
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(
    get,
    path = "/api/v1/iam/users/{id}",
    params(("id" = Uuid, Path, description = "User ID")),
    responses(
        (status = 200, description = "User details", body = UserDto),
        (status = 404, description = "User not found")
    ),
    security(("bearer" = [])),
    tag = "IAM"
)]
async fn get_user(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<UserDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx.0, Permission::UserRead)
        .await?;
    let user = state
        .user_repo
        .find_by_id(id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("User {} not found", id)))?;

    // Tenant isolation
    if user.org_id != ctx.tenant_id && !ctx.actor.is_system() {
        return Err(ApiError::forbidden("Access denied to this user"));
    }

    let person = state.person_repo.find_by_id(user.person_id).await?;
    let roles = state
        .permission_checker
        .get_user_roles(user.id, user.org_id)
        .await
        .unwrap_or_default();
    Ok(ApiResponse::ok(user_to_dto(user, person.as_ref(), roles)))
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateUserRequest {
    pub full_name: Option<String>,
    pub full_name_ar: Option<String>,
    pub phone: Option<String>,
    pub national_id: Option<String>,
    pub gender: Option<String>,
    pub birth_date: Option<String>,
    pub address: Option<String>,
    pub avatar_url: Option<String>,
    pub is_active: Option<bool>,
    pub status: Option<String>,
    pub roles: Option<Vec<String>>,
}

#[utoipa::path(
    put,
    path = "/api/v1/iam/users/{id}",
    params(("id" = Uuid, Path, description = "User ID")),
    request_body = UpdateUserRequest,
    responses(
        (status = 200, description = "User updated successfully", body = UserDto),
        (status = 404, description = "User not found")
    ),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn update_user(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
    Json(p): Json<UpdateUserRequest>,
) -> Result<Json<ApiResponse<UserDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx.0, Permission::UserWrite)
        .await?;
    let mut user = state
        .user_repo
        .find_by_id(id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("User {} not found", id)))?;

    if user.org_id != ctx.tenant_id {
        return Err(ApiError::not_found("User not found"));
    }
    let actor = ctx
        .actor
        .id()
        .ok_or_else(|| ApiError::forbidden("User identity is required"))?;
    protect_administrator(state.permission_checker.as_ref(), &ctx, actor, id).await?;
    let roles = if let Some(roles) = p.roles.as_deref() {
        let assigner = validate_role_change(
            &state.db,
            state.permission_checker.as_ref(),
            &ctx,
            Some(id),
            roles,
        )
        .await?;
        Some((assigner, roles))
    } else {
        None
    };

    if let Some(ref name) = p.full_name {
        state
            .auth_service
            .update_user(&ctx, id, Some(name.clone()))
            .await?;
    }

    if let Some(is_active) = p.is_active {
        user.status = if is_active {
            "active".to_string()
        } else {
            "inactive".to_string()
        };
        user.updated_at = chrono::Utc::now();
        state.user_repo.save(&user).await?;
        if !is_active {
            let _ = state
                .auth_service
                .revoke_all_user_sessions(id, "admin_deactivated")
                .await;
        }
    } else if let Some(status) = p.status {
        let active = status.eq_ignore_ascii_case("active");
        user.status = status;
        user.updated_at = chrono::Utc::now();
        state.user_repo.save(&user).await?;
        if !active {
            let _ = state
                .auth_service
                .revoke_all_user_sessions(id, "admin_status_changed")
                .await;
        }
    }

    // Person updates
    if let Ok(Some(mut person)) = state.person_repo.find_by_id(user.person_id).await {
        let mut changed = false;
        if let Some(phone) = p.phone {
            person.phone = if phone.is_empty() { None } else { Some(phone) };
            changed = true;
        }
        if let Some(name_ar) = p.full_name_ar {
            let trimmed = name_ar.trim();
            if trimmed.is_empty() {
                person.first_name_ar = None;
                person.middle_name_ar = None;
                person.last_name_ar = None;
            } else {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                person.first_name_ar = parts.first().map(|s| (*s).to_string());
                person.middle_name_ar = None;
                person.last_name_ar = if parts.len() > 1 {
                    Some(parts[1..].join(" "))
                } else {
                    None
                };
            }
            changed = true;
        }
        if let Some(nid) = p.national_id {
            person.national_id = if nid.is_empty() { None } else { Some(nid) };
            changed = true;
        }
        if let Some(g) = p.gender {
            person.gender = if g.is_empty() { None } else { Some(g) };
            changed = true;
        }
        if let Some(addr) = p.address {
            person.address = if addr.is_empty() { None } else { Some(addr) };
            changed = true;
        }
        if let Some(avatar_url) = p.avatar_url {
            person.avatar_url = if avatar_url.is_empty() {
                None
            } else {
                Some(avatar_url)
            };
            changed = true;
        }
        if let Some(dob_str) = p.birth_date {
            if let Ok(d) = chrono::NaiveDate::parse_from_str(&dob_str, "%Y-%m-%d") {
                person.birth_date = Some(d);
                changed = true;
            }
        }
        if changed {
            person.updated_at = chrono::Utc::now();
            let _ = state.person_repo.save(&person).await;
        }
    }

    if let Some((assigner, roles)) = roles {
        replace_organization_roles(&state.db, ctx.tenant_id, id, assigner, roles).await?;
    }

    let person = state.person_repo.find_by_id(user.person_id).await?;
    let roles = state
        .permission_checker
        .get_user_roles(user.id, user.org_id)
        .await
        .unwrap_or_default();
    Ok(ApiResponse::ok(user_to_dto(user, person.as_ref(), roles)))
}

pub async fn delete_user(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    state
        .permission_checker
        .check(&ctx.0, Permission::UserWrite)
        .await?;
    let mut user = state
        .user_repo
        .find_by_id(id)
        .await?
        .filter(|u| u.org_id == ctx.tenant_id && !u.is_deleted)
        .ok_or_else(|| ApiError::not_found(format!("User {} not found", id)))?;
    let actor = ctx
        .actor
        .id()
        .ok_or_else(|| ApiError::forbidden("User identity is required"))?;
    if actor == id {
        return Err(ApiError::bad_request("Cannot delete your own account"));
    }
    protect_administrator(state.permission_checker.as_ref(), &ctx, actor, id).await?;

    user.is_deleted = true;
    user.status = "inactive".to_string();
    user.updated_at = chrono::Utc::now();
    user.updated_by = Some(actor);
    state.user_repo.save(&user).await?;
    let _ = state
        .auth_service
        .revoke_all_user_sessions(id, "user_deleted")
        .await;

    Ok(ApiResponse::ok_with_id((), ctx.request_id.clone()))
}

#[utoipa::path(
    post,
    path = "/api/v1/iam/users/{id}/reset-password",
    params(("id" = Uuid, Path, description = "User ID")),
    responses(
        (status = 200, description = "Password reset successfully", body = AccountProvisioningResultDto),
        (status = 404, description = "User not found")
    ),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn reset_user_password(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<AccountProvisioningResultDto>>, ApiError> {
    use orbis_domain::entities::identity_provisioning::DeliveryChannel;

    let target = state
        .user_repo
        .find_by_id(id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("User {} not found", id)))?;
    if target.org_id != ctx.tenant_id {
        return Err(ApiError::forbidden("User belongs to another organization"));
    }

    let actor = ctx
        .actor
        .id()
        .ok_or_else(|| ApiError::forbidden("User identity is required"))?;
    protect_administrator(state.permission_checker.as_ref(), &ctx, actor, id).await?;
    let res = state
        .identity_provisioning_service
        .reset_password(&ctx, id, Some(DeliveryChannel::Manual))
        .await?;
    let _ = state
        .auth_service
        .revoke_all_user_sessions(id, "password_reset")
        .await;

    Ok(ApiResponse::ok(AccountProvisioningResultDto::from(res)))
}

#[utoipa::path(
    post,
    path = "/api/v1/iam/users/{id}/unlock",
    params(("id" = Uuid, Path, description = "User ID")),
    responses((status = 200, description = "User account unlocked", body = UserDto)),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn unlock_user(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<UserDto>>, ApiError> {
    let user = state.auth_service.unlock_user_account(&ctx, id).await?;
    let person = state.person_repo.find_by_id(user.person_id).await?;
    let roles = state
        .permission_checker
        .get_user_roles(user.id, user.org_id)
        .await
        .unwrap_or_default();
    Ok(ApiResponse::ok(user_to_dto(user, person.as_ref(), roles)))
}

#[utoipa::path(
    post,
    path = "/api/v1/iam/users/{id}/revoke-sessions",
    params(("id" = Uuid, Path, description = "User ID")),
    responses((status = 200, description = "All user sessions revoked", body = RevokeSessionsResponse)),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn revoke_user_sessions(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<RevokeSessionsResponse>>, ApiError> {
    state
        .permission_checker
        .check(&ctx.0, Permission::UserWrite)
        .await?;
    let target = state
        .user_repo
        .find_by_id(id)
        .await?
        .filter(|u| u.org_id == ctx.tenant_id && !u.is_deleted)
        .ok_or_else(|| ApiError::not_found(format!("User {} not found", id)))?;
    let revoked_count = state
        .auth_service
        .revoke_all_user_sessions(target.id, "admin_revoked")
        .await?;
    Ok(ApiResponse::ok(RevokeSessionsResponse { revoked_count }))
}

#[utoipa::path(
    get,
    path = "/api/v1/iam/users/{id}/sessions",
    params(("id" = Uuid, Path, description = "User ID")),
    responses((status = 200, description = "Active sessions for target user", body = Vec<ActiveSessionDto>)),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn list_user_sessions(
    ctx: AuthContext,
    Extension(session_info): Extension<AuthenticatedSessionInfo>,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<ActiveSessionDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx.0, Permission::UserRead)
        .await?;
    let target = state
        .user_repo
        .find_by_id(id)
        .await?
        .filter(|u| u.org_id == ctx.tenant_id && !u.is_deleted)
        .ok_or_else(|| ApiError::not_found(format!("User {} not found", id)))?;
    let sessions = state
        .auth_service
        .list_sessions(target.id, Some(session_info.session_id))
        .await?;
    Ok(ApiResponse::ok(
        sessions
            .into_iter()
            .map(|s| ActiveSessionDto {
                id: s.id,
                platform: s.platform,
                device_name: s.device_name,
                device_os: s.device_os,
                device_browser: s.device_browser,
                client_ip: s.client_ip,
                is_current: s.is_current,
                is_trusted: s.is_trusted,
                is_mfa_verified: s.is_mfa_verified,
                last_active_at: s.last_active_at,
                expires_at: s.expires_at,
                absolute_expires_at: s.absolute_expires_at,
                created_at: s.created_at,
            })
            .collect(),
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/iam/users/{id}/sessions/{session_id}",
    params(
        ("id" = Uuid, Path, description = "User ID"),
        ("session_id" = Uuid, Path, description = "Session ID")
    ),
    responses((status = 200, description = "User session revoked", body = bool)),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn revoke_user_session(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path((id, session_id)): axum::extract::Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .permission_checker
        .check(&ctx.0, Permission::UserWrite)
        .await?;
    let target = state
        .user_repo
        .find_by_id(id)
        .await?
        .filter(|u| u.org_id == ctx.tenant_id && !u.is_deleted)
        .ok_or_else(|| ApiError::not_found(format!("User {} not found", id)))?;
    let revoked = state
        .auth_service
        .revoke_session_by_id(target.id, session_id)
        .await?;
    Ok(ApiResponse::ok(revoked))
}

#[utoipa::path(
    get,
    path = "/api/v1/iam/roles",
    responses((status = 200, description = "List of roles", body = Vec<RoleDto>)),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn list_roles(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<RoleDto>>>, ApiError> {
    use orbis_infra::models::{role, role_permission};
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

    let permissions = role_permission::Entity::find()
        .filter(role_permission::Column::OrgId.eq(ctx.tenant_id))
        .all(&state.db)
        .await
        .unwrap_or_default();

    let mut perm_map: std::collections::HashMap<
        String,
        std::collections::HashMap<String, Vec<String>>,
    > = std::collections::HashMap::new();
    for p in permissions {
        let role_perms = perm_map.entry(p.role_id.clone()).or_default();
        let res_key = canonicalize_resource(&p.resource);
        let acts = role_perms.entry(res_key).or_default();
        if !acts.contains(&p.action) {
            acts.push(p.action);
        }
    }

    let mut result_roles = Vec::new();
    if let Ok(db_roles) = role::Entity::find()
        .filter(role::Column::OrgId.eq(ctx.tenant_id))
        .all(&state.db)
        .await
    {
        for r in db_roles {
            let role_perms = perm_map.remove(&r.id).unwrap_or_default();
            result_roles.push(RoleDto {
                id: r.id,
                name: r.name,
                name_ar: r.name_ar,
                is_system: r.is_system,
                permissions: role_perms,
            });
        }
    }

    Ok(ApiResponse::ok(result_roles))
}

#[utoipa::path(
    post,
    path = "/api/v1/iam/roles",
    request_body = SaveRoleRequest,
    responses((status = 200, description = "Role saved", body = RoleDto)),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn save_role(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(request): Json<SaveRoleRequest>,
) -> Result<Json<ApiResponse<RoleDto>>, ApiError> {
    use orbis_infra::models::{role, role_permission};
    use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};

    require_role_administrator(state.permission_checker.as_ref(), &ctx).await?;

    let role_id = request.id.clone();
    let now = chrono::Utc::now();

    let existing = role::Entity::find()
        .filter(role::Column::OrgId.eq(ctx.tenant_id))
        .filter(role::Column::Id.eq(&role_id))
        .one(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let is_system = existing.as_ref().map(|e| e.is_system).unwrap_or(false);

    if is_system {
        return Err(ApiError::bad_request("Cannot modify system roles"));
    }

    if let Some(existing_model) = existing {
        let mut active: role::ActiveModel = existing_model.into();
        active.name = Set(request.name.clone());
        active.name_ar = Set(request.name_ar.clone());
        active.updated_at = Set(now);
        let _ = active
            .update(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
    } else {
        let active_role = role::ActiveModel {
            id: Set(role_id.clone()),
            org_id: Set(ctx.tenant_id),
            name: Set(request.name.clone()),
            name_ar: Set(request.name_ar.clone()),
            is_system: Set(false),
            created_at: Set(now),
            updated_at: Set(now),
        };
        let _ = active_role
            .insert(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }

    if let Some(perms) = request.permissions.clone() {
        let _ = role_permission::Entity::delete_many()
            .filter(role_permission::Column::OrgId.eq(ctx.tenant_id))
            .filter(role_permission::Column::RoleId.eq(&role_id))
            .exec(&state.db)
            .await;

        for (resource, actions) in &perms {
            for action in actions {
                let p_model = role_permission::ActiveModel {
                    id: Set(Uuid::new_v4()),
                    role_id: Set(role_id.clone()),
                    org_id: Set(ctx.tenant_id),
                    resource: Set(resource.clone()),
                    action: Set(action.clone()),
                    condition: Set(None),
                    created_at: Set(now),
                };
                let _ = p_model.insert(&state.db).await;
            }
        }
    }

    Ok(ApiResponse::ok(RoleDto {
        id: role_id,
        name: request.name,
        name_ar: request.name_ar,
        is_system,
        permissions: request.permissions.unwrap_or_default(),
    }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/iam/roles/{id}",
    responses((status = 200, description = "Role deleted", body = bool)),
    params(("id" = String, Path, description = "Role identifier")),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn delete_role(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    use orbis_infra::models::{role, role_permission, user_role_assignment};
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

    require_role_administrator(state.permission_checker.as_ref(), &ctx).await?;

    // Prevent deletion of system roles
    if let Ok(Some(r)) = role::Entity::find()
        .filter(role::Column::OrgId.eq(ctx.tenant_id))
        .filter(role::Column::Id.eq(&id))
        .one(&state.db)
        .await
    {
        if r.is_system {
            return Err(ApiError::bad_request("Cannot delete system roles"));
        }
    }

    let _ = user_role_assignment::Entity::delete_many()
        .filter(user_role_assignment::Column::OrgId.eq(ctx.tenant_id))
        .filter(user_role_assignment::Column::RoleId.eq(&id))
        .exec(&state.db)
        .await;

    let _ = role_permission::Entity::delete_many()
        .filter(role_permission::Column::OrgId.eq(ctx.tenant_id))
        .filter(role_permission::Column::RoleId.eq(&id))
        .exec(&state.db)
        .await;

    let _ = role::Entity::delete_many()
        .filter(role::Column::OrgId.eq(ctx.tenant_id))
        .filter(role::Column::Id.eq(&id))
        .exec(&state.db)
        .await;

    Ok(ApiResponse::ok(true))
}

#[utoipa::path(
    get,
    path = "/api/v1/iam/permissions",
    responses((status = 200, description = "List of permissions rules", body = Vec<PermissionRuleDto>)),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn list_permissions(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<PermissionRuleDto>>>, ApiError> {
    use orbis_infra::models::role_permission;
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

    let permissions = role_permission::Entity::find()
        .filter(role_permission::Column::OrgId.eq(ctx.tenant_id))
        .all(&state.db)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let mut grouped: std::collections::HashMap<(String, String), Vec<String>> =
        std::collections::HashMap::new();
    for p in permissions {
        grouped
            .entry((p.role_id, p.resource))
            .or_default()
            .push(p.action);
    }

    let result = grouped
        .into_iter()
        .map(|((role, document_type), actions)| PermissionRuleDto {
            id: None,
            role,
            document_type,
            level: Some(10),
            only_if_creator: Some(false),
            actions,
        })
        .collect();

    Ok(ApiResponse::ok(result))
}

#[utoipa::path(
    post,
    path = "/api/v1/iam/permissions",
    request_body = Vec<PermissionRuleDto>,
    responses((status = 200, description = "Permissions saved", body = bool)),
    security(("bearer" = [])),
    tag = "IAM"
)]
pub async fn save_permissions(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(request): Json<Vec<PermissionRuleDto>>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    use orbis_infra::models::{role, role_permission};
    use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};

    require_role_administrator(state.permission_checker.as_ref(), &ctx).await?;

    let now = chrono::Utc::now();
    for rule in request {
        let tenant_role = role::Entity::find()
            .filter(role::Column::OrgId.eq(ctx.tenant_id))
            .filter(role::Column::Id.eq(&rule.role))
            .one(&state.db)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
        if tenant_role
            .as_ref()
            .map(|item| item.is_system)
            .unwrap_or(true)
        {
            return Err(ApiError::bad_request(
                "Permissions can only be assigned to editable tenant roles",
            ));
        }
        let _ = role_permission::Entity::delete_many()
            .filter(role_permission::Column::OrgId.eq(ctx.tenant_id))
            .filter(role_permission::Column::RoleId.eq(&rule.role))
            .filter(role_permission::Column::Resource.eq(&rule.document_type))
            .exec(&state.db)
            .await;

        for action in rule.actions {
            let p_model = role_permission::ActiveModel {
                id: Set(Uuid::new_v4()),
                role_id: Set(rule.role.clone()),
                org_id: Set(ctx.tenant_id),
                resource: Set(rule.document_type.clone()),
                action: Set(action),
                condition: Set(None),
                created_at: Set(now),
            };
            let _ = p_model.insert(&state.db).await;
        }
    }

    Ok(ApiResponse::ok(true))
}

// ── MFA & Identity DTOs ─────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct MfaEnrollRequest {
    pub factor_name: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct MfaEnrollResponse {
    pub factor_id: Uuid,
    pub secret: String,
    pub qr_code_uri: String,
}

#[derive(Deserialize, ToSchema)]
pub struct MfaVerifyEnrollmentRequest {
    pub factor_id: Uuid,
    pub code: String,
}

#[derive(Deserialize, ToSchema)]
pub struct MfaChallengeRequest {
    pub mfa_token: String,
    pub code: String,
    pub device_id: Option<String>,
    pub remember_device: Option<bool>,
    #[serde(default)]
    pub client_platform: Option<ClientPlatform>,
    #[serde(default)]
    pub device_name: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct GoogleAuthRequest {
    pub id_token: String,
    #[serde(default)]
    pub client_platform: Option<ClientPlatform>,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub device_name: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct ExternalIdentityAuthRequest {
    #[serde(default)]
    pub id_token: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub redirect_uri: Option<String>,
    #[serde(default)]
    pub code_verifier: Option<String>,
    #[serde(default)]
    pub org_id: Option<Uuid>,
    #[serde(default)]
    pub stay_signed_in: Option<bool>,
    #[serde(default)]
    pub client_platform: Option<ClientPlatform>,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub device_name: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct AuthorizeIdentityRequest {
    pub redirect_uri: String,
    pub state: String,
    #[serde(default)]
    pub code_challenge: Option<String>,
    #[serde(default)]
    pub nonce: Option<String>,
    #[serde(default)]
    pub org_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct AuthorizeIdentityResponse {
    pub authorization_url: String,
}

#[derive(Serialize, ToSchema)]
pub struct PublicIdentityProviderDto {
    pub id: String,
    pub app_id: String,
    pub name: String,
    pub protocol: String,
    pub enabled: bool,
    pub supports_pkce: bool,
    pub display_name: Option<String>,
}

#[derive(Deserialize, ToSchema, utoipa::IntoParams)]
pub struct PublicProvidersQuery {
    #[serde(default)]
    pub org_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct UserDeviceDto {
    pub id: Uuid,
    pub device_id: String,
    pub device_name: String,
    pub device_type: String,
    pub os: Option<String>,
    pub browser: Option<String>,
    pub is_trusted: bool,
    pub last_active_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct UserIdentityDto {
    pub id: Uuid,
    pub provider: String,
    pub provider_user_id: String,
    pub email: Option<String>,
    pub connected_at: chrono::DateTime<chrono::Utc>,
}

// ── MFA & Identity Handlers ─────────────────────────────────────

#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/enroll",
    request_body = MfaEnrollRequest,
    responses((status = 200, description = "MFA Enrollment initiated", body = MfaEnrollResponse)),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn mfa_enroll(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(payload): Json<MfaEnrollRequest>,
) -> Result<Json<ApiResponse<MfaEnrollResponse>>, ApiError> {
    let res = state
        .auth_service
        .enroll_totp(&ctx, payload.factor_name)
        .await?;
    Ok(ApiResponse::ok(MfaEnrollResponse {
        factor_id: res.factor_id,
        secret: res.secret,
        qr_code_uri: res.qr_code_uri,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/verify-enrollment",
    request_body = MfaVerifyEnrollmentRequest,
    responses((status = 200, description = "MFA Factor verified and activated", body = Vec<String>)),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn mfa_verify_enrollment(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(payload): Json<MfaVerifyEnrollmentRequest>,
) -> Result<Json<ApiResponse<Vec<String>>>, ApiError> {
    let recovery_codes = state
        .auth_service
        .verify_totp_enrollment(&ctx, payload.factor_id, &payload.code)
        .await?;
    Ok(ApiResponse::ok(recovery_codes))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/challenge",
    request_body = MfaChallengeRequest,
    responses((status = 200, description = "MFA Challenge resolved and session issued", body = LoginResponse)),
    tag = "Auth"
)]
async fn mfa_challenge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<MfaChallengeRequest>,
) -> Result<Json<ApiResponse<LoginResponse>>, ApiError> {
    let client_meta = extract_client_metadata(
        &headers,
        payload.client_platform,
        payload.device_id,
        payload.device_name,
    );
    let res = state
        .auth_service
        .verify_mfa_challenge_with_meta(
            &payload.mfa_token,
            &payload.code,
            payload.remember_device.unwrap_or(false),
            &client_meta,
        )
        .await?;

    let user = state
        .user_repo
        .find_by_id(res.user_id)
        .await?
        .ok_or_else(|| ApiError::not_found("User not found"))?;
    let person = state.person_repo.find_by_id(user.person_id).await?;
    let effective_context = state
        .auth_service
        .build_effective_context(&user, person.as_ref())
        .await?;
    let roles = effective_context.roles.clone();

    Ok(ApiResponse::ok(LoginResponse {
        token: Some(res.token),
        refresh_token: Some(res.refresh_token),
        user: user_to_dto(user, person.as_ref(), roles),
        effective_context: Some(effective_context.into()),
        mfa_required: false,
        mfa_token: None,
        mfa_enrollment_required: false,
        session: Some(res.session.into()),
    }))
}

fn identity_assertion_from_request(
    payload: &ExternalIdentityAuthRequest,
) -> Result<orbis_app::ports::security::IdentityAssertion, ApiError> {
    if let Some(code) = payload
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let redirect_uri = payload
            .redirect_uri
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ApiError::bad_request("redirect_uri is required when exchanging an OAuth code")
            })?;
        return Ok(
            orbis_app::ports::security::IdentityAssertion::AuthorizationCode {
                code: code.to_string(),
                redirect_uri: redirect_uri.to_string(),
                code_verifier: payload.code_verifier.clone(),
            },
        );
    }
    if let Some(token) = payload
        .id_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(orbis_app::ports::security::IdentityAssertion::IdToken(
            token.to_string(),
        ));
    }
    Err(ApiError::bad_request(
        "Either id_token or authorization code must be provided",
    ))
}

async fn finish_external_login(
    state: &AppState,
    res: orbis_app::services::auth_service::GoogleLoginResult,
) -> Result<Json<ApiResponse<LoginResponse>>, ApiError> {
    let user = state
        .user_repo
        .find_by_id(res.user_id)
        .await?
        .ok_or_else(|| ApiError::not_found("User not found"))?;
    let person = state.person_repo.find_by_id(user.person_id).await?;
    let effective_context = state
        .auth_service
        .build_effective_context(&user, person.as_ref())
        .await?;
    let roles = effective_context.roles.clone();

    Ok(ApiResponse::ok(LoginResponse {
        token: res.token,
        refresh_token: res.refresh_token,
        user: user_to_dto(user, person.as_ref(), roles),
        effective_context: Some(effective_context.into()),
        mfa_required: res.mfa_required,
        mfa_token: res.mfa_token,
        mfa_enrollment_required: res.mfa_enrollment_required,
        session: res.session.map(Into::into),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/identities/providers",
    params(PublicProvidersQuery),
    responses((status = 200, description = "Enabled SSO providers for the organization", body = Vec<PublicIdentityProviderDto>)),
    tag = "Auth"
)]
async fn list_public_identity_providers(
    State(state): State<AppState>,
    axum::extract::Query(query): axum::extract::Query<PublicProvidersQuery>,
) -> Result<Json<ApiResponse<Vec<PublicIdentityProviderDto>>>, ApiError> {
    let providers = state
        .auth_service
        .list_public_identity_providers(query.org_id)
        .await?;
    Ok(ApiResponse::ok(
        providers
            .into_iter()
            .map(|p| PublicIdentityProviderDto {
                id: p.id,
                app_id: p.app_id,
                name: p.name,
                protocol: p.protocol,
                enabled: p.enabled,
                supports_pkce: p.supports_pkce,
                display_name: p.display_name,
            })
            .collect(),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/identities/my",
    responses((status = 200, description = "External identities linked to current user", body = Vec<UserIdentityDto>)),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn list_my_identities(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<UserIdentityDto>>>, ApiError> {
    let user_id = ctx
        .actor
        .id()
        .ok_or_else(|| ApiError::unauthorized("Not authenticated"))?;
    let items = state.auth_service.list_user_identities(user_id).await?;
    Ok(ApiResponse::ok(
        items
            .into_iter()
            .map(|i| UserIdentityDto {
                id: i.id,
                provider: i.provider.to_string(),
                provider_user_id: i.provider_user_id,
                email: i.email,
                connected_at: i.connected_at,
            })
            .collect(),
    ))
}

#[utoipa::path(
    delete,
    path = "/api/v1/auth/identities/{provider}",
    params(("provider" = String, Path, description = "Identity provider key (google, microsoft, oidc)")),
    responses((status = 200, description = "External identity unlinked", body = bool)),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn unlink_my_identity(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(provider): axum::extract::Path<String>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    let removed = state
        .auth_service
        .unlink_user_identity(&ctx, &provider)
        .await?;
    Ok(ApiResponse::ok(removed))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/identities/{provider}/authorize",
    params(("provider" = String, Path, description = "Identity provider key (google, microsoft, oidc)")),
    request_body = AuthorizeIdentityRequest,
    responses((status = 200, description = "OAuth2 / OIDC authorization URL", body = AuthorizeIdentityResponse)),
    tag = "Auth"
)]
async fn authorize_identity_provider(
    State(state): State<AppState>,
    axum::extract::Path(provider): axum::extract::Path<String>,
    Json(payload): Json<AuthorizeIdentityRequest>,
) -> Result<Json<ApiResponse<AuthorizeIdentityResponse>>, ApiError> {
    let authorization_url = state
        .auth_service
        .authorize_external_identity(
            payload.org_id,
            &provider,
            &payload.redirect_uri,
            &payload.state,
            payload.code_challenge.as_deref(),
            payload.nonce.as_deref(),
        )
        .await?;
    Ok(ApiResponse::ok(AuthorizeIdentityResponse {
        authorization_url,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/identities/{provider}/link",
    params(("provider" = String, Path, description = "Identity provider key (google, microsoft, oidc)")),
    request_body = ExternalIdentityAuthRequest,
    responses((status = 200, description = "External identity linked successfully", body = UserIdentityDto)),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn link_identity_provider(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(provider): axum::extract::Path<String>,
    Json(payload): Json<ExternalIdentityAuthRequest>,
) -> Result<Json<ApiResponse<UserIdentityDto>>, ApiError> {
    let assertion = identity_assertion_from_request(&payload)?;
    let identity = state
        .auth_service
        .link_external_identity(&ctx, &provider, assertion)
        .await?;
    Ok(ApiResponse::ok(UserIdentityDto {
        id: identity.id,
        provider: identity.provider.to_string(),
        provider_user_id: identity.provider_user_id,
        email: identity.email,
        connected_at: identity.connected_at,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/identities/{provider}/login",
    params(("provider" = String, Path, description = "Identity provider key (google, microsoft, oidc)")),
    request_body = ExternalIdentityAuthRequest,
    responses((status = 200, description = "Signed in with external identity provider", body = LoginResponse)),
    tag = "Auth"
)]
async fn login_identity_provider(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(provider): axum::extract::Path<String>,
    Json(payload): Json<ExternalIdentityAuthRequest>,
) -> Result<Json<ApiResponse<LoginResponse>>, ApiError> {
    let assertion = identity_assertion_from_request(&payload)?;
    let client_meta = extract_client_metadata(
        &headers,
        payload.client_platform,
        payload.device_id,
        payload.device_name,
    );
    let res = state
        .auth_service
        .login_external_identity(
            &provider,
            payload.org_id,
            assertion,
            &client_meta,
            payload.stay_signed_in.unwrap_or(true),
        )
        .await?;
    finish_external_login(&state, res).await
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/identities/google/link",
    request_body = GoogleAuthRequest,
    responses((status = 200, description = "Google identity linked successfully", body = UserIdentityDto)),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn google_link(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(payload): Json<GoogleAuthRequest>,
) -> Result<Json<ApiResponse<UserIdentityDto>>, ApiError> {
    let identity = state
        .auth_service
        .link_google(&ctx, &payload.id_token)
        .await?;
    Ok(ApiResponse::ok(UserIdentityDto {
        id: identity.id,
        provider: identity.provider.to_string(),
        provider_user_id: identity.provider_user_id,
        email: identity.email,
        connected_at: identity.connected_at,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/identities/google/login",
    request_body = GoogleAuthRequest,
    responses((status = 200, description = "Logged in with Google", body = LoginResponse)),
    tag = "Auth"
)]
async fn google_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<GoogleAuthRequest>,
) -> Result<Json<ApiResponse<LoginResponse>>, ApiError> {
    let client_meta = extract_client_metadata(
        &headers,
        payload.client_platform,
        payload.device_id,
        payload.device_name,
    );
    let res = state
        .auth_service
        .login_google_with_meta(&payload.id_token, &client_meta)
        .await?;
    finish_external_login(&state, res).await
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/devices",
    responses((status = 200, description = "List of user devices", body = Vec<UserDeviceDto>)),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn list_devices(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<UserDeviceDto>>>, ApiError> {
    let devices = state.auth_service.list_devices(&ctx).await?;
    let dtos: Vec<UserDeviceDto> = devices
        .into_iter()
        .map(|d| UserDeviceDto {
            id: d.id,
            device_id: d.device_id,
            device_name: d.device_name,
            device_type: d.device_type.to_string(),
            os: d.os,
            browser: d.browser,
            is_trusted: d.is_trusted,
            last_active_at: d.last_active_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(
    delete,
    path = "/api/v1/auth/devices/{id}",
    params(("id" = Uuid, Path, description = "Device ID to revoke")),
    responses((status = 200, description = "Device revoked successfully")),
    security(("bearer" = [])),
    tag = "Auth"
)]
async fn revoke_device(
    ctx: AuthContext,
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state.auth_service.revoke_device(&ctx, id).await?;
    Ok(ApiResponse::ok(true))
}

// ── Router ──────────────────────────────────────────────────────

#[derive(Deserialize)]
struct PasswordRecoveryRequest {
    identifier: String,
    org_id: Option<Uuid>,
}

async fn request_password_recovery(
    State(state): State<AppState>,
    Json(payload): Json<PasswordRecoveryRequest>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    let identifier = payload.identifier.trim();
    if identifier.is_empty() || identifier.len() > 254 || identifier.chars().any(char::is_control) {
        return Err(ApiError::bad_request("Enter a valid username or email"));
    }
    if let Some(user) = state
        .auth_service
        .find_password_recovery_user(identifier, payload.org_id)
        .await?
    {
        let ctx = orbis_app::context::RequestContext {
            tenant_id: user.org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: Uuid::new_v4().to_string(),
            source: orbis_app::context::ActionSource::Api,
            org_unit_path: None,
        };
        let display_identifier = user.email.as_deref().unwrap_or(identifier);
        state
            .workflow_service
            .submit_password_recovery(&ctx, &user, display_identifier)
            .await?;
    }
    Ok(ApiResponse::ok(true))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/login", post(login))
        .route(
            "/api/v1/auth/password-recovery/request",
            post(request_password_recovery),
        )
        .route("/api/v1/auth/session", get(get_session))
        .route("/api/v1/auth/refresh", post(refresh_session))
        .route("/api/v1/auth/heartbeat", post(heartbeat_session))
        .route("/api/v1/auth/logout", post(logout_session))
        .route("/api/v1/auth/sessions", get(list_sessions))
        .route(
            "/api/v1/auth/sessions/revoke-others",
            post(revoke_other_sessions),
        )
        .route(
            "/api/v1/auth/sessions/:id",
            axum::routing::delete(revoke_session),
        )
        .route("/api/v1/auth/mfa/enroll", post(mfa_enroll))
        .route(
            "/api/v1/auth/mfa/verify-enrollment",
            post(mfa_verify_enrollment),
        )
        .route("/api/v1/auth/mfa/challenge", post(mfa_challenge))
        .route(
            "/api/v1/auth/identities/providers",
            get(list_public_identity_providers),
        )
        .route("/api/v1/auth/identities/my", get(list_my_identities))
        .route(
            "/api/v1/auth/identities/:provider",
            axum::routing::delete(unlink_my_identity),
        )
        .route(
            "/api/v1/auth/identities/:provider/authorize",
            post(authorize_identity_provider),
        )
        .route(
            "/api/v1/auth/identities/:provider/login",
            post(login_identity_provider),
        )
        .route(
            "/api/v1/auth/identities/:provider/callback",
            post(login_identity_provider),
        )
        .route(
            "/api/v1/auth/identities/:provider/link",
            post(link_identity_provider),
        )
        .route("/api/v1/auth/identities/google/link", post(google_link))
        .route("/api/v1/auth/identities/google/login", post(google_login))
        .route("/api/v1/auth/devices", get(list_devices))
        .route(
            "/api/v1/auth/devices/:id",
            axum::routing::delete(revoke_device),
        )
        .route("/api/v1/iam/users", post(register_user).get(list_users))
        .route("/api/v1/iam/users/provision", post(provision_user))
        .route(
            "/api/v1/iam/users/:id",
            get(get_user).put(update_user).delete(delete_user),
        )
        .route(
            "/api/v1/iam/users/:id/reset-password",
            post(reset_user_password),
        )
        .route("/api/v1/iam/users/:id/unlock", post(unlock_user))
        .route("/api/v1/iam/users/:id/sessions", get(list_user_sessions))
        .route(
            "/api/v1/iam/users/:id/sessions/:session_id",
            axum::routing::delete(revoke_user_session),
        )
        .route(
            "/api/v1/iam/users/:id/revoke-sessions",
            post(revoke_user_sessions),
        )
        .route("/api/v1/iam/roles", get(list_roles).post(save_role))
        .route("/api/v1/iam/roles/:id", axum::routing::delete(delete_role))
        .route(
            "/api/v1/iam/permissions",
            get(list_permissions).post(save_permissions),
        )
}
