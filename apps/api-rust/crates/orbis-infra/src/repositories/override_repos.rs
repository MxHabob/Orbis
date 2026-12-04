use async_trait::async_trait;
use chrono::{Duration, Utc};
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::{OverrideRequestFilter, OverrideRequestRepository};
use orbis_domain::entities::override_request::{
    AcademicOverrideRequest, ApprovalStep, OverrideStatus, OverrideType, RiskLevel,
};
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, Set, TransactionTrait,
};
use uuid::Uuid;

use crate::models::override_request::{self, Entity as OverrideEntity};
use crate::models::{
    academic_period, enrollment, grade, section, section_subject, student, student_fee, user,
    user_session,
};

pub struct OverrideRepoImpl {
    pub db: DatabaseConnection,
}

fn target_missing() -> DomainError {
    DomainError::NotFound("Override target not found".into())
}

fn database_error(error: sea_orm::DbErr) -> DomainError {
    DomainError::Internal(error.to_string())
}

async fn reset_approved_password(
    transaction: &sea_orm::DatabaseTransaction,
    ctx: &RequestContext,
    request: &AcademicOverrideRequest,
    password_hash: String,
) -> Result<(), DomainError> {
    let now = request.updated_at;
    let changed = user::Entity::update_many()
        .set(user::ActiveModel {
            password_hash: Set(Some(password_hash)),
            failed_login_attempts: Set(0),
            locked_until: Set(None),
            updated_at: Set(now),
            ..Default::default()
        })
        .filter(user::Column::Id.eq(request.entity_id))
        .filter(user::Column::OrgId.eq(request.org_id))
        .filter(user::Column::IsDeleted.eq(false))
        .filter(user::Column::Status.eq("active"))
        .filter(user::Column::PasswordHash.is_not_null())
        .exec(transaction)
        .await
        .map_err(database_error)?;
    if changed.rows_affected != 1 {
        return Err(DomainError::Conflict(
            "Account is no longer eligible for password recovery".into(),
        ));
    }
    user_session::Entity::update_many()
        .col_expr(user_session::Column::IsRevoked, Expr::value(true))
        .col_expr(user_session::Column::IsCurrent, Expr::value(false))
        .col_expr(
            user_session::Column::RevokedReason,
            Expr::value("password_reset"),
        )
        .filter(user_session::Column::UserId.eq(request.entity_id))
        .filter(user_session::Column::IsRevoked.eq(false))
        .exec(transaction)
        .await
        .map_err(database_error)?;
    super::domain_event_persistence::insert_event(
        transaction,
        ctx,
        &DomainEvent::UserPasswordReset {
            user_id: request.entity_id,
            org_id: request.org_id,
            timestamp: now,
        },
        request.org_id,
        "user",
        Some(request.entity_id),
        None,
    )
    .await
}

impl OverrideRepoImpl {
    async fn period(&self, org_id: Uuid, id: Uuid) -> Result<academic_period::Model, DomainError> {
        academic_period::Entity::find_by_id(id)
            .filter(academic_period::Column::OrgId.eq(org_id))
            .one(&self.db)
            .await
            .map_err(database_error)?
            .ok_or_else(target_missing)
    }

    async fn student_unit(&self, org_id: Uuid, id: Uuid) -> Result<Option<Uuid>, DomainError> {
        student::Entity::find_by_id(id)
            .filter(student::Column::OrgId.eq(org_id))
            .filter(student::Column::IsDeleted.eq(false))
            .one(&self.db)
            .await
            .map_err(database_error)?
            .map(|student| student.org_unit_id)
            .ok_or_else(target_missing)
    }

    async fn section_unit(&self, org_id: Uuid, id: Uuid) -> Result<Option<Uuid>, DomainError> {
        section::Entity::find_by_id(id)
            .filter(section::Column::OrgId.eq(org_id))
            .filter(section::Column::IsDeleted.eq(false))
            .one(&self.db)
            .await
            .map_err(database_error)?
            .map(|section| section.org_unit_id)
            .ok_or_else(target_missing)
    }
}

