use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let (uuid_expression, now_expression) =
            if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
                ("lower(hex(randomblob(16)))", "CURRENT_TIMESTAMP")
            } else {
                ("gen_random_uuid()", "CURRENT_TIMESTAMP")
            };
        let statement = format!(
            "INSERT INTO role_permissions (id, role_id, org_id, resource, action, condition, created_at) \
             SELECT {uuid_expression}, r.id, r.org_id, 'grade', 'approve', NULL, {now_expression} \
             FROM roles r \
             WHERE r.id IN ('org_admin', 'principal') \
               AND NOT EXISTS ( \
                   SELECT 1 FROM role_permissions rp \
                   WHERE rp.role_id = r.id AND rp.org_id = r.org_id \
                     AND rp.resource = 'grade' AND rp.action = 'approve' \
               )"
        );
        manager
            .get_connection()
            .execute_unprepared(&statement)
            .await
            .map(|_| ())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "DELETE FROM role_permissions \
                 WHERE resource = 'grade' AND action = 'approve' \
                   AND role_id IN ('org_admin', 'principal')",
            )
            .await
            .map(|_| ())
    }
}
