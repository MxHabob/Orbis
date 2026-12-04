use super::sqlite_validate_and_apply;
use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::TransactionTrait;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            return sqlite_validate_and_apply(manager, &[
                ("SELECT id FROM secret_numbers WHERE trim(secret_number) = ''", "Empty secret assignments exist; reconcile them before migration"),
                ("SELECT exam_schedule_id, trim(secret_number) FROM secret_numbers GROUP BY exam_schedule_id, trim(secret_number) HAVING count(*) > 1", "Duplicate secret numbers exist; reconcile them before migration"),
                ("SELECT exam_schedule_id, student_id FROM secret_numbers GROUP BY exam_schedule_id, student_id HAVING count(*) > 1", "Duplicate secret student assignments exist; reconcile them before migration"),
            ], &[
                "UPDATE secret_numbers SET secret_number = trim(secret_number) WHERE secret_number <> trim(secret_number)",
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_schedule_number ON secret_numbers (exam_schedule_id, trim(secret_number))",
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_schedule_student ON secret_numbers (exam_schedule_id, student_id)",
            ]).await;
        }
        let txn = manager.get_connection().begin().await?;
        txn
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM secret_numbers
                       WHERE btrim(secret_number) = ''
                     ) OR EXISTS (
                       SELECT 1 FROM secret_numbers
                       GROUP BY exam_schedule_id, btrim(secret_number)
                       HAVING count(*) > 1
                     ) OR EXISTS (
                       SELECT 1 FROM secret_numbers
                       GROUP BY exam_schedule_id, student_id
                       HAVING count(*) > 1
                     ) THEN
                       RAISE EXCEPTION 'Duplicate or empty secret assignments exist; reconcile them before migration';
                     END IF;
                   END $$;
                   UPDATE secret_numbers SET secret_number = btrim(secret_number)
                     WHERE secret_number <> btrim(secret_number);
                   CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_schedule_number
                     ON secret_numbers (exam_schedule_id, btrim(secret_number));
                   CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_schedule_student
                     ON secret_numbers (exam_schedule_id, student_id);"#,
            )
            .await?;
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared(
            "DROP INDEX IF EXISTS uq_secret_numbers_schedule_student;
                 DROP INDEX IF EXISTS uq_secret_numbers_schedule_number;",
        )
        .await?;
        txn.commit().await
    }
}
