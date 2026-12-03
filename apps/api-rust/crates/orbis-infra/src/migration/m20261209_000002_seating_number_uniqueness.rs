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
                ("SELECT id FROM seating_numbers WHERE trim(seating_number) = ''", "Empty seating assignments exist; reconcile them before migration"),
                ("SELECT exam_session_id, trim(seating_number) FROM seating_numbers GROUP BY exam_session_id, trim(seating_number) HAVING count(*) > 1", "Duplicate seating numbers exist; reconcile them before migration"),
                ("SELECT exam_session_id, student_id FROM seating_numbers GROUP BY exam_session_id, student_id HAVING count(*) > 1", "Duplicate seating student assignments exist; reconcile them before migration"),
            ], &[
                "UPDATE seating_numbers SET seating_number = trim(seating_number) WHERE seating_number <> trim(seating_number)",
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_seating_numbers_session_number ON seating_numbers (exam_session_id, trim(seating_number))",
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_seating_numbers_session_student ON seating_numbers (exam_session_id, student_id)",
            ]).await;
        }
        let txn = manager.get_connection().begin().await?;
        txn
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM seating_numbers WHERE btrim(seating_number) = ''
                     ) OR EXISTS (
                       SELECT 1 FROM seating_numbers
                       GROUP BY exam_session_id, btrim(seating_number)
                       HAVING count(*) > 1
                     ) OR EXISTS (
                       SELECT 1 FROM seating_numbers
                       GROUP BY exam_session_id, student_id
                       HAVING count(*) > 1
                     ) THEN
                       RAISE EXCEPTION 'Duplicate or empty seating assignments exist; reconcile them before migration';
                     END IF;
                   END $$;
                   UPDATE seating_numbers SET seating_number = btrim(seating_number)
                     WHERE seating_number <> btrim(seating_number);
                   CREATE UNIQUE INDEX IF NOT EXISTS uq_seating_numbers_session_number
                     ON seating_numbers (exam_session_id, btrim(seating_number));
                   CREATE UNIQUE INDEX IF NOT EXISTS uq_seating_numbers_session_student
                     ON seating_numbers (exam_session_id, student_id);"#,
            )
            .await?;
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared(
            "DROP INDEX IF EXISTS uq_seating_numbers_session_student;
                 DROP INDEX IF EXISTS uq_seating_numbers_session_number;",
        )
        .await?;
        txn.commit().await
    }
}
