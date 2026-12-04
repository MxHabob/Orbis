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
                &[("SELECT org_id, base_currency_id, target_currency_id, effective_date FROM exchange_rates GROUP BY org_id, base_currency_id, target_currency_id, effective_date HAVING count(*) > 1", "Duplicate exchange rates at the same effective time exist; reconcile them before migration")],
                &["CREATE UNIQUE INDEX IF NOT EXISTS uq_exchange_rates_org_pair_effective ON exchange_rates (org_id, base_currency_id, target_currency_id, effective_date)"],
            ).await;
        }
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared(
            r#"DO $$
               BEGIN
                 IF EXISTS (
                   SELECT 1 FROM exchange_rates
                   GROUP BY org_id, base_currency_id, target_currency_id, effective_date
                   HAVING count(*) > 1
                 ) THEN
                   RAISE EXCEPTION 'Duplicate exchange rates at the same effective time exist; reconcile them before migration';
                 END IF;
               END $$;
               CREATE UNIQUE INDEX IF NOT EXISTS uq_exchange_rates_org_pair_effective
                 ON exchange_rates (org_id, base_currency_id, target_currency_id, effective_date);"#,
        )
        .await?;
        txn.commit().await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let txn = manager.get_connection().begin().await?;
        txn.execute_unprepared("DROP INDEX IF EXISTS uq_exchange_rates_org_pair_effective")
            .await?;
        txn.commit().await
    }
}
