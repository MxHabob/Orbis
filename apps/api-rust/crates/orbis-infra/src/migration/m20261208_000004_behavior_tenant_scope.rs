use super::ensure_no_rows;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            ensure_no_rows(manager,
                "SELECT b.id FROM behavior_records b LEFT JOIN students s ON s.id = b.student_id WHERE s.id IS NULL OR b.org_id <> s.org_id",
                "Behavior record tenant ownership is inconsistent; reconcile records before migration",
            ).await?;
            manager.get_connection().execute_unprepared(
                "CREATE INDEX IF NOT EXISTS idx_behavior_records_org_student ON behavior_records (org_id, student_id)"
            ).await?;
            return Ok(());
        }
        manager
            .get_connection()
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM behavior_records b
                       LEFT JOIN students s ON s.id = b.student_id
                       WHERE s.id IS NULL OR b.org_id <> s.org_id
                     ) THEN
                       RAISE EXCEPTION 'Behavior record tenant ownership is inconsistent; reconcile records before migration';
                     END IF;
                   END $$;
                   CREATE INDEX IF NOT EXISTS idx_behavior_records_org_student
                     ON behavior_records (org_id, student_id);"#,
            )
            .await
            .map(|_| ())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS idx_behavior_records_org_student")
            .await
            .map(|_| ())
    }
}
