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
                ("SELECT section_subject_id, time_slot_id FROM scheduled_lessons GROUP BY section_subject_id, time_slot_id HAVING count(*) > 1", "Conflicting scheduled lessons exist; reconcile them before migration"),
                ("SELECT teacher_id, time_slot_id FROM scheduled_lessons WHERE teacher_id IS NOT NULL GROUP BY teacher_id, time_slot_id HAVING count(*) > 1", "Conflicting teacher lessons exist; reconcile them before migration"),
                ("SELECT room_id, time_slot_id FROM scheduled_lessons WHERE room_id IS NOT NULL GROUP BY room_id, time_slot_id HAVING count(*) > 1", "Conflicting room lessons exist; reconcile them before migration"),
            ], &[
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_lessons_offering_slot ON scheduled_lessons (section_subject_id, time_slot_id)",
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_lessons_teacher_slot ON scheduled_lessons (teacher_id, time_slot_id) WHERE teacher_id IS NOT NULL",
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_lessons_room_slot ON scheduled_lessons (room_id, time_slot_id) WHERE room_id IS NOT NULL",
            ]).await;
        }
        let txn = manager.get_connection().begin().await?;
        txn
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM scheduled_lessons
                       GROUP BY section_subject_id, time_slot_id HAVING count(*) > 1
                     ) OR EXISTS (
                       SELECT 1 FROM scheduled_lessons WHERE teacher_id IS NOT NULL
                       GROUP BY teacher_id, time_slot_id HAVING count(*) > 1
                     ) OR EXISTS (
                       SELECT 1 FROM scheduled_lessons WHERE room_id IS NOT NULL
                       GROUP BY room_id, time_slot_id HAVING count(*) > 1
                     ) THEN
                       RAISE EXCEPTION 'Conflicting scheduled lessons exist; reconcile them before migration';
                     END IF;
                   END $$;
                   CREATE UNIQUE INDEX IF NOT EXISTS uq_lessons_offering_slot
                     ON scheduled_lessons (section_subject_id, time_slot_id);
                   CREATE UNIQUE INDEX IF NOT EXISTS uq_lessons_teacher_slot
                     ON scheduled_lessons (teacher_id, time_slot_id) WHERE teacher_id IS NOT NULL;
                   CREATE UNIQUE INDEX IF NOT EXISTS uq_lessons_room_slot
                     ON scheduled_lessons (room_id, time_slot_id) WHERE room_id IS NOT NULL;"#,
            )
            .await?;
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared(
            "DROP INDEX IF EXISTS uq_lessons_room_slot;
                 DROP INDEX IF EXISTS uq_lessons_teacher_slot;
                 DROP INDEX IF EXISTS uq_lessons_offering_slot;",
        )
        .await?;
        txn.commit().await
    }
}
