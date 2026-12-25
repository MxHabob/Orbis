//! Module Registry & Feature Entitlements API routes.

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::Request,
    middleware::Next,
    response::Response,
    routing::{get, put},
};
use chrono::Utc;
use orbis_domain::iam::permission::Permission;
use orbis_entitlements::{ModuleId, OrganizationEntitlements};
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;

#[derive(Serialize, ToSchema)]
pub struct CompiledModuleDto {
    pub id: String,
    pub display_name: String,
    pub route_prefix: String,
    pub mandatory: bool,
}

#[derive(Serialize, ToSchema)]
pub struct OrganizationEntitlementsDto {
    pub organization_id: Uuid,
    pub compiled_modules: Vec<CompiledModuleDto>,
    pub enabled_modules: Vec<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateModuleEntitlementRequest {
    pub enabled: bool,
}

fn parse_module_id(raw: &str) -> Option<ModuleId> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "core" => Some(ModuleId::Core),
        "autopilot" => Some(ModuleId::Autopilot),
        "learning" => Some(ModuleId::Learning),
        "live" => Some(ModuleId::Live),
        _ => None,
    }
}

async fn load_org_entitlements(
    db: &DatabaseConnection,
    org_id: Uuid,
) -> Result<OrganizationEntitlements, ApiError> {
    let registry = crate::compiled_module_registry();
    let mut entitlements = OrganizationEntitlements::core_only(org_id);

    // Default: compiled optional modules are enabled unless explicitly disabled in DB.
    for descriptor in registry.list() {
        entitlements.enable(descriptor.id);
    }

    let rows = db
        .query_all(Statement::from_sql_and_values(
            db.get_database_backend(),
            "SELECT module_id, enabled FROM organization_entitlements WHERE organization_id = $1",
            vec![org_id.into()],
        ))
        .await
        .map_err(|err| ApiError::internal(format!("Failed to load entitlements: {err}")))?;

    for row in rows {
        let module_raw: String = row
            .try_get("", "module_id")
            .map_err(|err| ApiError::internal(err.to_string()))?;
        let enabled: bool = row
            .try_get("", "enabled")
            .map_err(|err| ApiError::internal(err.to_string()))?;

        if let Some(module_id) = parse_module_id(&module_raw) {
            if enabled {
                entitlements.enable(module_id);
            } else if !module_id.is_mandatory() {
                let _ = entitlements.disable(module_id);
            }
        }
    }

    Ok(entitlements)
}

/// Ensure a module is both compiled into the binary and enabled for the organization.
pub async fn require_entitlement(
    db: &DatabaseConnection,
    org_id: Uuid,
    module: ModuleId,
) -> Result<(), ApiError> {
    let registry = crate::compiled_module_registry();
    let entitlements = load_org_entitlements(db, org_id).await?;
    registry
        .check_access(&entitlements, module)
        .map_err(|err| ApiError::forbidden(err.to_string()))
}

/// Axum middleware helper that enforces authentication and per-organization
/// module entitlement before forwarding to an optional module's router.
pub async fn enforce_module_entitlement(
    ctx: AuthContext,
    state: AppState,
    #[allow(unused_mut)] mut request: Request<Body>,
    next: Next,
    module: ModuleId,
) -> Result<Response, ApiError> {
    require_entitlement(&state.db, ctx.tenant_id, module).await?;
    #[cfg(feature = "learning")]
    if module == ModuleId::Learning {
        let can_manage_courses = state
            .permission_checker
            .check(&ctx, Permission::LmsCourseWrite)
            .await
            .is_ok();
        let can_observe_courses = state
            .permission_checker
            .check(&ctx, Permission::LmsCourseObserve)
            .await
            .is_ok();
        let org_unit_scope = match ctx.user_id() {
            Some(uid) => state
                .permission_checker
                .get_org_unit_scope(uid, ctx.tenant_id)
                .await
                .ok()
                .flatten(),
            None => None,
        };
        request
            .extensions_mut()
            .insert(orbis_learning::api::LearningCaller {
                org_id: ctx.tenant_id,
                user_id: ctx.user_id(),
                can_manage_courses,
                can_observe_courses,
                org_unit_scope,
            });
    }
    #[cfg(feature = "live")]
    if module == ModuleId::Live {
        let can_manage_sessions = state
            .permission_checker
            .check(&ctx, Permission::LiveSessionManage)
            .await
            .is_ok();
        let can_observe_sessions = state
            .permission_checker
            .check(&ctx, Permission::LiveSessionObserve)
            .await
            .is_ok();
        let can_read_sessions = can_manage_sessions
            || can_observe_sessions
            || state
                .permission_checker
                .check(&ctx, Permission::LiveSessionRead)
                .await
                .is_ok();
        let org_unit_scope = match ctx.user_id() {
            Some(uid) => state
                .permission_checker
                .get_org_unit_scope(uid, ctx.tenant_id)
                .await
                .ok()
                .flatten(),
            None => None,
        };
        request
            .extensions_mut()
            .insert(orbis_live::api::LiveCaller {
                org_id: ctx.tenant_id,
                user_id: ctx.user_id(),
                can_manage_sessions,
                can_observe_sessions,
                can_read_sessions,
                org_unit_scope,
            });
    }
    Ok(next.run(request).await)
}

