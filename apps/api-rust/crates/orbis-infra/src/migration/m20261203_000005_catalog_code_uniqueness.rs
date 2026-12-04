use super::ensure_no_rows;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        ensure_no_rows(manager,
            "SELECT org_id, code FROM report_templates GROUP BY org_id, code HAVING COUNT(*) > 1",
            "Duplicate report template codes exist within an organization; reconcile templates before enabling uniqueness",
        ).await?;
        ensure_no_rows(manager,
            "SELECT org_id, code FROM report_definitions GROUP BY org_id, code HAVING COUNT(*) > 1",
            "Duplicate report definition codes exist within an organization; reconcile definitions before enabling uniqueness",
        ).await?;
        for sql in [
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_report_templates_org_code ON report_templates (org_id, code)",
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_report_definitions_org_code ON report_definitions (org_id, code)",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "DROP INDEX IF EXISTS idx_report_definitions_org_code;\
                 DROP INDEX IF EXISTS idx_report_templates_org_code;",
            )
            .await?;
        Ok(())
    }
}
