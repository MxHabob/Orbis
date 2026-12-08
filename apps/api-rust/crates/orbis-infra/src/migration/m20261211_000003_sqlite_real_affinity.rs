use sea_orm::{ConnectionTrait, DbBackend, Statement};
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

        // In SQLite, columns declared as NUMERIC/DECIMAL coerce `1.0` to INTEGER `1`,
        // which breaks sqlx decoding into Option<f64> / Decimal.
        // Rebuild `journal_entry_lines` with REAL columns if any numeric column has NUMERIC/DECIMAL affinity.
        let cols = conn
            .query_all(Statement::from_string(
                DbBackend::Sqlite,
                "PRAGMA table_info('journal_entry_lines')".to_string(),
            ))
            .await?;

        let needs_rebuild = cols.iter().any(|row| {
            let name: String = row.try_get("", "name").unwrap_or_default();
            let col_type: String = row
                .try_get::<String>("", "type")
                .unwrap_or_default()
                .to_ascii_uppercase();
            matches!(
                name.as_str(),
                "debit_amount"
                    | "credit_amount"
                    | "exchange_rate"
                    | "base_debit_amount"
                    | "base_credit_amount"
            ) && (col_type.contains("NUMERIC") || col_type.contains("DECIMAL"))
        });

        if needs_rebuild {
            conn.execute_unprepared(
                "CREATE TABLE journal_entry_lines__real_fix (
                    id BLOB NOT NULL PRIMARY KEY,
                    journal_entry_id BLOB NOT NULL,
                    account_id BLOB NOT NULL,
                    debit_amount REAL NOT NULL DEFAULT 0.0,
                    credit_amount REAL NOT NULL DEFAULT 0.0,
                    currency_code TEXT NULL,
                    exchange_rate REAL NOT NULL DEFAULT 1.0,
                    base_debit_amount REAL NOT NULL DEFAULT 0.0,
                    base_credit_amount REAL NOT NULL DEFAULT 0.0,
                    org_unit_id BLOB NULL,
                    cost_center_id BLOB NULL,
                    line_index INTEGER NOT NULL DEFAULT 0,
                    description TEXT NULL,
                    entity_type TEXT NULL,
                    entity_id BLOB NULL
                );
                INSERT INTO journal_entry_lines__real_fix (
                    id, journal_entry_id, account_id,
                    debit_amount, credit_amount, currency_code,
                    exchange_rate, base_debit_amount, base_credit_amount,
                    org_unit_id, cost_center_id, line_index,
                    description, entity_type, entity_id
                )
                SELECT
                    id, journal_entry_id, account_id,
                    CAST(COALESCE(debit_amount, 0.0) AS REAL),
                    CAST(COALESCE(credit_amount, 0.0) AS REAL),
                    currency_code,
                    CAST(COALESCE(exchange_rate, 1.0) AS REAL),
                    CAST(COALESCE(base_debit_amount, 0.0) AS REAL),
                    CAST(COALESCE(base_credit_amount, 0.0) AS REAL),
                    org_unit_id, cost_center_id, COALESCE(line_index, 0),
                    description, entity_type, entity_id
                FROM journal_entry_lines;
                DROP TABLE journal_entry_lines;
                ALTER TABLE journal_entry_lines__real_fix RENAME TO journal_entry_lines;
                CREATE INDEX IF NOT EXISTS idx_jel_entry_id ON journal_entry_lines (journal_entry_id);
                CREATE INDEX IF NOT EXISTS idx_jel_account_id ON journal_entry_lines (account_id);
                CREATE INDEX IF NOT EXISTS idx_jel_cost_center_id ON journal_entry_lines (cost_center_id);",
            )
            .await?;
        }

        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
