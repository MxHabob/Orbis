use super::ensure_no_rows;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            for (query, message) in [
                (
                    "SELECT a.id FROM attendances a LEFT JOIN students s ON s.id = a.student_id WHERE s.id IS NULL OR (a.org_id IS NOT NULL AND a.org_id <> s.org_id)",
                    "Attendance tenant ownership is missing or inconsistent; reconcile records before migration",
                ),
                (
                    "SELECT a.id FROM attendances a JOIN students s ON s.id = a.student_id LEFT JOIN sections sec ON sec.id = a.section_id WHERE a.section_id IS NOT NULL AND (sec.id IS NULL OR sec.org_id <> s.org_id)",
                    "Attendance section ownership is inconsistent; reconcile records before migration",
                ),
                (
                    "SELECT a.id FROM attendances a JOIN students s ON s.id = a.student_id LEFT JOIN section_subjects offering ON offering.id = a.section_subject_id WHERE a.section_subject_id IS NOT NULL AND (offering.id IS NULL OR offering.org_id <> s.org_id)",
                    "Attendance subject ownership is inconsistent; reconcile records before migration",
                ),
            ] {
                ensure_no_rows(manager, query, message).await?;
            }
            manager.get_connection().execute_unprepared(
                "UPDATE attendances SET org_id = (SELECT org_id FROM students WHERE students.id = attendances.student_id) WHERE org_id IS NULL"
            ).await?;
            for operation in ["INSERT", "UPDATE"] {
                manager.get_connection().execute_unprepared(&format!(
                    "CREATE TRIGGER IF NOT EXISTS ck_attendances_org_{} BEFORE {operation} ON attendances FOR EACH ROW WHEN NEW.org_id IS NULL BEGIN SELECT RAISE(ABORT, 'Attendance organization is required'); END",
                    operation.to_lowercase()
                )).await?;
            }
            manager.get_connection().execute_unprepared(
                "CREATE INDEX IF NOT EXISTS idx_attendances_org_section_date ON attendances (org_id, section_id, attendance_date)"
            ).await?;
            return Ok(());
        }
        manager
            .get_connection()
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM attendances a
                       LEFT JOIN students s ON s.id = a.student_id
                       WHERE s.id IS NULL
                          OR (a.org_id IS NOT NULL AND a.org_id <> s.org_id)
                     ) THEN
                       RAISE EXCEPTION 'Attendance tenant ownership is missing or inconsistent; reconcile records before migration';
                     END IF;
                     IF EXISTS (
                       SELECT 1 FROM attendances a
                       JOIN students s ON s.id = a.student_id
                       LEFT JOIN sections sec ON sec.id = a.section_id
                       WHERE a.section_id IS NOT NULL
                         AND (sec.id IS NULL OR sec.org_id <> s.org_id)
                     ) THEN
                       RAISE EXCEPTION 'Attendance section ownership is inconsistent; reconcile records before migration';
                     END IF;
                     IF EXISTS (
                       SELECT 1 FROM attendances a
                       JOIN students s ON s.id = a.student_id
                       LEFT JOIN section_subjects offering ON offering.id = a.section_subject_id
                       WHERE a.section_subject_id IS NOT NULL
                         AND (offering.id IS NULL OR offering.org_id <> s.org_id)
                     ) THEN
                       RAISE EXCEPTION 'Attendance subject ownership is inconsistent; reconcile records before migration';
                     END IF;
                   END $$;
                   UPDATE attendances a SET org_id = s.org_id
                   FROM students s WHERE a.student_id = s.id AND a.org_id IS NULL;
                   ALTER TABLE attendances ALTER COLUMN org_id SET NOT NULL;
                   CREATE INDEX IF NOT EXISTS idx_attendances_org_section_date
                     ON attendances (org_id, section_id, attendance_date);"#,
            )
            .await
            .map(|_| ())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            for operation in ["insert", "update"] {
                manager
                    .get_connection()
                    .execute_unprepared(&format!(
                        "DROP TRIGGER IF EXISTS ck_attendances_org_{operation}"
                    ))
                    .await?;
            }
            manager
                .get_connection()
                .execute_unprepared("DROP INDEX IF EXISTS idx_attendances_org_section_date")
                .await?;
            return Ok(());
        }
        manager
            .get_connection()
            .execute_unprepared(
                "DROP INDEX IF EXISTS idx_attendances_org_section_date; \
                 ALTER TABLE attendances ALTER COLUMN org_id DROP NOT NULL;",
            )
            .await
            .map(|_| ())
    }
}
