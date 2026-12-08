//! Academic and Financial Approval Override Workflow routes.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::employee_routes::AccountProvisioningResultDto;
use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_app::services::SubmitOverrideInput;
use orbis_domain::entities::override_request::{AcademicOverrideRequest, OverrideType};
use orbis_domain::queries::filters::PaginationParams;

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ApprovalStepDto {
    pub step_order: u32,
    pub approver_role: String,
    pub approver_id: Option<Uuid>,
    pub approver_name: Option<String>,
    pub status: String,
    pub decision_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct OverrideRequestDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub override_type: String,
    pub risk_level: String,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub field_name: Option<String>,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub reason: String,
    pub requested_by: Uuid,
    pub requested_by_name: Option<String>,
    pub status: String,
    pub current_approver_role: Option<String>,
    pub approval_chain: Vec<ApprovalStepDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing_warning: Option<String>,
    pub resolved_by: Option<Uuid>,
    pub resolved_by_name: Option<String>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub resolution_notes: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provisioning: Option<AccountProvisioningResultDto>,
}

impl From<AcademicOverrideRequest> for OverrideRequestDto {
    fn from(r: AcademicOverrideRequest) -> Self {
        Self {
            id: r.id,
            billing_warning: None,
            org_id: r.org_id,
            override_type: r.override_type.to_string(),
            risk_level: r.risk_level.to_string(),
            entity_type: r.entity_type,
            entity_id: r.entity_id,
            field_name: r.field_name,
            old_value: r.old_value,
            new_value: r.new_value,
            reason: r.reason,
            requested_by: r.requested_by,
            requested_by_name: r.requested_by_name,
            status: r.status.to_string(),
            current_approver_role: r.current_approver_role,
            approval_chain: r
                .approval_chain
                .into_iter()
                .map(|s| ApprovalStepDto {
                    step_order: s.step_order,
                    approver_role: s.approver_role,
                    approver_id: s.approver_id,
                    approver_name: s.approver_name,
                    status: s.status.to_string(),
                    decision_at: s.decision_at,
                    notes: s.notes,
                })
                .collect(),
            resolved_by: r.resolved_by,
            resolved_by_name: r.resolved_by_name,
            resolved_at: r.resolved_at,
            resolution_notes: r.resolution_notes,
            expires_at: r.expires_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
            provisioning: None,
        }
    }
}

fn non_empty_trimmed(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(ToOwned::to_owned)
}

async fn resolve_user_display_name(state: &AppState, user_id: Uuid) -> Option<String> {
    let user = state.user_repo.find_by_id(user_id).await.ok().flatten()?;
    if let Ok(Some(person)) = state.person_repo.find_by_id(user.person_id).await {
        if let Some(dn) = non_empty_trimmed(person.display_name.as_deref()) {
            return Some(dn);
        }
        let ar_parts: Vec<&str> = [
            person.first_name_ar.as_deref(),
            person.middle_name_ar.as_deref(),
            person.last_name_ar.as_deref(),
        ]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
        if !ar_parts.is_empty() {
            return Some(ar_parts.join(" "));
        }
        let en_parts: Vec<&str> = [
            Some(person.first_name.as_str()),
            person.middle_name.as_deref(),
            Some(person.last_name.as_str()),
        ]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
        if !en_parts.is_empty() {
            return Some(en_parts.join(" "));
        }
    }
    non_empty_trimmed(user.email.as_deref())
}

async fn resolve_section_display_name(state: &AppState, section_id: Uuid) -> Option<String> {
    let section = state
        .section_repo
        .find_by_id(section_id)
        .await
        .ok()
        .flatten()?;
    non_empty_trimmed(section.name_ar.as_deref())
        .or_else(|| non_empty_trimmed(Some(&section.name)))
        .or_else(|| non_empty_trimmed(Some(&section.code)))
}

