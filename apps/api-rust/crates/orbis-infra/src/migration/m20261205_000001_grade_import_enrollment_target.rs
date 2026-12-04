use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(GradeImportRows::Table)
                    .add_column(ColumnDef::new(GradeImportRows::EnrollmentId).uuid().null())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM grade_import_rows
                       WHERE enrollment_id IS NOT NULL
                     ) THEN
                       RAISE EXCEPTION 'Cannot roll back staged enrollment targets while they are referenced by import rows';
                     END IF;
                   END $$;"#,
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(GradeImportRows::Table)
                    .drop_column(GradeImportRows::EnrollmentId)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum GradeImportRows {
    Table,
    EnrollmentId,
}
