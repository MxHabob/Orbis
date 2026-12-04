use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if !manager.has_column("accounts", "entity_type").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(Accounts::Table)
                        .add_column(ColumnDef::new(Accounts::EntityType).string().null())
                        .to_owned(),
                )
                .await?;
        }
        if !manager.has_column("accounts", "entity_id").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(Accounts::Table)
                        .add_column(ColumnDef::new(Accounts::EntityId).uuid().null())
                        .to_owned(),
                )
                .await?;
        }
        let student_key = if manager.get_database_backend() == sea_orm::DatabaseBackend::Sqlite {
            "CASE WHEN typeof(s.id) = 'blob' THEN HEX(s.id) ELSE UPPER(REPLACE(CAST(s.id AS TEXT), '-', '')) END"
        } else {
            "UPPER(REPLACE(CAST(s.id AS TEXT), '-', ''))"
        };
        manager
            .get_connection()
            .execute_unprepared(&format!(
                "UPDATE accounts AS a
                 SET entity_type = 'student', entity_id = s.id
                 FROM students AS s
                 WHERE a.org_id = s.org_id AND a.entity_id IS NULL
                   AND UPPER(a.code) LIKE '%-STU-' || ({student_key})"
            ))
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Accounts::Table)
                    .drop_column(Accounts::EntityId)
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Accounts::Table)
                    .drop_column(Accounts::EntityType)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum Accounts {
    Table,
    EntityType,
    EntityId,
}