async fn enrich_override_dtos(state: &AppState, items: &mut [OverrideRequestDto]) {
    use std::collections::HashMap;
    let mut user_cache: HashMap<Uuid, Option<String>> = HashMap::new();
    let mut section_cache: HashMap<Uuid, Option<String>> = HashMap::new();

    for dto in items.iter_mut() {
        if dto
            .requested_by_name
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
        {
            let name = if let Some(cached) = user_cache.get(&dto.requested_by) {
                cached.clone()
            } else {
                let fetched = resolve_user_display_name(state, dto.requested_by).await;
                user_cache.insert(dto.requested_by, fetched.clone());
                fetched
            };
            if name.is_some() {
                dto.requested_by_name = name;
            }
        }

        if let Some(resolved_id) = dto.resolved_by {
            if dto
                .resolved_by_name
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
            {
                let name = if let Some(cached) = user_cache.get(&resolved_id) {
                    cached.clone()
                } else {
                    let fetched = resolve_user_display_name(state, resolved_id).await;
                    user_cache.insert(resolved_id, fetched.clone());
                    fetched
                };
                if name.is_some() {
                    dto.resolved_by_name = name;
                }
            }
        }

        if matches!(dto.field_name.as_deref(), Some("section_id" | "section")) {
            for slot in [&mut dto.old_value, &mut dto.new_value] {
                if let Some(raw) = slot.as_deref() {
                    if let Ok(sec_id) = Uuid::parse_str(raw.trim()) {
                        let name = if let Some(cached) = section_cache.get(&sec_id) {
                            cached.clone()
                        } else {
                            let fetched = resolve_section_display_name(state, sec_id).await;
                            section_cache.insert(sec_id, fetched.clone());
                            fetched
                        };
                        if let Some(resolved_name) = name {
                            *slot = Some(resolved_name);
                        }
                    }
                }
            }
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct SubmitOverrideRequest {
    pub override_type: String,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub period_id: Option<Uuid>,
    pub field_name: Option<String>,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub reason: String,
}

#[derive(Deserialize, ToSchema)]
pub struct ResolveOverrideRequest {
    pub notes: Option<String>,
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct OverrideQuery {
    pub status: Option<String>,
    pub role: Option<String>,
    pub search: Option<String>,
    pub mine: Option<bool>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Serialize, ToSchema)]
pub struct PaginatedOverrideRequestsDto {
    pub items: Vec<OverrideRequestDto>,
    pub total_count: u64,
    pub page: u64,
    pub page_size: u64,
    pub total_pages: u64,
}

#[derive(Serialize, ToSchema)]
pub struct BulkApprovalActionDto {
    pub override_type: String,
    pub count: usize,
    pub label: String,
    pub label_ar: String,
}

#[derive(Deserialize, ToSchema)]
pub struct BulkApproveRequest {
    pub override_type: Option<String>,
    pub notes: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct BulkApproveResponse {
    pub approved_count: usize,
    pub failed_count: usize,
    pub billing_warnings: Vec<String>,
}

fn override_type_bulk_labels(override_type: &str, count: usize) -> (String, String) {
    match override_type {
        "admission_approval" => (
            format!("Approve all admission requests ({count})"),
            format!("الموافقة على جميع طلبات القبول ({count})"),
        ),
        "capacity_override" => (
            format!("Approve all capacity requests ({count})"),
            format!("الموافقة على جميع طلبات السعة ({count})"),
        ),
        "grade_change" => (
            format!("Approve all grade change requests ({count})"),
            format!("الموافقة على جميع طلبات تعديل الدرجات ({count})"),
        ),
        "prerequisite_bypass" => (
            format!("Approve all prerequisite bypasses ({count})"),
            format!("الموافقة على جميع طلبات تجاوز المتطلبات ({count})"),
        ),
        "late_enrollment" => (
            format!("Approve all late enrollment requests ({count})"),
            format!("الموافقة على جميع طلبات التسجيل المتأخر ({count})"),
        ),
        "age_bypass" => (
            format!("Approve all age bypass requests ({count})"),
            format!("الموافقة على جميع طلبات تجاوز العمر ({count})"),
        ),
        "credit_overload" => (
            format!("Approve all credit overload requests ({count})"),
            format!("الموافقة على جميع طلبات تجاوز الساعات ({count})"),
        ),
        "discount_override" => (
            format!("Approve all discount requests ({count})"),
            format!("الموافقة على جميع طلبات الخصم ({count})"),
        ),
        "academic_standing_override" => (
            format!("Approve all standing overrides ({count})"),
            format!("الموافقة على جميع طلبات الوضع الأكاديمي ({count})"),
        ),
        other => {
            let clean = other.replace('_', " ");
            (
                format!("Approve all {clean} ({count})"),
                format!("الموافقة على جميع {clean} ({count})"),
            )
        }
    }
}

// ── Handlers ────────────────────────────────────────────────────

#[utoipa::path(post, path = "/api/v1/overrides", request_body = SubmitOverrideRequest,
    responses((status = 201, body = OverrideRequestDto)),
    security(("bearer" = [])), tag = "Workflow")]
pub async fn submit_override(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<SubmitOverrideRequest>,
) -> Result<Json<ApiResponse<OverrideRequestDto>>, ApiError> {
    let input = SubmitOverrideInput {
        override_type: p
            .override_type
            .parse::<OverrideType>()
            .map_err(ApiError::bad_request)?,
        entity_type: p.entity_type,
        entity_id: p.entity_id,
        period_id: p.period_id,
        field_name: p.field_name,
        old_value: p.old_value,
        new_value: p.new_value,
        reason: p.reason,
    };

    let req = state.workflow_service.submit_override(&ctx, input).await?;

    Ok(ApiResponse::ok(req.into()))
}

#[utoipa::path(get, path = "/api/v1/overrides",
    params(OverrideQuery),
    responses((status = 200, body = PaginatedOverrideRequestsDto)),
    security(("bearer" = [])), tag = "Workflow")]