#[async_trait]
impl OverrideRequestRepository for OverrideRepoImpl {
    async fn target_units(
        &self,
        org_id: Uuid,
        entity_type: &str,
        entity_id: Uuid,
        linked_section_id: Option<Uuid>,
        period_id: Option<Uuid>,
    ) -> Result<Vec<Option<Uuid>>, DomainError> {
        let period = match period_id {
            Some(id) => Some(self.period(org_id, id).await?),
            None => None,
        };
        let mut units = match entity_type {
            "academic_period" if period_id == Some(entity_id) => vec![None],
            "section_subject" => {
                let assignment = section_subject::Entity::find_by_id(entity_id)
                    .filter(section_subject::Column::OrgId.eq(org_id))
                    .one(&self.db)
                    .await
                    .map_err(database_error)?
                    .ok_or_else(target_missing)?;
                let mut current = period.ok_or_else(target_missing)?;
                let calendar = current.calendar_id;
                let mut visited = std::collections::HashSet::new();
                while current.id != assignment.period_id {
                    if !visited.insert(current.id) {
                        return Err(target_missing());
                    }
                    current = self
                        .period(org_id, current.parent_id.ok_or_else(target_missing)?)
                        .await?;
                    if current.calendar_id != calendar {
                        return Err(target_missing());
                    }
                }
                vec![self.section_unit(org_id, assignment.section_id).await?]
            }
            "student" => vec![self.student_unit(org_id, entity_id).await?],
            "class" | "section" => vec![self.section_unit(org_id, entity_id).await?],
            "enrollment" => {
                let enrollment = enrollment::Entity::find_by_id(entity_id)
                    .filter(enrollment::Column::OrgId.eq(org_id))
                    .one(&self.db)
                    .await
                    .map_err(database_error)?
                    .ok_or_else(target_missing)?;
                let mut units = vec![self.student_unit(org_id, enrollment.student_id).await?];
                if let Some(section_id) = enrollment.section_id {
                    units.push(self.section_unit(org_id, section_id).await?);
                }
                units
            }
            "grade" => {
                let grade = grade::Entity::find_by_id(entity_id)
                    .filter(grade::Column::OrgId.eq(org_id))
                    .one(&self.db)
                    .await
                    .map_err(database_error)?
                    .ok_or_else(target_missing)?;
                let assignment = section_subject::Entity::find_by_id(grade.section_subject_id)
                    .filter(section_subject::Column::OrgId.eq(org_id))
                    .one(&self.db)
                    .await
                    .map_err(database_error)?
                    .ok_or_else(target_missing)?;
                vec![
                    self.student_unit(org_id, grade.student_id).await?,
                    self.section_unit(org_id, assignment.section_id).await?,
                ]
            }
            "fee" | "student_fee" => {
                let fee = student_fee::Entity::find_by_id(entity_id)
                    .filter(student_fee::Column::OrgId.eq(org_id))
                    .one(&self.db)
                    .await
                    .map_err(database_error)?
                    .ok_or_else(target_missing)?;
                vec![self.student_unit(org_id, fee.student_id).await?]
            }
            _ => {
                return Err(DomainError::Validation(
                    "Unsupported override target type".into(),
                ));
            }
        };
        if let Some(section_id) = linked_section_id {
            units.push(self.section_unit(org_id, section_id).await?);
        }
        units.sort_unstable();
        units.dedup();
        Ok(units)
    }

