use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "CREATE INDEX IF NOT EXISTS idx_jobs_event_dispatch_pending \
                 ON jobs (scheduled_at, created_at) \
                 WHERE job_type = 'event.dispatch' AND status = 'pending'; \
                 CREATE INDEX IF NOT EXISTS idx_jobs_event_dispatch_processing \
                 ON jobs (started_at) \
                 WHERE job_type = 'event.dispatch' AND status = 'processing'; \
                 CREATE INDEX IF NOT EXISTS idx_jobs_event_dispatch_completed \
                 ON jobs (completed_at) \
                 WHERE job_type = 'event.dispatch' AND status = 'completed';",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "DROP INDEX IF EXISTS idx_jobs_event_dispatch_completed; \
                 DROP INDEX IF EXISTS idx_jobs_event_dispatch_processing; \
                 DROP INDEX IF EXISTS idx_jobs_event_dispatch_pending;",
            )
            .await?;
        Ok(())
    }
}