pub async fn list_overrides(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<OverrideQuery>,
) -> Result<Json<ApiResponse<PaginatedOverrideRequestsDto>>, ApiError> {
    let reqs = state
        .workflow_service
        .list_overrides_paginated(
            &ctx,
            q.status.as_deref(),
            q.role.as_deref(),
            q.search.as_deref(),
            q.mine.unwrap_or(false),
            PaginationParams {
                page: q.page,
                page_size: q.page_size,
                ..PaginationParams::default()
            },
        )
        .await?;
    let mut items: Vec<OverrideRequestDto> = reqs
        .items
        .into_iter()
        .map(OverrideRequestDto::from)
        .collect();
    enrich_override_dtos(&state, &mut items).await;
    Ok(ApiResponse::ok(PaginatedOverrideRequestsDto {
        items,
        total_count: reqs.total_count,
        page: reqs.page,
        page_size: reqs.page_size,
        total_pages: reqs.total_pages,
    }))
}

#[utoipa::path(get, path = "/api/v1/overrides/{id}",
    params(("id" = Uuid, Path, description = "Override Request ID")),
    responses((status = 200, body = OverrideRequestDto)),
    security(("bearer" = [])), tag = "Workflow")]
pub async fn get_override(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<OverrideRequestDto>>, ApiError> {
    let req = state
        .workflow_service
        .get_override(&ctx, id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Override request {} not found", id)))?;
    let mut dto: OverrideRequestDto = req.into();
    enrich_override_dtos(&state, std::slice::from_mut(&mut dto)).await;
    Ok(ApiResponse::ok(dto))
}

#[utoipa::path(post, path = "/api/v1/overrides/{id}/approve", request_body = ResolveOverrideRequest,
    responses((status = 200, body = OverrideRequestDto)),
    security(("bearer" = [])), tag = "Workflow")]
pub async fn approve_override(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<ResolveOverrideRequest>,
) -> Result<impl axum::response::IntoResponse, ApiError> {
    let headers = [(axum::http::header::CACHE_CONTROL, "no-store")];
    let request = state.override_repo.find_by_id(id).await?;
    if let Some(request) = request.filter(|request| {
        request.org_id == ctx.tenant_id && request.override_type == OverrideType::PasswordRecovery
    }) {
        use orbis_domain::iam::permission::Permission;
        state
            .permission_checker
            .check(&ctx, Permission::WorkflowApprove)
            .await?;
        state
            .permission_checker
            .check(&ctx, Permission::UserPasswordWrite)
            .await?;
        let actor = ctx
            .actor
            .id()
            .ok_or_else(|| ApiError::forbidden("User identity is required"))?;
        orbis_infra::adapters::iam::role_administration::protect_administrator(
            state.permission_checker.as_ref(),
            &ctx,
            actor,
            request.entity_id,
        )
        .await?;
        let username = request
            .requested_by_name
            .clone()
            .unwrap_or_else(|| request.entity_id.to_string());
        let password =
            orbis_app::services::IdentityProvisioningService::generate_temporary_password();
        let password_hash = state.password_hasher.hash(&password).await?;
        let request = state
            .workflow_service
            .approve_password_recovery(&ctx, id, p.notes, password_hash)
            .await?;
        let mut response = OverrideRequestDto::from(request);
        response.provisioning = Some(
            orbis_app::services::identity_provisioning_service::ResetPasswordResult {
                user_id: response.entity_id,
                username,
                temporary_password: Some(password),
                delivery_channel: orbis_domain::entities::identity_provisioning::DeliveryChannel::Manual,
                delivery_status: orbis_domain::entities::identity_provisioning::CredentialDeliveryStatus::Skipped,
            }.into()
        );
        return Ok((headers, ApiResponse::ok(response)));
    }
    let req = state
        .workflow_service
        .approve_override(&ctx, id, p.notes)
        .await?;
    Ok((headers, ApiResponse::ok(req.into())))
}

#[utoipa::path(post, path = "/api/v1/overrides/{id}/reject", request_body = ResolveOverrideRequest,
    responses((status = 200, body = OverrideRequestDto)),
    security(("bearer" = [])), tag = "Workflow")]
pub async fn reject_override(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<ResolveOverrideRequest>,
) -> Result<Json<ApiResponse<OverrideRequestDto>>, ApiError> {
    let req = state
        .workflow_service
        .reject_override(&ctx, id, p.notes.unwrap_or_default())
        .await?;
    Ok(ApiResponse::ok(req.into()))
}