    async fn save_decision(
        &self,
        ctx: &RequestContext,
        request: &AcademicOverrideRequest,
        expected_updated_at: chrono::DateTime<chrono::Utc>,
        event: &DomainEvent,
        recovery_password_hash: Option<String>,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != request.org_id {
            return Err(DomainError::NotFound("Override request not found".into()));
        }
        let event_matches = match (&request.status, event) {
            (
                OverrideStatus::Approved,
                DomainEvent::OverrideApproved {
                    request_id, org_id, ..
                },
            )
            | (
                OverrideStatus::Rejected,
                DomainEvent::OverrideRejected {
                    request_id, org_id, ..
                },
            )
            | (
                OverrideStatus::Pending,
                DomainEvent::OverrideStepDecided {
                    request_id, org_id, ..
                },
            ) => *request_id == request.id && *org_id == request.org_id,
            _ => false,
        };
        if !event_matches {
            return Err(DomainError::Validation(
                "Override decision event does not match the new status".into(),
            ));
        }
        let resets_password = request.override_type == OverrideType::PasswordRecovery
            && request.status == OverrideStatus::Approved;
        if resets_password != recovery_password_hash.is_some() {
            return Err(DomainError::Validation(
                "Password recovery decision is incomplete".into(),
            ));
        }
        let transaction = self.db.begin().await.map_err(database_error)?;
        let active = override_to_active_model(request)?;
        let result = OverrideEntity::update_many()
            .set(override_request::ActiveModel {
                status: active.status,
                current_approver_role: active.current_approver_role,
                approval_chain: active.approval_chain,
                approval_policy_version: active.approval_policy_version,
                resolved_by: active.resolved_by,
                resolved_by_name: active.resolved_by_name,
                resolved_at: active.resolved_at,
                resolution_notes: active.resolution_notes,
                updated_at: active.updated_at,
                ..Default::default()
            })
            .filter(override_request::Column::Id.eq(request.id))
            .filter(override_request::Column::OrgId.eq(request.org_id))
            .filter(override_request::Column::Status.eq(OverrideStatus::Pending.to_string()))
            .filter(override_request::Column::UpdatedAt.eq(expected_updated_at))
            .exec(&transaction)
            .await
            .map_err(database_error)?;
        if result.rows_affected != 1 {
            return Err(DomainError::Conflict(
                "The override changed before the decision was saved".into(),
            ));
        }

        if let Some(password_hash) = recovery_password_hash {
            reset_approved_password(&transaction, ctx, request, password_hash).await?;
        }

        if matches!(
            request.override_type,
            OverrideType::AdmissionApproval | OverrideType::CapacityOverride
        ) && request.entity_type == "student"
        {
            let mut enrollments = enrollment::Entity::find()
                .filter(enrollment::Column::OrgId.eq(request.org_id))
                .filter(enrollment::Column::StudentId.eq(request.entity_id))
                .filter(enrollment::Column::Status.eq("pending_approval"));
            if let Some(period_id) = request
                .metadata
                .get("period_id")
                .and_then(serde_json::Value::as_str)
                .and_then(|value| Uuid::parse_str(value).ok())
            {
                enrollments = enrollments.filter(enrollment::Column::PeriodId.eq(period_id));
            }
            if let Some(section_id) = request
                .metadata
                .get("section_id")
                .and_then(serde_json::Value::as_str)
                .and_then(|value| Uuid::parse_str(value).ok())
            {
                enrollments =
                    enrollments.filter(enrollment::Column::SectionId.eq(Some(section_id)));
            }
            for row in enrollments
                .all(&transaction)
                .await
                .map_err(database_error)?
            {
                // Serialize decisions targeting the same pending enrollment before reading
                // the other requests. A concurrent approval can then activate it exactly once.
                let reserved = enrollment::Entity::update_many()
                    .col_expr(
                        enrollment::Column::Status,
                        sea_orm::sea_query::Expr::value("pending_approval"),
                    )
                    .filter(enrollment::Column::Id.eq(row.id))
                    .filter(enrollment::Column::OrgId.eq(request.org_id))
                    .filter(enrollment::Column::Status.eq("pending_approval"))
                    .exec(&transaction)
                    .await
                    .map_err(database_error)?;
                if reserved.rows_affected == 0 {
                    continue;
                }
                let decisions = OverrideEntity::find()
                    .filter(override_request::Column::OrgId.eq(request.org_id))
                    .filter(override_request::Column::EntityId.eq(request.entity_id))
                    .filter(override_request::Column::EntityType.eq("student"))
                    .filter(override_request::Column::OverrideType.is_in([
                        OverrideType::AdmissionApproval.to_string(),
                        OverrideType::CapacityOverride.to_string(),
                    ]))
                    .all(&transaction)
                    .await
                    .map_err(database_error)?;
                let decisions = decisions
                    .into_iter()
                    .filter(|item| {
                        item.id == request.id
                            || item
                                .metadata
                                .as_ref()
                                .and_then(serde_json::Value::as_object)
                                .and_then(|metadata| metadata.get("period_id"))
                                .and_then(serde_json::Value::as_str)
                                .and_then(|value| Uuid::parse_str(value).ok())
                                == Some(row.period_id)
                    })
                    .collect::<Vec<_>>();
                let has_pending = decisions.iter().any(|item| item.status == "pending");
                let rejected = decisions.iter().any(|item| item.status == "rejected");
                if has_pending {
                    continue;
                }
                let enrollment_status = if rejected { "on_hold" } else { "active" };
                let transitioned = enrollment::Entity::update_many()
                    .col_expr(
                        enrollment::Column::Status,
                        sea_orm::sea_query::Expr::value(enrollment_status),
                    )
                    .col_expr(
                        enrollment::Column::UpdatedAt,
                        sea_orm::sea_query::Expr::current_timestamp().into(),
                    )
                    .filter(enrollment::Column::Id.eq(row.id))
                    .filter(enrollment::Column::OrgId.eq(request.org_id))
                    .filter(enrollment::Column::Status.eq("pending_approval"))
                    .exec(&transaction)
                    .await
                    .map_err(database_error)?;
                if !rejected && transitioned.rows_affected == 1 {
                    let legacy_billing = serde_json::json!({"registration_billing": null});
                    let billing = row
                        .meta
                        .as_ref()
                        .filter(|meta| meta.get("registration_billing_enabled").is_some())
                        .unwrap_or(&legacy_billing);
                    super::job_persistence::enqueue_enrollment_billing(
                        &transaction,
                        request.org_id,
                        row.id,
                        Some(billing),
                    )
                    .await?;
                    student::Entity::update_many()
                        .col_expr(
                            student::Column::Status,
                            sea_orm::sea_query::Expr::value("active"),
                        )
                        .col_expr(
                            student::Column::UpdatedAt,
                            sea_orm::sea_query::Expr::current_timestamp().into(),
                        )
                        .filter(student::Column::Id.eq(request.entity_id))
                        .filter(student::Column::OrgId.eq(request.org_id))
                        .filter(student::Column::IsDeleted.eq(false))
                        .filter(student::Column::Status.eq("inactive"))
                        .exec(&transaction)
                        .await
                        .map_err(database_error)?;
                }
            }
        }
        super::domain_event_persistence::insert_event(
            &transaction,
            ctx,
            event,
            request.org_id,
            "override_request",
            Some(request.id),
            None,
        )
        .await?;
        transaction.commit().await.map_err(database_error)?;
        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<AcademicOverrideRequest>, DomainError> {
        let model = OverrideEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_model_to_domain))
    }

    async fn find_by_org(
        &self,
        org_id: Uuid,
        status: Option<&str>,
    ) -> Result<Vec<AcademicOverrideRequest>, DomainError> {
        let mut query = OverrideEntity::find().filter(override_request::Column::OrgId.eq(org_id));
        if let Some(st) = status {
            query = query.filter(override_request::Column::Status.eq(st));
        }
        let models = query
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_model_to_domain).collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: OverrideRequestFilter,
    ) -> Result<orbis_domain::queries::filters::PaginatedList<AcademicOverrideRequest>, DomainError>
    {
        let mut query = OverrideEntity::find().filter(override_request::Column::OrgId.eq(org_id));

        if let Some(status) = filter
            .status
            .as_deref()
            .map(str::trim)
            .filter(|status| !status.is_empty() && *status != "all")
        {
            let now = Utc::now();
            let default_expiry = now - Duration::days(14);
            let expired_pending = Condition::all()
                .add(override_request::Column::Status.eq("pending"))
                .add(
                    Condition::any()
                        .add(override_request::Column::ExpiresAt.lte(now))
                        .add(
                            Condition::all()
                                .add(override_request::Column::ExpiresAt.is_null())
                                .add(override_request::Column::CreatedAt.lte(default_expiry)),
                        ),
                );
            let status_filter = match status {
                "expired" => Condition::any()
                    .add(override_request::Column::Status.eq("expired"))
                    .add(expired_pending),
                "history" => Condition::any()
                    .add(override_request::Column::Status.ne("pending"))
                    .add(expired_pending),
                "pending" => Condition::all()
                    .add(override_request::Column::Status.eq("pending"))
                    .add(
                        Condition::any()
                            .add(override_request::Column::ExpiresAt.gt(now))
                            .add(
                                Condition::all()
                                    .add(override_request::Column::ExpiresAt.is_null())
                                    .add(override_request::Column::CreatedAt.gt(default_expiry)),
                            ),
                    ),
                status => Condition::all().add(override_request::Column::Status.eq(status)),
            };
            query = query.filter(status_filter);
        }
        if let Some(requested_by) = filter.requested_by {
            query = query.filter(override_request::Column::RequestedBy.eq(requested_by));
        }
        if let Some(search) = filter.search.as_deref() {
            let terms = search
                .split_whitespace()
                .filter(|term| !term.is_empty())
                .collect::<Vec<_>>();
            if !terms.is_empty() {
                let mut all_terms = Condition::all();
                for term in terms {
                    let search_pattern = format!("%{term}%");
                    all_terms = all_terms.add(
                        Condition::any()
                            .add(override_request::Column::Reason.like(&search_pattern))
                            .add(override_request::Column::RequestedByName.like(&search_pattern))
                            .add(override_request::Column::OverrideType.like(&search_pattern))
                            .add(override_request::Column::EntityType.like(&search_pattern))
                            .add(override_request::Column::FieldName.like(&search_pattern))
                            .add(override_request::Column::Status.like(&search_pattern))
                            .add(override_request::Column::ResolvedByName.like(&search_pattern))
                            .add(override_request::Column::ResolutionNotes.like(&search_pattern)),
                    );
                }
                query = query.filter(all_terms);
            }
        }

        let pagination = filter.pagination.unwrap_or_default();
        let page = pagination.page();
        let page_size = pagination.page_size();
        let paginator = query
            .order_by_desc(override_request::Column::CreatedAt)
            .order_by_desc(override_request::Column::Id)
            .paginate(&self.db, page_size);
        let total_count = paginator.num_items().await.map_err(database_error)?;
        let models = paginator
            .fetch_page(page - 1)
            .await
            .map_err(database_error)?;

        Ok(orbis_domain::queries::filters::PaginatedList::new(
            models.into_iter().map(map_model_to_domain).collect(),
            total_count,
            page,
            page_size,
        ))
    }

    async fn find_active_override(
        &self,
        org_id: Uuid,
        override_type: &str,
        entity_type: &str,
        entity_id: Uuid,
    ) -> Result<Option<AcademicOverrideRequest>, DomainError> {
        let model = OverrideEntity::find()
            .filter(override_request::Column::OrgId.eq(org_id))
            .filter(override_request::Column::OverrideType.eq(override_type))
            .filter(override_request::Column::EntityType.eq(entity_type))
            .filter(override_request::Column::EntityId.eq(entity_id))
            .filter(override_request::Column::Status.eq("approved"))
            .filter(
                sea_orm::Condition::any()
                    .add(override_request::Column::ExpiresAt.is_null())
                    .add(override_request::Column::ExpiresAt.gt(chrono::Utc::now())),
            )
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_model_to_domain))
    }

    async fn submit(
        &self,
        ctx: &RequestContext,
        request: &AcademicOverrideRequest,
        event: &DomainEvent,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != request.org_id {
            return Err(DomainError::NotFound("Override request not found".into()));
        }
        if !matches!(
            event,
            DomainEvent::OverrideSubmitted {
                request_id,
                org_id,
                ..
            } if *request_id == request.id && *org_id == request.org_id
        ) {
            return Err(DomainError::Validation(
                "Override submission event does not match the request".into(),
            ));
        }
        let transaction = self.db.begin().await.map_err(database_error)?;
        if request.override_type == OverrideType::PasswordRecovery {
            super::license_quota::acquire_organization_quota_lock(&transaction, request.org_id)
                .await?;
            let existing = OverrideEntity::find()
                .filter(override_request::Column::OrgId.eq(request.org_id))
                .filter(override_request::Column::EntityId.eq(request.entity_id))
                .filter(override_request::Column::OverrideType.eq("password_recovery"))
                .filter(
                    Condition::any()
                        .add(
                            override_request::Column::CreatedAt
                                .gt(request.created_at - Duration::minutes(10)),
                        )
                        .add(
                            Condition::all()
                                .add(override_request::Column::Status.eq("pending"))
                                .add(override_request::Column::ExpiresAt.gt(request.created_at)),
                        ),
                )
                .one(&transaction)
                .await
                .map_err(database_error)?;
            if existing.is_some() {
                return transaction.commit().await.map_err(database_error);
            }
        }
        override_to_active_model(request)?
            .insert(&transaction)
            .await
            .map_err(database_error)?;
        super::domain_event_persistence::insert_event(
            &transaction,
            ctx,
            event,
            request.org_id,
            "override_request",
            Some(request.id),
            None,
        )
        .await?;
        transaction.commit().await.map_err(database_error)
    }
}

