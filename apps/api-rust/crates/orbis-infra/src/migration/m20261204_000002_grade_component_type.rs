use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if !manager.has_column("grades", "component_type").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("grades"))
                        .add_column(ColumnDef::new(Alias::new("component_type")).string().null())
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.has_column("grades", "component_type").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("grades"))
                        .drop_column(Alias::new("component_type"))
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}
