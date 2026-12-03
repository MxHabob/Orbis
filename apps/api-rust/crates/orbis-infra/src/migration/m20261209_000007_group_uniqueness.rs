use super::sqlite_validate_and_apply;
use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::TransactionTrait;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            return sqlite_validate_and_apply(manager, &[
                ("SELECT org_id, name FROM groups GROUP BY org_id, name HAVING count(*) > 1", "Duplicate group names exist within an organization; reconcile them before migration"),
                ("SELECT org_id, user_id, group_id FROM user_group_memberships GROUP BY org_id, user_id, group_id HAVING count(*) > 1", "Duplicate group memberships exist; reconcile them before migration"),
                ("SELECT org_id, group_id, permission FROM group_permissions GROUP BY org_id, group_id, permission HAVING count(*) > 1", "Duplicate group permissions exist; reconcile them before migration"),
            ], &[
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_groups_org_name ON groups (org_id, name)",
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_group_membership_org_user_group ON user_group_memberships (org_id, user_id, group_id)",
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_group_permission_org_group_permission ON group_permissions (org_id, group_id, permission)",
            ]).await;
        }
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared(
            r#"DO $$
               BEGIN
                 IF EXISTS (SELECT 1 FROM groups GROUP BY org_id, name HAVING count(*) > 1) THEN
                   RAISE EXCEPTION 'Duplicate group names exist within an organization; reconcile them before migration';
                 END IF;
                 IF EXISTS (SELECT 1 FROM user_group_memberships GROUP BY org_id, user_id, group_id HAVING count(*) > 1) THEN
                   RAISE EXCEPTION 'Duplicate group memberships exist; reconcile them before migration';
                 END IF;
                 IF EXISTS (SELECT 1 FROM group_permissions GROUP BY org_id, group_id, permission HAVING count(*) > 1) THEN
                   RAISE EXCEPTION 'Duplicate group permissions exist; reconcile them before migration';
                 END IF;
               END $$;
               CREATE UNIQUE INDEX IF NOT EXISTS uq_groups_org_name ON groups (org_id, name);
               CREATE UNIQUE INDEX IF NOT EXISTS uq_group_membership_org_user_group ON user_group_memberships (org_id, user_id, group_id);
               CREATE UNIQUE INDEX IF NOT EXISTS uq_group_permission_org_group_permission ON group_permissions (org_id, group_id, permission);"#,
        )
        .await?;
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared(
            "DROP INDEX IF EXISTS uq_group_permission_org_group_permission; \
             DROP INDEX IF EXISTS uq_group_membership_org_user_group; \
             DROP INDEX IF EXISTS uq_groups_org_name;",
        )
        .await?;
        txn.commit().await
    }
}
