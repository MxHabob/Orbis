use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();

        if !manager.has_column("subjects", "default_scheme_id").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("subjects"))
                        .add_column(
                            ColumnDef::new(Alias::new("default_scheme_id"))
                                .uuid()
                                .null(),
                        )
                        .to_owned(),
                )
                .await?;
        }

        db.execute_unprepared(
            "CREATE INDEX IF NOT EXISTS idx_subjects_default_scheme
             ON subjects (default_scheme_id);",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("DROP INDEX IF EXISTS idx_subjects_default_scheme;")
            .await?;

        if manager.has_column("subjects", "default_scheme_id").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("subjects"))
                        .drop_column(Alias::new("default_scheme_id"))
                        .to_owned(),
                )
                .await?;
        }

        Ok(())
    }
}
