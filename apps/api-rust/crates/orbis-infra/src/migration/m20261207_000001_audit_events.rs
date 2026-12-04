use sea_orm_migration::prelude::*;

use crate::models::audit_event;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let schema = sea_orm::Schema::new(manager.get_database_backend());
        let mut table = schema.create_table_from_entity(audit_event::Entity);
        table.if_not_exists();
        manager.create_table(table).await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_audit_events_org_created")
                    .table(audit_event::Entity)
                    .col(audit_event::Column::OrgId)
                    .col(audit_event::Column::CreatedAt)
                    .if_not_exists()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_audit_events_entity_created")
                    .table(audit_event::Entity)
                    .col(audit_event::Column::OrgId)
                    .col(audit_event::Column::EntityType)
                    .col(audit_event::Column::EntityId)
                    .col(audit_event::Column::CreatedAt)
                    .if_not_exists()
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (SELECT 1 FROM audit_events) THEN
                       RAISE EXCEPTION 'Cannot remove audit_events while immutable audit history exists';
                     END IF;
                   END $$;"#,
            )
            .await?;
        manager
            .drop_table(
                Table::drop()
                    .table(audit_event::Entity)
                    .if_exists()
                    .to_owned(),
            )
            .await
    }
}
