use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use orbis_domain::entities::group::{Group, GroupDetail, GroupMemberInfo, UserGroupMembership};
use orbis_domain::errors::DomainError;
use orbis_domain::iam::permission::Permission;

use crate::context::RequestContext;
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::repositories::GroupRepository;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGroupInput {
    pub name: String,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGroupInput {
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub permissions: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkAssignGroupInput {
    pub group_id: Uuid,
    pub user_ids: Vec<Uuid>,
}

pub struct GroupService {
    pub group_repo: Arc<dyn GroupRepository>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
}

impl GroupService {
    async fn group_for_ctx(&self, ctx: &RequestContext, id: Uuid) -> Result<Group, DomainError> {
        self.group_repo
            .find_by_id(id)
            .await?
            .filter(|group| group.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound(format!("Group {id} not found")))
    }

    pub fn new(
        group_repo: Arc<dyn GroupRepository>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            group_repo,
            permission_checker,
        }
    }

    /// Create a new User Group
    pub async fn create_group(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        input: CreateGroupInput,
    ) -> Result<GroupDetail, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupWrite)
            .await?;
        if org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Organization not found".into()));
        }

        let trimmed_name = input.name.trim().to_string();
        if trimmed_name.is_empty() {
            return Err(DomainError::Validation("Group name cannot be empty".into()));
        }

        if self
            .group_repo
            .find_by_name(org_id, &trimmed_name)
            .await?
            .is_some()
        {
            return Err(DomainError::Conflict(format!(
                "Group '{}' already exists",
                trimmed_name
            )));
        }

        let group_id = Uuid::new_v4();
        let now = Utc::now();

        let group = Group {
            id: group_id,
            org_id,
            name: trimmed_name.clone(),
            name_ar: input.name_ar,
            description: input.description,
            is_system: false,
            status: "active".to_string(),
            created_by: ctx.user_id(),
            updated_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
        };

        self.group_repo
            .save_with_permissions(ctx, &group, Some(&input.permissions))
            .await?;

        let detail = self
            .group_repo
            .find_detail_by_id(group_id)
            .await?
            .ok_or_else(|| DomainError::Internal("Failed to load created group".into()))?;

        Ok(detail)
    }

    /// Update Group details and permissions
    pub async fn update_group(
        &self,
        ctx: &RequestContext,
        group_id: Uuid,
        input: UpdateGroupInput,
    ) -> Result<GroupDetail, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupWrite)
            .await?;

        let mut group = self.group_for_ctx(ctx, group_id).await?;

        let now = Utc::now();

        if let Some(name) = input.name {
            let trimmed = name.trim().to_string();
            if !trimmed.is_empty() {
                group.name = trimmed;
            }
        }
        if let Some(name_ar) = input.name_ar {
            group.name_ar = Some(name_ar);
        }
        if let Some(desc) = input.description {
            group.description = Some(desc);
        }
        if let Some(status) = input.status {
            group.status = status;
        }
        group.updated_at = now;

        self.group_repo
            .save_with_permissions(ctx, &group, input.permissions.as_deref())
            .await?;

        let detail = self
            .group_repo
            .find_detail_by_id(group_id)
            .await?
            .ok_or_else(|| DomainError::Internal("Failed to load updated group".into()))?;

        Ok(detail)
    }

    /// Delete a User Group
    pub async fn delete_group(
        &self,
        ctx: &RequestContext,
        group_id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupDelete)
            .await?;

        let group = self.group_for_ctx(ctx, group_id).await?;

        if group.is_system {
            return Err(DomainError::Forbidden(
                "Cannot delete system default group".into(),
            ));
        }

        self.group_repo.delete(ctx, group_id).await?;

        Ok(())
    }

    /// List all Groups for an organization
    pub async fn list_groups(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
    ) -> Result<Vec<GroupDetail>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupRead)
            .await?;
        if org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Organization not found".into()));
        }
        self.group_repo.list_by_org(org_id).await
    }

    /// Get Group detail by ID
    pub async fn get_group(
        &self,
        ctx: &RequestContext,
        group_id: Uuid,
    ) -> Result<Option<GroupDetail>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupRead)
            .await?;
        let detail = self.group_repo.find_detail_by_id(group_id).await?;
        Ok(detail.filter(|detail| detail.group.org_id == ctx.tenant_id))
    }

    /// Get members of a Group
    pub async fn get_group_members(
        &self,
        ctx: &RequestContext,
        group_id: Uuid,
    ) -> Result<Vec<GroupMemberInfo>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupRead)
            .await?;
        self.group_for_ctx(ctx, group_id).await?;
        self.group_repo.get_members(group_id).await
    }

    /// Add a user to a Group
    pub async fn add_member(
        &self,
        ctx: &RequestContext,
        group_id: Uuid,
        user_id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupAssign)
            .await?;

        let group = self.group_for_ctx(ctx, group_id).await?;

        let now = Utc::now();
        let membership = UserGroupMembership {
            id: Uuid::new_v4(),
            org_id: group.org_id,
            user_id,
            group_id,
            created_at: now,
        };

        self.group_repo.add_member(ctx, &membership).await?;

        Ok(())
    }

    /// Remove a user from a Group
    pub async fn remove_member(
        &self,
        ctx: &RequestContext,
        group_id: Uuid,
        user_id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupAssign)
            .await?;

        self.group_for_ctx(ctx, group_id).await?;
        self.group_repo
            .remove_member(ctx, user_id, group_id)
            .await?;

        Ok(())
    }

    /// Bulk assign multiple users to a Group (10, 50, 500+ users)
    pub async fn bulk_assign_group(
        &self,
        ctx: &RequestContext,
        input: BulkAssignGroupInput,
    ) -> Result<u64, DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupAssign)
            .await?;

        let group = self.group_for_ctx(ctx, input.group_id).await?;

        let now = Utc::now();
        let memberships: Vec<UserGroupMembership> = input
            .user_ids
            .into_iter()
            .map(|uid| UserGroupMembership {
                id: Uuid::new_v4(),
                org_id: group.org_id,
                user_id: uid,
                group_id: group.id,
                created_at: now,
            })
            .collect();

        let assigned_count = self.group_repo.bulk_add_members(ctx, &memberships).await?;
        Ok(assigned_count)
    }

    /// Set permissions for a Group
    pub async fn set_permissions(
        &self,
        ctx: &RequestContext,
        group_id: Uuid,
        permissions: Vec<String>,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::GroupWrite)
            .await?;

        self.group_for_ctx(ctx, group_id).await?;

        self.group_repo
            .set_group_permissions(ctx, group_id, &permissions)
            .await?;
        Ok(())
    }
}
