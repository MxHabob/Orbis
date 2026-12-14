use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{DbBackend, TransactionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let backend = manager.get_database_backend();
        let txn = manager.get_connection().begin().await?;
        if backend == DbBackend::Sqlite {
            apply_sqlite(&txn).await?;
        } else {
            apply_postgres(&txn).await?;
        }
        txn.commit().await
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}

async fn apply_sqlite(txn: &sea_orm_migration::sea_orm::DatabaseTransaction) -> Result<(), DbErr> {
    let stmts = [
        // 1. Backfill exam_session_id and org_id on any legacy schedule-scoped rows
        "UPDATE secret_numbers
         SET exam_session_id = (
             SELECT sch.exam_session_id
             FROM exam_schedules sch
             WHERE sch.id = secret_numbers.exam_schedule_id
         )
         WHERE exam_session_id IS NULL AND exam_schedule_id IS NOT NULL",
        "UPDATE secret_numbers
         SET org_id = (
             SELECT es.org_id
             FROM exam_sessions es
             WHERE es.id = secret_numbers.exam_session_id
         )
         WHERE org_id IS NULL AND exam_session_id IS NOT NULL",
        // 2. Repoint any recorded grades from redundant schedule-scoped rows to the canonical row per (exam_session_id, student_id)
        "UPDATE grades
         SET secret_number_id = (
             SELECT COALESCE(
                 (SELECT s2.id FROM secret_numbers s2
                  WHERE s2.exam_session_id = s_cur.exam_session_id
                    AND s2.student_id = s_cur.student_id
                    AND s2.exam_schedule_id IS NULL
                  LIMIT 1),
                 (SELECT s3.id FROM secret_numbers s3
                  WHERE s3.exam_session_id = s_cur.exam_session_id
                    AND s3.student_id = s_cur.student_id
                  ORDER BY s3.is_delivered DESC, s3.created_at ASC, s3.id ASC
                  LIMIT 1)
             )
             FROM secret_numbers s_cur
             WHERE s_cur.id = grades.secret_number_id
         )
         WHERE secret_number_id IN (
             SELECT s1.id FROM secret_numbers s1
             WHERE s1.exam_session_id IS NOT NULL
               AND s1.id <> COALESCE(
                   (SELECT s2.id FROM secret_numbers s2
                    WHERE s2.exam_session_id = s1.exam_session_id
                      AND s2.student_id = s1.student_id
                      AND s2.exam_schedule_id IS NULL
                    LIMIT 1),
                   (SELECT s3.id FROM secret_numbers s3
                    WHERE s3.exam_session_id = s1.exam_session_id
                      AND s3.student_id = s1.student_id
                    ORDER BY s3.is_delivered DESC, s3.created_at ASC, s3.id ASC
                    LIMIT 1)
               )
         )",
        // 3. Delete redundant per-schedule duplicates for the same (exam_session_id, student_id)
        "DELETE FROM secret_numbers
         WHERE exam_session_id IS NOT NULL
           AND id <> COALESCE(
               (SELECT s2.id FROM secret_numbers s2
                WHERE s2.exam_session_id = secret_numbers.exam_session_id
                  AND s2.student_id = secret_numbers.student_id
                  AND s2.exam_schedule_id IS NULL
                LIMIT 1),
               (SELECT s3.id FROM secret_numbers s3
                WHERE s3.exam_session_id = secret_numbers.exam_session_id
                  AND s3.student_id = secret_numbers.student_id
                ORDER BY s3.is_delivered DESC, s3.created_at ASC, s3.id ASC
                LIMIT 1)
           )",
        // 4. Normalize all remaining secret_numbers to session-wide (exam_schedule_id = NULL)
        "DROP INDEX IF EXISTS uq_secret_numbers_schedule_number",
        "DROP INDEX IF EXISTS uq_secret_numbers_schedule_student",
        "DROP INDEX IF EXISTS idx_secret_numbers_schedule_number",
        "DROP INDEX IF EXISTS uq_secret_numbers_session_number",
        "DROP INDEX IF EXISTS uq_secret_numbers_session_student",
        "UPDATE secret_numbers SET secret_number = trim(secret_number) WHERE secret_number <> trim(secret_number)",
        "UPDATE secret_numbers SET exam_schedule_id = NULL WHERE exam_schedule_id IS NOT NULL",
        // 5. Enforce session-wide uniqueness
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_number
         ON secret_numbers (exam_session_id, trim(secret_number))
         WHERE exam_session_id IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_student
         ON secret_numbers (exam_session_id, student_id)
         WHERE exam_session_id IS NOT NULL",
    ];
    for stmt in stmts {
        txn.execute_unprepared(stmt).await?;
    }
    Ok(())
}

async fn apply_postgres(
    txn: &sea_orm_migration::sea_orm::DatabaseTransaction,
) -> Result<(), DbErr> {
    let stmts = [
        "UPDATE secret_numbers sec
         SET exam_session_id = sch.exam_session_id
         FROM exam_schedules sch
         WHERE sec.exam_schedule_id = sch.id AND sec.exam_session_id IS NULL",
        "UPDATE secret_numbers sec
         SET org_id = es.org_id
         FROM exam_sessions es
         WHERE sec.exam_session_id = es.id AND sec.org_id IS NULL",
        "WITH canonical AS (
             SELECT DISTINCT ON (exam_session_id, student_id)
                 id AS keep_id,
                 exam_session_id,
                 student_id
             FROM secret_numbers
             WHERE exam_session_id IS NOT NULL
             ORDER BY exam_session_id, student_id, (exam_schedule_id IS NULL) DESC, is_delivered DESC, created_at ASC, id ASC
         ),
         dups AS (
             SELECT s.id AS old_id, c.keep_id
             FROM secret_numbers s
             JOIN canonical c
               ON c.exam_session_id = s.exam_session_id
              AND c.student_id = s.student_id
             WHERE s.id <> c.keep_id
         )
         UPDATE grades g
         SET secret_number_id = d.keep_id
         FROM dups d
         WHERE g.secret_number_id = d.old_id",
        "WITH canonical AS (
             SELECT DISTINCT ON (exam_session_id, student_id)
                 id AS keep_id,
                 exam_session_id,
                 student_id
             FROM secret_numbers
             WHERE exam_session_id IS NOT NULL
             ORDER BY exam_session_id, student_id, (exam_schedule_id IS NULL) DESC, is_delivered DESC, created_at ASC, id ASC
         )
         DELETE FROM secret_numbers s
         USING canonical c
         WHERE s.exam_session_id = c.exam_session_id
           AND s.student_id = c.student_id
           AND s.id <> c.keep_id",
        "DROP INDEX IF EXISTS uq_secret_numbers_schedule_number",
        "DROP INDEX IF EXISTS uq_secret_numbers_schedule_student",
        "DROP INDEX IF EXISTS idx_secret_numbers_schedule_number",
        "DROP INDEX IF EXISTS uq_secret_numbers_session_number",
        "DROP INDEX IF EXISTS uq_secret_numbers_session_student",
        "UPDATE secret_numbers SET secret_number = btrim(secret_number) WHERE secret_number <> btrim(secret_number)",
        "UPDATE secret_numbers SET exam_schedule_id = NULL WHERE exam_schedule_id IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_number
         ON secret_numbers (exam_session_id, btrim(secret_number))
         WHERE exam_session_id IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_student
         ON secret_numbers (exam_session_id, student_id)
         WHERE exam_session_id IS NOT NULL",
    ];
    for stmt in stmts {
        txn.execute_unprepared(stmt).await?;
    }
    Ok(())
}