#[utoipa::path(get, path = "/api/v1/overrides/bulk-actions",
    responses((status = 200, body = Vec<BulkApprovalActionDto>)),
    security(("bearer" = [])), tag = "Workflow")]
pub async fn get_bulk_actions(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<BulkApprovalActionDto>>>, ApiError> {
    use orbis_domain::iam::permission::Permission;
    if state
        .permission_checker
        .check(&ctx, Permission::WorkflowApprove)
        .await
        .is_err()
    {
        return Ok(ApiResponse::ok(Vec::new()));
    }

    let actor_id = ctx.actor.id();
    let pending = state
        .workflow_service
        .list_overrides(&ctx, Some("pending"), None)
        .await?;

    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for req in pending {
        if actor_id.is_some_and(|id| id == req.requested_by) {
            continue;
        }
        if req.override_type == OverrideType::PasswordRecovery {
            continue;
        }
        *counts.entry(req.override_type.to_string()).or_insert(0) += 1;
    }

    let mut actions: Vec<BulkApprovalActionDto> = counts
        .into_iter()
        .map(|(override_type, count)| {
            let (label, label_ar) = override_type_bulk_labels(&override_type, count);
            BulkApprovalActionDto {
                override_type,
                count,
                label,
                label_ar,
            }
        })
        .collect();
    actions.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.override_type.cmp(&b.override_type))
    });

    Ok(ApiResponse::ok(actions))
}

#[utoipa::path(post, path = "/api/v1/overrides/bulk-approve", request_body = BulkApproveRequest,
    responses((status = 200, body = BulkApproveResponse)),
    security(("bearer" = [])), tag = "Workflow")]
pub async fn bulk_approve_overrides(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<BulkApproveRequest>,
) -> Result<Json<ApiResponse<BulkApproveResponse>>, ApiError> {
    use orbis_domain::iam::permission::Permission;
    state
        .permission_checker
        .check(&ctx, Permission::WorkflowApprove)
        .await?;

    let actor_id = ctx.actor.id();
    let pending = state
        .workflow_service
        .list_overrides(&ctx, Some("pending"), None)
        .await?;

    let target_type = p
        .override_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let mut approved_count = 0usize;
    let mut failed_count = 0usize;
    let billing_warnings = Vec::new();

    for req in pending {
        if actor_id.is_some_and(|id| id == req.requested_by) {
            continue;
        }
        if req.override_type == OverrideType::PasswordRecovery {
            continue;
        }
        if let Some(filter_type) = target_type
            && req.override_type.to_string() != filter_type
        {
            continue;
        }

        match state
            .workflow_service
            .approve_override(&ctx, req.id, p.notes.clone())
            .await
        {
            Ok(_) => {
                approved_count += 1;
            }
            Err(_) => {
                failed_count += 1;
            }
        }
    }

    Ok(ApiResponse::ok(BulkApproveResponse {
        approved_count,
        failed_count,
        billing_warnings,
    }))
}

#[derive(Serialize, ToSchema)]
pub struct WorkflowPolicyCatalogItemDto {
    pub override_type: String,
    pub risk_level: String,
    pub default_unit_roles: Vec<String>,
    pub default_org_roles: Vec<String>,
    pub default_expires_days: i64,
    pub unit_roles: Vec<String>,
    pub org_roles: Vec<String>,
    pub expires_days: Option<i64>,
}

#[utoipa::path(get, path = "/api/v1/overrides/policies",
    responses((status = 200, body = Vec<WorkflowPolicyCatalogItemDto>)),
    security(("bearer" = [])), tag = "Workflow")]
pub async fn get_override_policies(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<WorkflowPolicyCatalogItemDto>>>, ApiError> {
    let items = state.workflow_service.get_policy_catalog(&ctx).await?;
    Ok(ApiResponse::ok(
        items
            .into_iter()
            .map(|item| WorkflowPolicyCatalogItemDto {
                override_type: item.override_type,
                risk_level: item.risk_level,
                default_unit_roles: item.default_unit_roles,
                default_org_roles: item.default_org_roles,
                default_expires_days: item.default_expires_days,
                unit_roles: item.unit_roles,
                org_roles: item.org_roles,
                expires_days: item.expires_days,
            })
            .collect(),
    ))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/overrides",
            post(submit_override).get(list_overrides),
        )
        .route("/api/v1/overrides/policies", get(get_override_policies))
        .route("/api/v1/overrides/bulk-actions", get(get_bulk_actions))
        .route(
            "/api/v1/overrides/bulk-approve",
            post(bulk_approve_overrides),
        )
        .route("/api/v1/overrides/:id", get(get_override))
        .route("/api/v1/overrides/:id/approve", post(approve_override))
        .route("/api/v1/overrides/:id/reject", post(reject_override))
}
