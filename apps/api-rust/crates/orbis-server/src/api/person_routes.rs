//! Universal Person routes — Read and update authoritative `persons` records
//! regardless of whether the person is a student, employee, user, or guardian.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_domain::entities::audit::AuditEvent;
use orbis_domain::entities::person::Person;
use orbis_domain::iam::permission::Permission;

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PersonDto {
    pub id: Uuid,
    pub org_id: Option<Uuid>,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub last_name: String,
    pub first_name_ar: Option<String>,
    pub middle_name_ar: Option<String>,
    pub last_name_ar: Option<String>,
    pub display_name: Option<String>,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub national_id: Option<String>,
    pub passport_number: Option<String>,
    pub gender: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub place_of_birth: Option<String>,
    pub nationality: Option<String>,
    pub blood_type: Option<String>,
    pub marital_status: Option<String>,
    pub medical_notes: Option<String>,
    pub special_needs_notes: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub avatar_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<&Person> for PersonDto {
    fn from(p: &Person) -> Self {
        Self {
            id: p.id,
            org_id: p.org_id,
            first_name: p.first_name.clone(),
            middle_name: p.middle_name.clone(),
            last_name: p.last_name.clone(),
            first_name_ar: p.first_name_ar.clone(),
            middle_name_ar: p.middle_name_ar.clone(),
            last_name_ar: p.last_name_ar.clone(),
            display_name: p.display_name.clone(),
            full_name: p.full_name(),
            full_name_ar: p.full_name_ar(),
            national_id: p.national_id.clone(),
            passport_number: p.passport_number.clone(),
            gender: p.gender.clone(),
            birth_date: p.birth_date,
            place_of_birth: p.place_of_birth.clone(),
            nationality: p.nationality.clone(),
            blood_type: p.blood_type.clone(),
            marital_status: p.marital_status.clone(),
            medical_notes: p.medical_notes.clone(),
            special_needs_notes: p.special_needs_notes.clone(),
            phone: p.phone.clone(),
            email: p.email.clone(),
            address: p.address.clone(),
            avatar_url: p.avatar_url.clone(),
            created_at: p.created_at,
            updated_at: p.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdatePersonRequest {
    pub first_name: Option<String>,
    pub middle_name: Option<String>,
    pub last_name: Option<String>,
    pub first_name_ar: Option<String>,
    pub middle_name_ar: Option<String>,
    pub last_name_ar: Option<String>,
    pub display_name: Option<String>,
    pub national_id: Option<String>,
    pub passport_number: Option<String>,
    pub gender: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub place_of_birth: Option<String>,
    pub nationality: Option<String>,
    pub blood_type: Option<String>,
    pub marital_status: Option<String>,
    pub medical_notes: Option<String>,
    pub special_needs_notes: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub avatar_url: Option<String>,
}

async fn ensure_any_permission(
    state: &AppState,
    ctx: &AuthContext,
    permissions: &[Permission],
) -> Result<(), ApiError> {
    for perm in permissions {
        if state
            .permission_checker
            .check(ctx, perm.clone())
            .await
            .is_ok()
        {
            return Ok(());
        }
    }
    Err(ApiError::forbidden(
        "You do not have permission to access person records",
    ))
}

async fn load_tenant_person(
    state: &AppState,
    ctx: &AuthContext,
    id: Uuid,
) -> Result<Person, ApiError> {
    let person = state
        .person_repo
        .find_by_id(id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Person {} not found", id)))?;

    if let Some(org_id) = person.org_id {
        if org_id != ctx.tenant_id {
            return Err(ApiError::not_found(format!("Person {} not found", id)));
        }
    }
    Ok(person)
}

fn normalize_opt(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/persons/{id}",
    params(("id" = Uuid, Path, description = "Person ID")),
    responses((status = 200, body = PersonDto)),
    security(("bearer" = [])),
    tag = "Person"
)]
pub async fn get_person(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<PersonDto>>, ApiError> {
    ensure_any_permission(
        &state,
        &ctx,
        &[
            Permission::StudentRead,
            Permission::EmployeeRead,
            Permission::UserRead,
        ],
    )
    .await?;

    let person = load_tenant_person(&state, &ctx, id).await?;
    Ok(ApiResponse::ok(PersonDto::from(&person)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/persons/{id}",
    params(("id" = Uuid, Path, description = "Person ID")),
    request_body = UpdatePersonRequest,
    responses((status = 200, body = PersonDto)),
    security(("bearer" = [])),
    tag = "Person"
)]
pub async fn update_person(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePersonRequest>,
) -> Result<Json<ApiResponse<PersonDto>>, ApiError> {
    ensure_any_permission(
        &state,
        &ctx,
        &[
            Permission::StudentWrite,
            Permission::EmployeeWrite,
            Permission::UserWrite,
        ],
    )
    .await?;

    let mut person = load_tenant_person(&state, &ctx, id).await?;

    if let Some(v) = req.first_name {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            person.first_name = trimmed.to_string();
        }
    }
    if req.middle_name.is_some() {
        person.middle_name = normalize_opt(req.middle_name);
    }
    if let Some(v) = req.last_name {
        person.last_name = v.trim().to_string();
    }
    if req.first_name_ar.is_some() {
        person.first_name_ar = normalize_opt(req.first_name_ar);
    }
    if req.middle_name_ar.is_some() {
        person.middle_name_ar = normalize_opt(req.middle_name_ar);
    }
    if req.last_name_ar.is_some() {
        person.last_name_ar = normalize_opt(req.last_name_ar);
    }
    if req.display_name.is_some() {
        person.display_name = normalize_opt(req.display_name);
    }
    if req.national_id.is_some() {
        person.national_id = normalize_opt(req.national_id);
    }
    if req.passport_number.is_some() {
        person.passport_number = normalize_opt(req.passport_number);
    }
    if req.gender.is_some() {
        person.gender = normalize_opt(req.gender);
    }
    if req.birth_date.is_some() {
        person.birth_date = req.birth_date;
    }
    if req.place_of_birth.is_some() {
        person.place_of_birth = normalize_opt(req.place_of_birth);
    }
    if req.nationality.is_some() {
        person.nationality = normalize_opt(req.nationality);
    }
    if req.blood_type.is_some() {
        person.blood_type = normalize_opt(req.blood_type);
    }
    if req.marital_status.is_some() {
        person.marital_status = normalize_opt(req.marital_status);
    }
    if req.medical_notes.is_some() {
        person.medical_notes = normalize_opt(req.medical_notes);
    }
    if req.special_needs_notes.is_some() {
        person.special_needs_notes = normalize_opt(req.special_needs_notes);
    }
    if req.phone.is_some() {
        person.phone = normalize_opt(req.phone);
    }
    if req.email.is_some() {
        person.email = normalize_opt(req.email);
    }
    if req.address.is_some() {
        person.address = normalize_opt(req.address);
    }
    if req.avatar_url.is_some() {
        person.avatar_url = normalize_opt(req.avatar_url);
    }

    person.updated_at = Utc::now();
    state.person_repo.save(&person).await?;

    let actor_id = ctx.user_id();
    let event = AuditEvent {
        id: Uuid::new_v4(),
        org_id: ctx.tenant_id,
        actor_id,
        actor_type: if actor_id.is_some() { "user" } else { "system" }.into(),
        action: "updated".into(),
        entity_type: "person".into(),
        entity_id: person.id,
        org_unit_id: None,
        request_id: None,
        source: "api".into(),
        changes: None,
        metadata: Some(serde_json::json!({ "person_id": person.id })),
        created_at: Utc::now(),
    };
    let _ = state.audit_event_repo.save(&event).await;

    Ok(ApiResponse::ok(PersonDto::from(&person)))
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/persons/:id", get(get_person).patch(update_person))
}
