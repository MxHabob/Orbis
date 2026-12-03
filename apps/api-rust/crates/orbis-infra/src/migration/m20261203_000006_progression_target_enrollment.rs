use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if !manager
            .has_column("progression_details", "target_enrollment_id")
            .await?
        {
            if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
                manager.get_connection().execute_unprepared(
                    "ALTER TABLE progression_details ADD COLUMN target_enrollment_id TEXT REFERENCES enrollments(id) ON DELETE SET NULL"
                ).await?;
            } else {
                manager
                    .alter_table(
                        Table::alter()
                            .table(ProgressionDetails::Table)
                            .add_column(
                                ColumnDef::new(ProgressionDetails::TargetEnrollmentId)
                                    .uuid()
                                    .null(),
                            )
                            .to_owned(),
                    )
                    .await?;
            }
        }
        if manager.get_database_backend() == sea_orm::DbBackend::Postgres {
            manager
                .get_connection()
                .execute_unprepared(
                    r#"DO $$
                   BEGIN
                     IF NOT EXISTS (
                       SELECT 1 FROM pg_constraint
                       WHERE conname = 'fk_progression_detail_target_enrollment'
                     ) THEN
                       ALTER TABLE progression_details
                       ADD CONSTRAINT fk_progression_detail_target_enrollment
                       FOREIGN KEY (target_enrollment_id) REFERENCES enrollments(id)
                       ON DELETE SET NULL;
                     END IF;
                   END $$"#,
                )
                .await?;
        }
        manager.get_connection().execute_unprepared(
            "CREATE INDEX IF NOT EXISTS idx_progression_details_target_enrollment ON progression_details (target_enrollment_id) WHERE target_enrollment_id IS NOT NULL"
        ).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Postgres {
            manager.get_connection().execute_unprepared(
                "ALTER TABLE progression_details DROP CONSTRAINT IF EXISTS fk_progression_detail_target_enrollment"
            ).await?;
        }
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS idx_progression_details_target_enrollment")
            .await?;
        if manager
            .has_column("progression_details", "target_enrollment_id")
            .await?
        {
            manager
                .alter_table(
                    Table::alter()
                        .table(ProgressionDetails::Table)
                        .drop_column(ProgressionDetails::TargetEnrollmentId)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}

#[derive(Iden)]
enum ProgressionDetails {
    Table,
    TargetEnrollmentId,
}
