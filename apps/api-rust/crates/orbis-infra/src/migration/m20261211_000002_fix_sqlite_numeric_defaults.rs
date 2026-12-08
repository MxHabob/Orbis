use sea_orm::DbBackend;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() != DbBackend::Sqlite {
            return Ok(());
        }
        let conn = manager.get_connection();
        if manager
            .has_column("journal_entry_lines", "exchange_rate")
            .await?
        {
            conn.execute_unprepared(
                "UPDATE journal_entry_lines
                 SET exchange_rate = CAST(exchange_rate AS REAL),
                     base_debit_amount = CAST(base_debit_amount AS REAL),
                     base_credit_amount = CAST(base_credit_amount AS REAL)
                 WHERE typeof(exchange_rate) = 'integer'
                    OR typeof(base_debit_amount) = 'integer'
                    OR typeof(base_credit_amount) = 'integer';",
            )
            .await?;
        }
        if manager
            .has_column("journal_entries", "exchange_rate")
            .await?
        {
            conn.execute_unprepared(
                "UPDATE journal_entries
                 SET exchange_rate = CAST(exchange_rate AS REAL),
                     amount = CAST(amount AS REAL),
                     base_amount = CAST(base_amount AS REAL)
                 WHERE typeof(exchange_rate) = 'integer'
                    OR typeof(amount) = 'integer'
                    OR typeof(base_amount) = 'integer';",
            )
            .await?;
        }
        if manager.has_column("exchange_rates", "rate").await? {
            conn.execute_unprepared(
                "UPDATE exchange_rates
                 SET rate = CAST(rate AS REAL)
                 WHERE typeof(rate) = 'integer';",
            )
            .await?;
        }
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
