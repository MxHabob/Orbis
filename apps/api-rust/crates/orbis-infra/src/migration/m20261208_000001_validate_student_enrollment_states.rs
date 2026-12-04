use super::ensure_no_rows;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            let rules = [
                (
                    "students",
                    "status",
                    "'active', 'inactive', 'on_leave', 'suspended', 'withdrawn', 'transferred_out', 'graduated', 'expelled'",
                    false,
                ),
                (
                    "students",
                    "standing",
                    "'good_standing', 'good', 'honor_list', 'warning_1', 'warning_2', 'warning_3', 'probation', 'dismissed'",
                    false,
                ),
                (
                    "enrollments",
                    "status",
                    "'active', 'pending_approval', 'on_hold', 'withdrawn', 'transferred', 'completed', 'failed', 'graduated', 'suspended'",
                    false,
                ),
                (
                    "enrollments",
                    "study_mode",
                    "'regular', 'homeschooled', 'auditor', 'visiting', 'distance_learning', 'part_time', 'exchange', 'special_needs'",
                    true,
                ),
            ];
            for (table, column, allowed, nullable) in rules {
                let invalid = if nullable {
                    format!("{column} IS NOT NULL AND {column} NOT IN ({allowed})")
                } else {
                    format!("{column} NOT IN ({allowed})")
                };
                ensure_no_rows(manager, &format!("SELECT id FROM {table} WHERE {invalid}"),
                    &format!("Invalid {table}.{column} values exist; reconcile them before applying the state constraint"),
                ).await?;
            }
            manager
                .get_connection()
                .execute_unprepared(
                    "UPDATE students SET standing = 'good_standing' WHERE standing = 'good'",
                )
                .await?;
            for (table, column, allowed, nullable) in rules {
                let invalid = if nullable {
                    format!("NEW.{column} IS NOT NULL AND NEW.{column} NOT IN ({allowed})")
                } else {
                    format!("NEW.{column} NOT IN ({allowed})")
                };
                for operation in ["INSERT", "UPDATE"] {
                    let name = format!("ck_{table}_{column}_{}", operation.to_lowercase());
                    let statement = format!(
                        "CREATE TRIGGER IF NOT EXISTS {name} BEFORE {operation} ON {table} FOR EACH ROW WHEN {invalid} BEGIN SELECT RAISE(ABORT, 'Invalid {table}.{column}'); END"
                    );
                    manager
                        .get_connection()
                        .execute_unprepared(&statement)
                        .await?;
                }
            }
            return Ok(());
        }
        manager
            .get_connection()
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM students
                       WHERE status NOT IN (
                         'active', 'inactive', 'on_leave', 'suspended', 'withdrawn',
                         'transferred_out', 'graduated', 'expelled'
                       )
                     ) THEN
                       RAISE EXCEPTION 'Invalid students.status values exist; reconcile them before applying the state constraint';
                     END IF;
                     IF EXISTS (
                       SELECT 1 FROM students
                       WHERE standing NOT IN (
                         'good_standing', 'good', 'honor_list', 'warning_1', 'warning_2',
                         'warning_3', 'probation', 'dismissed'
                       )
                     ) THEN
                       RAISE EXCEPTION 'Invalid students.standing values exist; reconcile them before applying the state constraint';
                     END IF;
                     IF EXISTS (
                       SELECT 1 FROM enrollments
                       WHERE status NOT IN (
                         'active', 'pending_approval', 'on_hold', 'withdrawn',
                         'transferred', 'completed', 'failed', 'graduated', 'suspended'
                       )
                     ) THEN
                       RAISE EXCEPTION 'Invalid enrollments.status values exist; reconcile them before applying the state constraint';
                     END IF;
                     IF EXISTS (
                       SELECT 1 FROM enrollments
                       WHERE study_mode IS NOT NULL AND study_mode NOT IN (
                         'regular', 'homeschooled', 'auditor', 'visiting', 'distance_learning',
                         'part_time', 'exchange', 'special_needs'
                       )
                     ) THEN
                       RAISE EXCEPTION 'Invalid enrollments.study_mode values exist; reconcile them before applying the state constraint';
                     END IF;
                   END $$;

                   UPDATE students SET standing = 'good_standing' WHERE standing = 'good';

                   ALTER TABLE students
                     ADD CONSTRAINT ck_students_status_valid CHECK (status IN (
                       'active', 'inactive', 'on_leave', 'suspended', 'withdrawn',
                       'transferred_out', 'graduated', 'expelled'
                     ));
                   ALTER TABLE students
                     ADD CONSTRAINT ck_students_standing_valid CHECK (standing IN (
                       'good_standing', 'honor_list', 'warning_1', 'warning_2',
                       'warning_3', 'probation', 'dismissed'
                     ));
                   ALTER TABLE enrollments
                     ADD CONSTRAINT ck_enrollments_status_valid CHECK (status IN (
                       'active', 'pending_approval', 'on_hold', 'withdrawn',
                       'transferred', 'completed', 'failed', 'graduated', 'suspended'
                     ));
                   ALTER TABLE enrollments
                     ADD CONSTRAINT ck_enrollments_study_mode_valid CHECK (
                       study_mode IS NULL OR study_mode IN (
                         'regular', 'homeschooled', 'auditor', 'visiting', 'distance_learning',
                         'part_time', 'exchange', 'special_needs'
                       )
                     );"#,
            )
            .await
            .map(|_| ())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            for (table, column) in [
                ("students", "status"),
                ("students", "standing"),
                ("enrollments", "status"),
                ("enrollments", "study_mode"),
            ] {
                for operation in ["insert", "update"] {
                    manager
                        .get_connection()
                        .execute_unprepared(&format!(
                            "DROP TRIGGER IF EXISTS ck_{table}_{column}_{operation}"
                        ))
                        .await?;
                }
            }
            return Ok(());
        }
        manager
            .get_connection()
            .execute_unprepared(
                r#"ALTER TABLE enrollments DROP CONSTRAINT IF EXISTS ck_enrollments_study_mode_valid;
                   ALTER TABLE enrollments DROP CONSTRAINT IF EXISTS ck_enrollments_status_valid;
                   ALTER TABLE students DROP CONSTRAINT IF EXISTS ck_students_standing_valid;
                   ALTER TABLE students DROP CONSTRAINT IF EXISTS ck_students_status_valid;"#,
            )
            .await
            .map(|_| ())
    }
}
