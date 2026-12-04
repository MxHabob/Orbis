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
                &[("SELECT org_id, code FROM period_types GROUP BY org_id, code HAVING count(*) > 1", "Duplicate period type codes exist; reconcile them before migration")],
                &["CREATE UNIQUE INDEX IF NOT EXISTS uq_period_types_org_code ON period_types (org_id, code)"],
            ).await;
        }
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared(
            r#"DO $$
               BEGIN
                 IF EXISTS (
                   SELECT 1 FROM period_types
                   GROUP BY org_id, code HAVING count(*) > 1
                 ) THEN
                   RAISE EXCEPTION 'Duplicate period type codes exist; reconcile them before migration';
                 END IF;
               END $$;
               CREATE UNIQUE INDEX IF NOT EXISTS uq_period_types_org_code
                 ON period_types (org_id, code);"#,
        ).await?;
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared("DROP INDEX IF EXISTS uq_period_types_org_code")
            .await?;
        txn.commit().await
    }
}