/// List modules compiled into the current Orbis server binary.
#[utoipa::path(
    get,
    path = "/api/v1/system/modules",
    responses((status = 200, description = "List compiled Orbis modules", body = Vec<CompiledModuleDto>)),
    tag = "System"
)]
async fn list_compiled_modules() -> Json<ApiResponse<Vec<CompiledModuleDto>>> {
    let registry = crate::compiled_module_registry();
    let modules = registry
        .list()
        .into_iter()
        .map(|m| CompiledModuleDto {
            id: m.id.as_str().to_string(),
            display_name: m.display_name.to_string(),
            route_prefix: m.route_prefix.to_string(),
            mandatory: m.mandatory,
        })
        .collect();
    ApiResponse::ok(modules)
}

/// Return active module entitlements for the authenticated user's organization.
#[utoipa::path(
    get,
    path = "/api/v1/me/entitlements",
    responses((status = 200, description = "Organization module entitlements", body = OrganizationEntitlementsDto)),
    security(("bearer" = [])),
    tag = "System"
)]
async fn get_my_entitlements(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<OrganizationEntitlementsDto>>, ApiError> {
    let registry = crate::compiled_module_registry();
    let entitlements = load_org_entitlements(&state.db, ctx.tenant_id).await?;

    let compiled_modules = registry
        .list()
        .into_iter()
        .map(|m| CompiledModuleDto {
            id: m.id.as_str().to_string(),
            display_name: m.display_name.to_string(),
            route_prefix: m.route_prefix.to_string(),
            mandatory: m.mandatory,
        })
        .collect();

    let enabled_modules = entitlements
        .enabled_modules
        .into_iter()
        .map(|m| m.as_str().to_string())
        .collect();

    Ok(ApiResponse::ok(OrganizationEntitlementsDto {
        organization_id: ctx.tenant_id,
        compiled_modules,
        enabled_modules,
    }))
}

/// Enable or disable an optional module for the authenticated user's organization.
#[utoipa::path(
    put,
    path = "/api/v1/me/entitlements/{module_id}",
    params(("module_id" = String, Path, description = "Module identifier (autopilot, learning, live)")),
    request_body = UpdateModuleEntitlementRequest,
    responses((status = 200, description = "Updated organization module entitlements", body = OrganizationEntitlementsDto)),
    security(("bearer" = [])),
    tag = "System"
)]
async fn update_my_entitlement(
    ctx: AuthContext,
    Path(module_id_raw): Path<String>,
    State(state): State<AppState>,
    Json(payload): Json<UpdateModuleEntitlementRequest>,
) -> Result<Json<ApiResponse<OrganizationEntitlementsDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, Permission::OrganizationWrite)
        .await?;

    let module_id = parse_module_id(&module_id_raw).ok_or_else(|| {
        ApiError::bad_request(format!("Unknown module identifier '{}'", module_id_raw))
    })?;

    if module_id.is_mandatory() && !payload.enabled {
        return Err(ApiError::bad_request(
            "Mandatory module 'core' cannot be disabled",
        ));
    }

    if payload.enabled && !module_id.is_mandatory() {
        state
            .license_runtime
            .authorize(ctx.tenant_id, Some(module_id.as_str()))
            .map_err(ApiError::from)?;
    }

    let registry = crate::compiled_module_registry();
    if !registry.is_compiled(module_id) {
        return Err(ApiError::bad_request(format!(
            "Module '{}' is not compiled in this server build",
            module_id.as_str()
        )));
    }

    let now = Utc::now();
    let row_id = Uuid::new_v4();
    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO organization_entitlements (id, organization_id, module_id, enabled, updated_at)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (organization_id, module_id)
             DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = EXCLUDED.updated_at",
            vec![
                row_id.into(),
                ctx.tenant_id.into(),
                module_id.as_str().into(),
                payload.enabled.into(),
                now.into(),
            ],
        ))
        .await
        .map_err(|err| ApiError::internal(format!("Failed to update entitlement: {err}")))?;

    get_my_entitlements(ctx, State(state)).await
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/system/modules", get(list_compiled_modules))
        .route("/api/v1/me/entitlements", get(get_my_entitlements))
        .route(
            "/api/v1/me/entitlements/:module_id",
            put(update_my_entitlement),
        )
}