pub(crate) fn override_to_active_model(
    r: &AcademicOverrideRequest,
) -> Result<override_request::ActiveModel, DomainError> {
    let chain_json = serde_json::to_value(&r.approval_chain)
        .map_err(|error| DomainError::Internal(error.to_string()))?;
    Ok(override_request::ActiveModel {
        id: Set(r.id),
        org_id: Set(r.org_id),
        override_type: Set(r.override_type.to_string()),
        risk_level: Set(r.risk_level.to_string()),
        entity_type: Set(r.entity_type.clone()),
        entity_id: Set(r.entity_id),
        field_name: Set(r.field_name.clone()),
        old_value: Set(r.old_value.clone()),
        new_value: Set(r.new_value.clone()),
        reason: Set(r.reason.clone()),
        requested_by: Set(r.requested_by),
        requested_by_name: Set(r.requested_by_name.clone()),
        status: Set(r.status.to_string()),
        current_approver_role: Set(r.current_approver_role.clone()),
        approval_chain: Set(chain_json),
        approval_policy_version: Set(r.approval_policy_version),
        resolved_by: Set(r.resolved_by),
        resolved_by_name: Set(r.resolved_by_name.clone()),
        resolved_at: Set(r.resolved_at),
        resolution_notes: Set(r.resolution_notes.clone()),
        expires_at: Set(r.expires_at),
        metadata: Set(Some(r.metadata.clone())),
        created_at: Set(r.created_at),
        updated_at: Set(r.updated_at),
    })
}

