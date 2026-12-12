use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "UPDATE enrollments
                 SET status = 'withdrawn',
                     withdrawn_at = COALESCE(withdrawn_at, CURRENT_TIMESTAMP),
                     withdrawal_reason = COALESCE(
                         NULLIF(TRIM(withdrawal_reason), ''),
                         'Student status withdrawn'
                     ),
                     updated_at = CURRENT_TIMESTAMP
                 WHERE status IN ('active', 'pending_approval', 'on_hold', 'suspended')
                   AND EXISTS (
                       SELECT 1
                       FROM students
                       WHERE students.id = enrollments.student_id
                         AND students.org_id = enrollments.org_id
                         AND students.status = 'withdrawn'
                   )",
            )
            .await
            .map(|_| ())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database, Statement};

    #[tokio::test]
    async fn existing_withdrawn_students_have_open_enrollments_closed() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE students (id TEXT PRIMARY KEY, org_id TEXT, status TEXT);
             CREATE TABLE enrollments (
                 id TEXT PRIMARY KEY,
                 org_id TEXT,
                 student_id TEXT,
                 status TEXT,
                 withdrawn_at TEXT,
                 withdrawal_reason TEXT,
                 updated_at TEXT
             );
             INSERT INTO students VALUES ('withdrawn', 'school', 'withdrawn');
             INSERT INTO students VALUES ('active', 'school', 'active');
             INSERT INTO enrollments VALUES
                 ('open', 'school', 'withdrawn', 'active', NULL, NULL, 'old');
             INSERT INTO enrollments VALUES
                 ('pending', 'school', 'withdrawn', 'pending_approval', NULL, 'reason', 'old');
             INSERT INTO enrollments VALUES
                 ('finished', 'school', 'withdrawn', 'completed', NULL, NULL, 'old');
             INSERT INTO enrollments VALUES
                 ('active-student', 'school', 'active', 'active', NULL, NULL, 'old');",
        )
        .await
        .unwrap();

        Migration.up(&SchemaManager::new(&db)).await.unwrap();

        for id in ["open", "pending"] {
            let row = db
                .query_one(Statement::from_string(
                    db.get_database_backend(),
                    format!("SELECT status, withdrawn_at FROM enrollments WHERE id = '{id}'"),
                ))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(row.try_get::<String>("", "status").unwrap(), "withdrawn");
            assert!(
                row.try_get::<Option<String>>("", "withdrawn_at")
                    .unwrap()
                    .is_some()
            );
        }

        let reason = db
            .query_one(Statement::from_string(
                db.get_database_backend(),
                "SELECT withdrawal_reason FROM enrollments WHERE id = 'open'",
            ))
            .await
            .unwrap()
            .unwrap()
            .try_get::<String>("", "withdrawal_reason")
            .unwrap();
        assert_eq!(reason, "Student status withdrawn");
        let preserved_reason = db
            .query_one(Statement::from_string(
                db.get_database_backend(),
                "SELECT withdrawal_reason FROM enrollments WHERE id = 'pending'",
            ))
            .await
            .unwrap()
            .unwrap()
            .try_get::<String>("", "withdrawal_reason")
            .unwrap();
        assert_eq!(preserved_reason, "reason");

        for (id, expected_status) in [("finished", "completed"), ("active-student", "active")] {
            let status = db
                .query_one(Statement::from_string(
                    db.get_database_backend(),
                    format!("SELECT status FROM enrollments WHERE id = '{id}'"),
                ))
                .await
                .unwrap()
                .unwrap()
                .try_get::<String>("", "status")
                .unwrap();
            assert_eq!(status, expected_status);
        }
    }
}
