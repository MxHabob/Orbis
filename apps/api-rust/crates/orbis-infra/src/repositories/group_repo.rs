use async_trait::async_trait;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};
use std::collections::HashSet;
use uuid::Uuid;

use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::GroupRepository;
use orbis_domain::entities::group::{Group, GroupDetail, GroupMemberInfo, UserGroupMembership};
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;

use crate::models::group::{self, Entity as GroupEntity};
use crate::models::group_permission::{self, Entity as GroupPermissionEntity};
use crate::models::person::Entity as PersonEntity;
use crate::models::user::Entity as UserEntity;
use crate::models::user_group_membership::{self, Entity as UserGroupMembershipEntity};

pub struct GroupRepoImpl {
    pub db: DatabaseConnection,
}

impl GroupRepoImpl {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    fn model_to_group(m: group::Model) -> Group {
        Group {
            id: m.id,
            org_id: m.org_id,
            name: m.name,
            name_ar: m.name_ar,
            description: m.description,
            is_system: m.is_system,
            status: m.status,
            created_by: m.created_by,
            updated_by: m.updated_by,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }
    }

    async fn validate_membership_targets(
        &self,
        org_id: Uuid,
        group_id: Uuid,
        user_ids: &[Uuid],
    ) -> Result<(), DomainError> {
        let group_exists = GroupEntity::find_by_id(group_id)
            .filter(group::Column::OrgId.eq(org_id))
            .one(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some();
        if !group_exists {
            return Err(DomainError::NotFound("Group not found".into()));
        }
        let distinct: HashSet<Uuid> = user_ids.iter().copied().collect();
        for chunk in distinct.iter().copied().collect::<Vec<_>>().chunks(500) {
            let count = UserEntity::find()
                .filter(crate::models::user::Column::OrgId.eq(org_id))
                .filter(crate::models::user::Column::Id.is_in(chunk.to_vec()))
                .count(&self.db)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if count != chunk.len() as u64 {
                return Err(DomainError::NotFound(
                    "User not found in organization".into(),
                ));
            }
        }
        Ok(())
    }
}

#[async_trait]
impl GroupRepository for GroupRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Group>, DomainError> {
        let model = GroupEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(Self::model_to_group))
    }

    async fn find_by_name(&self, org_id: Uuid, name: &str) -> Result<Option<Group>, DomainError> {
        let model = GroupEntity::find()
            .filter(group::Column::OrgId.eq(org_id))
            .filter(group::Column::Name.eq(name))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(Self::model_to_group))
    }

    async fn find_detail_by_id(&self, id: Uuid) -> Result<Option<GroupDetail>, DomainError> {
        let group_model = match GroupEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
        {
            Some(m) => m,
            None => return Ok(None),
        };

        let member_count = UserGroupMembershipEntity::find()
            .filter(user_group_membership::Column::GroupId.eq(id))
            .count(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))? as usize;

        let permissions = GroupPermissionEntity::find()
            .filter(group_permission::Column::GroupId.eq(id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .into_iter()
            .map(|p| p.permission)
            .collect();

        Ok(Some(GroupDetail {
            group: Self::model_to_group(group_model),
            member_count,
            permissions,
        }))
    }

    async fn list_by_org(&self, org_id: Uuid) -> Result<Vec<GroupDetail>, DomainError> {
        let groups = GroupEntity::find()
            .filter(group::Column::OrgId.eq(org_id))
            .order_by_asc(group::Column::Name)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let mut results = Vec::new();
        for g in groups {
            let member_count = UserGroupMembershipEntity::find()
                .filter(user_group_membership::Column::GroupId.eq(g.id))
                .count(&self.db)
                .await
                .unwrap_or(0) as usize;

            let permissions = GroupPermissionEntity::find()
                .filter(group_permission::Column::GroupId.eq(g.id))
                .all(&self.db)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|p| p.permission)
                .collect();

            results.push(GroupDetail {
                group: Self::model_to_group(g),
                member_count,
                permissions,
            });
        }

        Ok(results)
    }

    async fn save_with_permissions(
        &self,
        ctx: &RequestContext,
        group: &Group,
        permissions: Option<&[String]>,
    ) -> Result<(), DomainError> {
        if group.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Group not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let existing = GroupEntity::find_by_id(group.id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if existing
            .as_ref()
            .is_some_and(|stored| stored.org_id != ctx.tenant_id)
        {
            return Err(DomainError::NotFound("Group not found".into()));
        }
        let active_model = group::ActiveModel {
            id: Set(group.id),
            org_id: Set(group.org_id),
            name: Set(group.name.clone()),
            name_ar: Set(group.name_ar.clone()),
            description: Set(group.description.clone()),
            is_system: Set(group.is_system),
            status: Set(group.status.clone()),
            created_by: Set(group.created_by),
            updated_by: Set(group.updated_by),
            created_at: Set(group.created_at),
            updated_at: Set(group.updated_at),
        };

        if existing.is_some() {
            active_model
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        } else {
            active_model
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }

        if let Some(permissions) = permissions {
            GroupPermissionEntity::delete_many()
                .filter(group_permission::Column::OrgId.eq(ctx.tenant_id))
                .filter(group_permission::Column::GroupId.eq(group.id))
                .exec(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let now = chrono::Utc::now();
            let mut unique = HashSet::new();
            for permission in permissions {
                if !unique.insert(permission) {
                    continue;
                }
                group_permission::ActiveModel {
                    id: Set(Uuid::new_v4()),
                    org_id: Set(ctx.tenant_id),
                    group_id: Set(group.id),
                    permission: Set(permission.clone()),
                    created_at: Set(now),
                }
                .insert(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            }
        }
        let event = if existing.is_some() {
            DomainEvent::GroupUpdated {
                group_id: group.id,
                org_id: ctx.tenant_id,
                timestamp: group.updated_at,
            }
        } else {
            DomainEvent::GroupCreated {
                group_id: group.id,
                org_id: ctx.tenant_id,
                name: group.name.clone(),
                timestamp: group.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            ctx.tenant_id,
            "group",
            Some(group.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let group = GroupEntity::find_by_id(id)
            .filter(group::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Group not found".into()))?;
        if group.is_system {
            return Err(DomainError::Forbidden(
                "Cannot delete system default group".into(),
            ));
        }
        UserGroupMembershipEntity::delete_many()
            .filter(user_group_membership::Column::GroupId.eq(id))
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;

        GroupPermissionEntity::delete_many()
            .filter(group_permission::Column::GroupId.eq(id))
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;

        GroupEntity::delete_by_id(id)
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::GroupDeleted {
                group_id: id,
                org_id: ctx.tenant_id,
                timestamp: chrono::Utc::now(),
            },
            ctx.tenant_id,
            "group",
            Some(id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    // --- Membership Operations ---

    async fn get_members(&self, group_id: Uuid) -> Result<Vec<GroupMemberInfo>, DomainError> {
        let memberships = UserGroupMembershipEntity::find()
            .filter(user_group_membership::Column::GroupId.eq(group_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let mut members = Vec::new();
        for m in memberships {
            if let Ok(Some(user_model)) = UserEntity::find_by_id(m.user_id).one(&self.db).await {
                let person = PersonEntity::find_by_id(user_model.person_id)
                    .one(&self.db)
                    .await
                    .ok()
                    .flatten();

                let (full_name, full_name_ar, avatar_url, phone) = match person {
                    Some(p) => (
                        p.first_name.clone() + " " + &p.last_name,
                        p.first_name_ar
                            .clone()
                            .map(|f| f + " " + &p.last_name_ar.clone().unwrap_or_default()),
                        p.avatar_url,
                        p.phone,
                    ),
                    None => ("User".into(), None, None, None),
                };

                members.push(GroupMemberInfo {
                    user_id: user_model.id,
                    person_id: user_model.person_id,
                    full_name,
                    full_name_ar,
                    email: user_model.email,
                    phone,
                    avatar_url,
                    user_status: user_model.status,
                    joined_at: m.created_at,
                });
            }
        }

        Ok(members)
    }

    async fn get_user_groups(&self, user_id: Uuid) -> Result<Vec<Group>, DomainError> {
        let memberships = UserGroupMembershipEntity::find()
            .filter(user_group_membership::Column::UserId.eq(user_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let group_ids: Vec<Uuid> = memberships.into_iter().map(|m| m.group_id).collect();
        if group_ids.is_empty() {
            return Ok(vec![]);
        }

        let models = GroupEntity::find()
            .filter(group::Column::Id.is_in(group_ids))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(Self::model_to_group).collect())
    }

    async fn add_member(
        &self,
        ctx: &RequestContext,
        membership: &UserGroupMembership,
    ) -> Result<(), DomainError> {
        if membership.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Group not found".into()));
        }
        self.validate_membership_targets(
            membership.org_id,
            membership.group_id,
            &[membership.user_id],
        )
        .await?;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let existing = UserGroupMembershipEntity::find()
            .filter(user_group_membership::Column::OrgId.eq(ctx.tenant_id))
            .filter(user_group_membership::Column::UserId.eq(membership.user_id))
            .filter(user_group_membership::Column::GroupId.eq(membership.group_id))
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        if existing.is_none() {
            let active_model = user_group_membership::ActiveModel {
                id: Set(membership.id),
                org_id: Set(membership.org_id),
                user_id: Set(membership.user_id),
                group_id: Set(membership.group_id),
                created_at: Set(membership.created_at),
            };
            active_model
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            super::domain_event_persistence::insert_event(
                &txn,
                ctx,
                &DomainEvent::UserGroupAssigned {
                    user_id: membership.user_id,
                    group_id: membership.group_id,
                    org_id: ctx.tenant_id,
                    timestamp: membership.created_at,
                },
                ctx.tenant_id,
                "group",
                Some(membership.group_id),
                None,
            )
            .await?;
        }
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn remove_member(
        &self,
        ctx: &RequestContext,
        user_id: Uuid,
        group_id: Uuid,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if GroupEntity::find_by_id(group_id)
            .filter(group::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_none()
        {
            return Err(DomainError::NotFound("Group not found".into()));
        }
        let deleted = UserGroupMembershipEntity::delete_many()
            .filter(user_group_membership::Column::OrgId.eq(ctx.tenant_id))
            .filter(user_group_membership::Column::UserId.eq(user_id))
            .filter(user_group_membership::Column::GroupId.eq(group_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected > 0 {
            super::domain_event_persistence::insert_event(
                &txn,
                ctx,
                &DomainEvent::UserGroupRemoved {
                    user_id,
                    group_id,
                    org_id: ctx.tenant_id,
                    timestamp: chrono::Utc::now(),
                },
                ctx.tenant_id,
                "group",
                Some(group_id),
                None,
            )
            .await?;
        }
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn bulk_add_members(
        &self,
        ctx: &RequestContext,
        memberships: &[UserGroupMembership],
    ) -> Result<u64, DomainError> {
        let Some(first) = memberships.first() else {
            return Ok(0);
        };
        if first.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Group not found".into()));
        }
        if memberships
            .iter()
            .any(|m| m.org_id != first.org_id || m.group_id != first.group_id)
        {
            return Err(DomainError::Validation(
                "Bulk memberships must target one organization and group".into(),
            ));
        }
        let user_ids: HashSet<Uuid> = memberships.iter().map(|m| m.user_id).collect();
        self.validate_membership_targets(
            first.org_id,
            first.group_id,
            &user_ids.iter().copied().collect::<Vec<_>>(),
        )
        .await?;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let mut existing = HashSet::new();
        for chunk in user_ids.iter().copied().collect::<Vec<_>>().chunks(500) {
            existing.extend(
                UserGroupMembershipEntity::find()
                    .filter(user_group_membership::Column::OrgId.eq(first.org_id))
                    .filter(user_group_membership::Column::GroupId.eq(first.group_id))
                    .filter(user_group_membership::Column::UserId.is_in(chunk.to_vec()))
                    .all(&txn)
                    .await
                    .map_err(|error| DomainError::Internal(error.to_string()))?
                    .into_iter()
                    .map(|membership| membership.user_id),
            );
        }
        let mut pending = HashSet::new();
        let mut to_insert = Vec::new();
        for membership in memberships {
            if !existing.contains(&membership.user_id) && pending.insert(membership.user_id) {
                to_insert.push(user_group_membership::ActiveModel {
                    id: Set(membership.id),
                    org_id: Set(membership.org_id),
                    user_id: Set(membership.user_id),
                    group_id: Set(membership.group_id),
                    created_at: Set(membership.created_at),
                });
            }
        }
        let count = to_insert.len() as u64;
        for chunk in to_insert.chunks(500) {
            UserGroupMembershipEntity::insert_many(chunk.to_vec())
                .exec(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
        }
        if count > 0 {
            super::domain_event_persistence::insert_event(
                &txn,
                ctx,
                &DomainEvent::GroupMembersAssigned {
                    group_id: first.group_id,
                    org_id: ctx.tenant_id,
                    count,
                    timestamp: chrono::Utc::now(),
                },
                ctx.tenant_id,
                "group",
                Some(first.group_id),
                None,
            )
            .await?;
        }
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(count)
    }

    async fn is_member(&self, user_id: Uuid, group_id: Uuid) -> Result<bool, DomainError> {
        let existing = UserGroupMembershipEntity::find()
            .filter(user_group_membership::Column::UserId.eq(user_id))
            .filter(user_group_membership::Column::GroupId.eq(group_id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(existing.is_some())
    }

    // --- Permissions Operations ---

    async fn get_group_permissions(&self, group_id: Uuid) -> Result<Vec<String>, DomainError> {
        let perms = GroupPermissionEntity::find()
            .filter(group_permission::Column::GroupId.eq(group_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(perms.into_iter().map(|p| p.permission).collect())
    }

    async fn set_group_permissions(
        &self,
        ctx: &RequestContext,
        group_id: Uuid,
        permissions: &[String],
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if GroupEntity::find_by_id(group_id)
            .filter(group::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_none()
        {
            return Err(DomainError::NotFound("Group not found".into()));
        }
        GroupPermissionEntity::delete_many()
            .filter(group_permission::Column::GroupId.eq(group_id))
            .filter(group_permission::Column::OrgId.eq(ctx.tenant_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let now = chrono::Utc::now();
        let mut unique = HashSet::new();
        for perm in permissions {
            if !unique.insert(perm) {
                continue;
            }
            let active_model = group_permission::ActiveModel {
                id: Set(Uuid::new_v4()),
                org_id: Set(ctx.tenant_id),
                group_id: Set(group_id),
                permission: Set(perm.clone()),
                created_at: Set(now),
            };
            active_model
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }

        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::GroupUpdated {
                group_id,
                org_id: ctx.tenant_id,
                timestamp: now,
            },
            ctx.tenant_id,
            "group",
            Some(group_id),
            None,
        )
        .await?;

        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn get_user_group_permissions(&self, user_id: Uuid) -> Result<Vec<String>, DomainError> {
        let memberships = UserGroupMembershipEntity::find()
            .filter(user_group_membership::Column::UserId.eq(user_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let group_ids: Vec<Uuid> = memberships.into_iter().map(|m| m.group_id).collect();
        if group_ids.is_empty() {
            return Ok(vec![]);
        }

        let perms = GroupPermissionEntity::find()
            .filter(group_permission::Column::GroupId.is_in(group_ids))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let mut list: Vec<String> = perms.into_iter().map(|p| p.permission).collect();
        list.sort();
        list.dedup();
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_app::context::ActionSource;
    use orbis_domain::iam::actor::Actor;
    use sea_orm::{ConnectionTrait, Database, Schema, Statement};

    #[tokio::test]
    async fn group_permissions_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        db.execute(Statement::from_string(
            backend,
            "CREATE TABLE organizations (id TEXT PRIMARY KEY)",
        ))
        .await
        .unwrap();
        for table in [
            schema.create_table_from_entity(GroupEntity).to_owned(),
            schema
                .create_table_from_entity(GroupPermissionEntity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let org_id = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO organizations (id) VALUES (?)",
            [org_id.into()],
        ))
        .await
        .unwrap();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: Actor::System,
            request_id: "group-audit".into(),
            source: ActionSource::System,
            org_unit_path: None,
        };
        let now = chrono::Utc::now();
        let mut group = Group {
            id: Uuid::new_v4(),
            org_id,
            name: "Reviewers".into(),
            name_ar: None,
            description: None,
            is_system: false,
            status: "active".into(),
            created_by: None,
            updated_by: None,
            created_at: now,
            updated_at: now,
        };
        let repo = GroupRepoImpl { db };
        repo.save_with_permissions(&ctx, &group, Some(&["group:read".into()]))
            .await
            .unwrap();
        assert_eq!(
            repo.get_group_permissions(group.id).await.unwrap(),
            vec!["group:read"]
        );
        repo.db
            .execute(Statement::from_string(backend, "DROP TABLE audit_events"))
            .await
            .unwrap();
        group.name = "Changed".into();
        assert!(
            repo.save_with_permissions(&ctx, &group, Some(&["group:write".into()]))
                .await
                .is_err()
        );
        assert_eq!(
            repo.find_by_id(group.id).await.unwrap().unwrap().name,
            "Reviewers"
        );
        assert_eq!(
            repo.get_group_permissions(group.id).await.unwrap(),
            vec!["group:read"]
        );
        assert!(repo.delete(&ctx, group.id).await.is_err());
        assert!(repo.find_by_id(group.id).await.unwrap().is_some());
        assert_eq!(
            repo.get_group_permissions(group.id).await.unwrap(),
            vec!["group:read"]
        );
    }

    #[tokio::test]
    async fn group_membership_rejects_foreign_user_and_deduplicates_bulk_input() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        db.execute(Statement::from_string(
            backend,
            "CREATE TABLE organizations (id TEXT PRIMARY KEY)",
        ))
        .await
        .unwrap();
        db.execute(Statement::from_string(
            backend,
            "CREATE TABLE persons (id TEXT PRIMARY KEY)",
        ))
        .await
        .unwrap();
        for table in [
            schema.create_table_from_entity(UserEntity).to_owned(),
            schema.create_table_from_entity(GroupEntity).to_owned(),
            schema
                .create_table_from_entity(UserGroupMembershipEntity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let org_id = Uuid::new_v4();
        let foreign_org = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let second_user = Uuid::new_v4();
        let foreign_user = Uuid::new_v4();
        for id in [org_id, foreign_org] {
            db.execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO organizations (id) VALUES (?)",
                [id.into()],
            ))
            .await
            .unwrap();
        }
        for (id, org) in [
            (user_id, org_id),
            (second_user, org_id),
            (foreign_user, foreign_org),
        ] {
            let person_id = Uuid::new_v4();
            db.execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO persons (id) VALUES (?)",
                [person_id.into()],
            ))
            .await
            .unwrap();
            UserEntity::insert(crate::models::user::ActiveModel {
                id: Set(id),
                person_id: Set(person_id),
                org_id: Set(org),
                email: Set(None),
                is_email_verified: Set(false),
                phone: Set(None),
                is_phone_verified: Set(false),
                password_hash: Set(None),
                is_mfa_enabled: Set(false),
                status: Set("active".into()),
                login_count: Set(0),
                failed_login_attempts: Set(0),
                locked_until: Set(None),
                is_deleted: Set(false),
                created_by: Set(None),
                updated_by: Set(None),
                created_at: Set(chrono::Utc::now()),
                updated_at: Set(chrono::Utc::now()),
            })
            .exec(&db)
            .await
            .unwrap();
        }
        let now = chrono::Utc::now();
        let group_id = Uuid::new_v4();
        GroupEntity::insert(group::ActiveModel {
            id: Set(group_id),
            org_id: Set(org_id),
            name: Set("Reviewers".into()),
            name_ar: Set(None),
            description: Set(None),
            is_system: Set(false),
            status: Set("active".into()),
            created_by: Set(None),
            updated_by: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        })
        .exec(&db)
        .await
        .unwrap();
        let repo = GroupRepoImpl { db };
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: Actor::System,
            request_id: "group-membership-audit".into(),
            source: ActionSource::System,
            org_unit_path: None,
        };
        let foreign = UserGroupMembership {
            id: Uuid::new_v4(),
            org_id,
            user_id: foreign_user,
            group_id,
            created_at: now,
        };
        assert!(repo.add_member(&ctx, &foreign).await.is_err());
        let valid = UserGroupMembership {
            id: Uuid::new_v4(),
            user_id,
            ..foreign
        };
        assert_eq!(
            repo.bulk_add_members(&ctx, &[valid.clone(), valid.clone()])
                .await
                .unwrap(),
            1
        );
        assert_eq!(repo.bulk_add_members(&ctx, &[valid]).await.unwrap(), 0);
        repo.db
            .execute(Statement::from_string(backend, "DROP TABLE audit_events"))
            .await
            .unwrap();
        assert!(repo.remove_member(&ctx, user_id, group_id).await.is_err());
        assert!(repo.is_member(user_id, group_id).await.unwrap());
        let additional = UserGroupMembership {
            id: Uuid::new_v4(),
            org_id,
            user_id: second_user,
            group_id,
            created_at: now,
        };
        assert!(repo.add_member(&ctx, &additional).await.is_err());
        assert!(!repo.is_member(second_user, group_id).await.unwrap());
    }
}
