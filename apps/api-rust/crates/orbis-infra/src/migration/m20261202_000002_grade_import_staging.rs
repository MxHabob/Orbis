use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(GradeImportRows::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(GradeImportRows::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(GradeImportRows::OrgId).uuid().not_null())
                    .col(ColumnDef::new(GradeImportRows::JobId).uuid().not_null())
                    .col(
                        ColumnDef::new(GradeImportRows::RowNumber)
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(GradeImportRows::StudentNumber)
                            .string_len(128)
                            .not_null(),
                    )
                    .col(ColumnDef::new(GradeImportRows::StudentId).uuid().null())
                    .col(ColumnDef::new(GradeImportRows::Score).decimal().not_null())
                    .col(ColumnDef::new(GradeImportRows::MaxScore).decimal().null())
                    .col(
                        ColumnDef::new(GradeImportRows::IsAbsent)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(GradeImportRows::IsExcused)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(GradeImportRows::IsExempt)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(GradeImportRows::IsDeprived)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(GradeImportRows::Notes).text().null())
                    .col(
                        ColumnDef::new(GradeImportRows::ErrorsJson)
                            .text()
                            .not_null(),
                    )
                    .col(ColumnDef::new(GradeImportRows::GradeId).uuid().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_grade_import_rows_job")
                            .from(GradeImportRows::Table, GradeImportRows::JobId)
                            .to(Jobs::Table, Jobs::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        for statement in [
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_grade_import_rows_job_row ON grade_import_rows (job_id, row_number)",
            "CREATE INDEX IF NOT EXISTS idx_grade_import_rows_org_job ON grade_import_rows (org_id, job_id, row_number)",
        ] {
            manager
                .get_connection()
                .execute_unprepared(statement)
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM jobs
                       WHERE job_type IN ('grades.import', 'grades.secret_import')
                     ) THEN
                       RAISE EXCEPTION 'Cannot roll back grade import staging while grade import jobs exist; export or remove those jobs first';
                     END IF;
                   END $$;"#,
            )
            .await?;
        manager
            .drop_table(
                Table::drop()
                    .table(GradeImportRows::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}

#[derive(DeriveIden)]
enum Jobs {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum GradeImportRows {
    Table,
    Id,
    OrgId,
    JobId,
    RowNumber,
    StudentNumber,
    StudentId,
    Score,
    MaxScore,
    IsAbsent,
    IsExcused,
    IsExempt,
    IsDeprived,
    Notes,
    ErrorsJson,
    GradeId,
}
