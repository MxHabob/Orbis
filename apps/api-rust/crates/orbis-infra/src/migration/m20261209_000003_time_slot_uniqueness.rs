use super::sqlite_validate_and_apply;
use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::TransactionTrait;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            return sqlite_validate_and_apply(manager,
                &[("SELECT period_id, day_of_week, slot_index FROM time_slots GROUP BY period_id, day_of_week, slot_index HAVING count(*) > 1", "Duplicate time slots exist; reconcile them before migration")],
                &["CREATE UNIQUE INDEX IF NOT EXISTS uq_time_slots_period_day_index ON time_slots (period_id, day_of_week, slot_index)"],
            ).await;
        }
        let txn = manager.get_connection().begin().await?;
        txn
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM time_slots
                       GROUP BY period_id, day_of_week, slot_index
                       HAVING count(*) > 1
                     ) THEN
                       RAISE EXCEPTION 'Duplicate time slots exist; reconcile them before migration';
                     END IF;
                   END $$;
                   CREATE UNIQUE INDEX IF NOT EXISTS uq_time_slots_period_day_index
                     ON time_slots (period_id, day_of_week, slot_index);"#,
            )
            .await?;
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared("DROP INDEX IF EXISTS uq_time_slots_period_day_index")
            .await?;
        txn.commit().await
    }
}
