use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if !manager
            .has_column("live_session_participants", "connection_sid")
            .await?
        {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("live_session_participants"))
                        .add_column(ColumnDef::new(Alias::new("connection_sid")).string().null())
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("live_session_participants"))
                    .drop_column(Alias::new("connection_sid"))
                    .to_owned(),
            )
            .await
    }
}