fn map_model_to_domain(m: override_request::Model) -> AcademicOverrideRequest {
    let chain: Vec<ApprovalStep> = serde_json::from_value(m.approval_chain).unwrap_or_default();
    AcademicOverrideRequest {
        id: m.id,
        org_id: m.org_id,
        override_type: m.override_type.parse().unwrap_or(OverrideType::Custom(0)),
        risk_level: match m.risk_level.as_str() {
            "low" => RiskLevel::Low,
            "high" => RiskLevel::High,
            "critical" => RiskLevel::Critical,
            _ => RiskLevel::Medium,
        },
        entity_type: m.entity_type,
        entity_id: m.entity_id,
        field_name: m.field_name,
        old_value: m.old_value,
        new_value: m.new_value,
        reason: m.reason,
        requested_by: m.requested_by,
        requested_by_name: m.requested_by_name,
        status: match m.status.as_str() {
            "pending" => OverrideStatus::Pending,
            "approved" => OverrideStatus::Approved,
            "rejected" => OverrideStatus::Rejected,
            "expired" => OverrideStatus::Expired,
            "executed" => OverrideStatus::Executed,
            _ => OverrideStatus::Cancelled,
        },
        current_approver_role: m.current_approver_role,
        approval_chain: chain,
        approval_policy_version: m.approval_policy_version,
        resolved_by: m.resolved_by,
        resolved_by_name: m.resolved_by_name,
        resolved_at: m.resolved_at,
        resolution_notes: m.resolution_notes,
        expires_at: m.expires_at,
        metadata: m.metadata.unwrap_or_default(),
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};
    use sea_orm::{ConnectionTrait, Database, Schema};

    #[tokio::test]
    async fn approved_password_recovery_resets_once_and_rolls_back_on_failure() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        db.execute(backend.build(&schema.create_table_from_entity(OverrideEntity)))
            .await
            .unwrap();
        db.execute_unprepared(
            "CREATE TABLE users (id TEXT PRIMARY KEY, org_id TEXT, status TEXT, is_deleted BOOLEAN,
              password_hash TEXT, failed_login_attempts INTEGER, locked_until TEXT, updated_at TEXT);
             CREATE TABLE user_sessions (user_id TEXT, is_revoked BOOLEAN, is_current BOOLEAN,
              revoked_reason TEXT);"
        ).await.unwrap();
        let repo = OverrideRepoImpl { db };
        let now = Utc::now();
        let mut request: AcademicOverrideRequest = serde_json::from_value(serde_json::json!({
            "id": Uuid::new_v4(), "org_id": Uuid::new_v4(), "entity_type": "user",
            "entity_id": Uuid::new_v4(), "override_type": "password_recovery", "risk_level": "high",
            "reason": "Password recovery", "requested_by": Uuid::new_v4(), "status": "pending",
            "approval_chain": [], "created_at": now, "updated_at": now, "metadata": {}
        }))
        .unwrap();
        override_to_active_model(&request)
            .unwrap()
            .insert(&repo.db)
            .await
            .unwrap();
        let statement = |sql, params| sea_orm::Statement::from_sql_and_values(backend, sql, params);
        repo.db
            .execute(statement(
                "INSERT INTO users VALUES (?, ?, 'active', FALSE, 'old-hash', 3, 'locked', NULL)",
                vec![request.entity_id.into(), request.org_id.into()],
            ))
            .await
            .unwrap();
        repo.db
            .execute(statement(
                "INSERT INTO user_sessions VALUES (?, FALSE, TRUE, NULL)",
                vec![request.entity_id.into()],
            ))
            .await
            .unwrap();
        let reviewer = Uuid::new_v4();
        let ctx = RequestContext {
            tenant_id: request.org_id,
            actor: orbis_domain::iam::actor::Actor::User(reviewer),
            request_id: "password-recovery-test".into(),
            source: orbis_app::context::ActionSource::Api,
            org_unit_path: None,
        };
        request.status = OverrideStatus::Approved;
        request.updated_at = now + Duration::seconds(1);
        let event = DomainEvent::OverrideApproved {
            request_id: request.id,
            org_id: request.org_id,
            approver_id: reviewer,
            timestamp: request.updated_at,
        };
        let save =
            |hash: &str| repo.save_decision(&ctx, &request, now, &event, Some(hash.to_owned()));
        let state = || async {
            let row = repo.db.query_one(statement(
                "SELECT password_hash, is_revoked FROM users JOIN user_sessions ON users.id = user_sessions.user_id",
                vec![],
            )).await.unwrap().unwrap();
            (
                row.try_get::<String>("", "password_hash").unwrap(),
                row.try_get::<bool>("", "is_revoked").unwrap(),
            )
        };
        assert!(save("failed-hash").await.is_err());
        assert_eq!(state().await, ("old-hash".into(), false));
        assert_eq!(
            repo.find_by_id(request.id).await.unwrap().unwrap().status,
            OverrideStatus::Pending
        );

        db_create_audit_table(&repo.db, &schema).await;
        save("new-hash").await.unwrap();
        assert!(save("duplicate-hash").await.is_err());
        assert_eq!(state().await, ("new-hash".into(), true));
        let stored = repo.find_by_id(request.id).await.unwrap().unwrap();
        assert_eq!(stored.status, OverrideStatus::Approved);
        assert_eq!(stored.metadata, serde_json::json!({}));
    }

    async fn db_create_audit_table(db: &DatabaseConnection, schema: &Schema) {
        let table = schema.create_table_from_entity(crate::models::audit_event::Entity);
        db.execute(db.get_database_backend().build(&table))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn submitted_override_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(OverrideEntity).to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let repo = OverrideRepoImpl { db };
        let now = Utc::now();
        let mut request: AcademicOverrideRequest = serde_json::from_value(serde_json::json!({
            "id": Uuid::new_v4(), "org_id": Uuid::new_v4(), "entity_type": "grade",
            "entity_id": Uuid::new_v4(), "override_type": "grade_change", "risk_level": "high",
            "reason": "Correction", "requested_by": Uuid::new_v4(), "status": "pending",
            "approval_chain": [], "created_at": now, "updated_at": now, "metadata": {}
        }))
        .unwrap();
        let ctx = RequestContext {
            tenant_id: request.org_id,
            actor: orbis_domain::iam::actor::Actor::User(request.requested_by),
            request_id: "override-submit-test".into(),
            source: orbis_app::context::ActionSource::Api,
            org_unit_path: None,
        };
        let event = |request: &AcademicOverrideRequest| DomainEvent::OverrideSubmitted {
            request_id: request.id,
            org_id: request.org_id,
            override_type: request.override_type.to_string(),
            requested_by: request.requested_by,
            timestamp: request.created_at,
        };
        repo.submit(&ctx, &request, &event(&request)).await.unwrap();
        assert!(repo.find_by_id(request.id).await.unwrap().is_some());
        repo.db
            .execute(sea_orm::Statement::from_string(
                backend,
                "DROP TABLE audit_events",
            ))
            .await
            .unwrap();
        request.id = Uuid::new_v4();
        assert!(repo.submit(&ctx, &request, &event(&request)).await.is_err());
        assert!(repo.find_by_id(request.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn a_stale_decision_cannot_overwrite_an_intermediate_approval() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(OverrideEntity).to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let repo = OverrideRepoImpl { db };
        let now = Utc::now();
        let mut request: AcademicOverrideRequest = serde_json::from_value(serde_json::json!({
            "id": Uuid::new_v4(), "org_id": Uuid::new_v4(), "entity_type": "grade",
            "entity_id": Uuid::new_v4(), "override_type": "grade_change", "risk_level": "high",
            "reason": "Correction", "requested_by": Uuid::new_v4(), "status": "pending",
            "approval_chain": [], "created_at": now, "updated_at": now, "metadata": {}
        }))
        .unwrap();
        override_to_active_model(&request)
            .unwrap()
            .insert(&repo.db)
            .await
            .unwrap();
        let ctx = RequestContext {
            tenant_id: request.org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "override-decision-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let mut stale = repo.find_by_id(request.id).await.unwrap().unwrap();
        let expected = stale.updated_at;
        request.current_approver_role = Some("org_admin".into());
        request.updated_at = expected + Duration::seconds(1);
        repo.save_decision(
            &ctx,
            &request,
            expected,
            &DomainEvent::OverrideStepDecided {
                request_id: request.id,
                org_id: request.org_id,
                approver_id: request.requested_by,
                decision: "approved".into(),
                timestamp: request.updated_at,
            },
            None,
        )
        .await
        .unwrap();

        stale.status = OverrideStatus::Rejected;
        stale.updated_at = expected + Duration::seconds(2);
        assert!(matches!(
            repo.save_decision(
                &ctx,
                &stale,
                expected,
                &DomainEvent::OverrideRejected {
                    request_id: stale.id,
                    org_id: stale.org_id,
                    rejecter_id: stale.requested_by,
                    reason: "No".into(),
                    timestamp: stale.updated_at,
                },
                None,
            )
            .await,
            Err(DomainError::Conflict(_))
        ));
        repo.db
            .execute(sea_orm::Statement::from_string(
                backend,
                "DROP TABLE audit_events",
            ))
            .await
            .unwrap();
        let mut rejected = request.clone();
        rejected.status = OverrideStatus::Rejected;
        rejected.updated_at += Duration::seconds(1);
        assert!(
            repo.save_decision(
                &ctx,
                &rejected,
                request.updated_at,
                &DomainEvent::OverrideRejected {
                    request_id: rejected.id,
                    org_id: rejected.org_id,
                    rejecter_id: rejected.requested_by,
                    reason: "No".into(),
                    timestamp: rejected.updated_at,
                },
                None,
            )
            .await
            .is_err()
        );
        let stored = repo.find_by_id(request.id).await.unwrap().unwrap();
        assert_eq!(stored.status, OverrideStatus::Pending);
        assert_eq!(stored.current_approver_role.as_deref(), Some("org_admin"));
    }

    #[tokio::test]
    async fn list_filters_before_paginating() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let table = Schema::new(backend).create_table_from_entity(OverrideEntity);
        db.execute(backend.build(&table)).await.unwrap();
        let repo = OverrideRepoImpl { db };
        let org_id = Uuid::new_v4();
        let requester_id = Uuid::new_v4();
        let older_id = Uuid::new_v4();
        let now = Utc::now();

        for (id, status, requester_name, created_at) in [
            (older_id, "pending", "Alice", now - Duration::minutes(2)),
            (
                Uuid::new_v4(),
                "pending",
                "Alice",
                now - Duration::minutes(1),
            ),
            (Uuid::new_v4(), "rejected", "Alice", now),
            (Uuid::new_v4(), "pending", "Bob", now),
        ] {
            let request: AcademicOverrideRequest = serde_json::from_value(serde_json::json!({
                "id": id,
                "org_id": org_id,
                "entity_type": "student",
                "entity_id": Uuid::new_v4(),
                "override_type": "grade_change",
                "risk_level": "high",
                "reason": "Grade correction",
                "requested_by": requester_id,
                "requested_by_name": requester_name,
                "status": status,
                "approval_chain": [],
                "created_at": created_at,
                "updated_at": created_at,
                "metadata": {}
            }))
            .unwrap();
            override_to_active_model(&request)
                .unwrap()
                .insert(&repo.db)
                .await
                .unwrap();
        }

        let page = repo
            .list(
                org_id,
                OverrideRequestFilter {
                    status: Some("pending".into()),
                    search: Some("Alice".into()),
                    requested_by: Some(requester_id),
                    pagination: Some(orbis_domain::queries::filters::PaginationParams {
                        page: Some(2),
                        page_size: Some(1),
                        ..Default::default()
                    }),
                },
            )
            .await
            .unwrap();

        assert_eq!(page.total_count, 2);
        assert_eq!(page.page, 2);
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].id, older_id);
    }
}
