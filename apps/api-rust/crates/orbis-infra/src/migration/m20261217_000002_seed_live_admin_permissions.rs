use crate::models::{group, group_permission, organization, role_permission};
use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};
use sea_orm_migration::prelude::*;
use uuid::Uuid;

#[derive(DeriveMigrationName)]
pub struct Migration;

const LIVE_PERMISSIONS: [(&str, &str); 3] = [
    ("live", "session:read"),
    ("live", "session:manage"),
    ("live", "session:join"),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let now = Utc::now();

        let orgs = organization::Entity::find().all(db).await?;
        for org in orgs {
            for role_id in ["org_admin", "super_admin"] {
                let existing = role_permission::Entity::find()
                    .filter(role_permission::Column::OrgId.eq(org.id))
                    .filter(role_permission::Column::RoleId.eq(role_id))
                    .filter(role_permission::Column::Resource.eq("live"))
                    .all(db)
                    .await?;

                for (resource, action) in LIVE_PERMISSIONS {
                    let already_present = existing
                        .iter()
                        .any(|rp| rp.resource == resource && rp.action == action);
                    if !already_present {
                        role_permission::ActiveModel {
                            id: Set(Uuid::new_v4()),
                            role_id: Set(role_id.to_string()),
                            org_id: Set(org.id),
                            resource: Set(resource.to_string()),
                            action: Set(action.to_string()),
                            condition: Set(None),
                            created_at: Set(now),
                        }
                        .insert(db)
                        .await?;
                    }
                }
            }

            let sys_groups = group::Entity::find()
                .filter(group::Column::OrgId.eq(org.id))
                .filter(group::Column::IsSystem.eq(true))
                .all(db)
                .await?;

            for grp in sys_groups {
                let existing_gp = group_permission::Entity::find()
                    .filter(group_permission::Column::OrgId.eq(org.id))
                    .filter(group_permission::Column::GroupId.eq(grp.id))
                    .all(db)
                    .await?;

                let is_admin_group = existing_gp
                    .iter()
                    .any(|gp| gp.permission == "organization:write");
                if !is_admin_group {
                    continue;
                }

                for (resource, action) in LIVE_PERMISSIONS {
                    let full_perm = format!("{resource}:{action}");
                    let already_present = existing_gp.iter().any(|gp| gp.permission == full_perm);
                    if !already_present {
                        group_permission::ActiveModel {
                            id: Set(Uuid::new_v4()),
                            org_id: Set(org.id),
                            group_id: Set(grp.id),
                            permission: Set(full_perm),
                            created_at: Set(now),
                        }
                        .insert(db)
                        .await?;
                    }
                }
            }
        }

        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
