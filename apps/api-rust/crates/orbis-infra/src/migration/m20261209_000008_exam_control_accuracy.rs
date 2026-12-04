use super::sqlite_validate_and_apply;
use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::TransactionTrait;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let duplicate_query = "SELECT exam_schedule_id, teacher_id FROM exam_proctors GROUP BY exam_schedule_id, teacher_id HAVING count(*) > 1";
        let index = "CREATE UNIQUE INDEX IF NOT EXISTS uq_exam_proctors_schedule_employee ON exam_proctors (exam_schedule_id, teacher_id)";
        let schedule_duplicates = "SELECT exam_session_id, section_subject_id FROM exam_schedules GROUP BY exam_session_id, section_subject_id HAVING count(*) > 1";
        let schedule_index = "CREATE UNIQUE INDEX IF NOT EXISTS uq_exam_schedules_session_offering ON exam_schedules (exam_session_id, section_subject_id)";
        let catalog = "UPDATE report_definitions SET name = 'Recorded Grade Absences for Scheduled Subjects', name_ar = 'سجل الغياب المرصود في درجات المواد المجدولة', description = 'Absence flags on grades for subjects scheduled in this exam session; not an exam attendance register', description_ar = 'علامات الغياب في درجات مواد مجدولة بالدورة؛ ليس سجل حضور فعلي لجلسات الاختبار' WHERE code = 'rep.exam.unattended-log' AND is_system = TRUE";
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            return sqlite_validate_and_apply(
                manager,
                &[(duplicate_query, "An employee is assigned more than once to an exam; reconcile proctor duties before migration"), (schedule_duplicates, "A subject offering is scheduled more than once in an exam session; reconcile exam schedules before migration")],
                &[index, schedule_index, catalog],
            ).await;
        }
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared("DO $$ BEGIN IF EXISTS (SELECT exam_schedule_id, teacher_id FROM exam_proctors GROUP BY exam_schedule_id, teacher_id HAVING count(*) > 1) THEN RAISE EXCEPTION 'An employee is assigned more than once to an exam; reconcile proctor duties before migration'; END IF; END $$;").await?;
        txn.execute_unprepared("DO $$ BEGIN IF EXISTS (SELECT exam_session_id, section_subject_id FROM exam_schedules GROUP BY exam_session_id, section_subject_id HAVING count(*) > 1) THEN RAISE EXCEPTION 'A subject offering is scheduled more than once in an exam session; reconcile exam schedules before migration'; END IF; END $$;").await?;
        txn.execute_unprepared(index).await?;
        txn.execute_unprepared(schedule_index).await?;
        txn.execute_unprepared(catalog).await?;
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS uq_exam_proctors_schedule_employee")
            .await?;
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS uq_exam_schedules_session_offering")
            .await?;
        Ok(())
    }
}
