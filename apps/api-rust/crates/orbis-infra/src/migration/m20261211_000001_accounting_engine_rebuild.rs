use sea_orm::DbBackend;
use sea_orm_migration::prelude::*;

use crate::models::{account_balance, cost_center};

#[derive(DeriveMigrationName)]
pub struct Migration;

async fn create_table_from_entity<E>(manager: &SchemaManager<'_>, entity: E) -> Result<(), DbErr>
where
    E: sea_orm::EntityTrait,
{
    let builder = manager.get_database_backend();
    let schema = sea_orm::Schema::new(builder);
    let mut stmt = schema.create_table_from_entity(entity);
    stmt.if_not_exists();
    manager.create_table(stmt).await
}

async fn add_column_if_missing(
    manager: &SchemaManager<'_>,
    table: &str,
    col_name: &str,
    sql_def: &str,
) -> Result<(), DbErr> {
    if !manager.has_column(table, col_name).await? {
        manager
            .get_connection()
            .execute_unprepared(&format!(
                "ALTER TABLE {table} ADD COLUMN {col_name} {sql_def}"
            ))
            .await?;
    }
    Ok(())
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let backend = manager.get_database_backend();
        let conn = manager.get_connection();
        let uuid_type = if backend == DbBackend::Postgres {
            "UUID NULL"
        } else {
            "TEXT NULL"
        };
        let dec_type = if backend == DbBackend::Postgres {
            "NUMERIC(20, 4)"
        } else {
            "REAL"
        };

        // 0. Remove any separate fiscal_years table if present (unified into academic_calendars)
        conn.execute_unprepared("DROP TABLE IF EXISTS fiscal_years;")
            .await?;

        // 1. Create normalized cost_centers and account_balances tables
        create_table_from_entity(manager, cost_center::Entity).await?;
        create_table_from_entity(manager, account_balance::Entity).await?;

        // 2. Clean accounts table: remove legacy JSON balances column, support multi-currency & branch ownership
        if manager.has_column("accounts", "balances").await? {
            conn.execute_unprepared("ALTER TABLE accounts DROP COLUMN balances;")
                .await?;
        }
        add_column_if_missing(
            manager,
            "accounts",
            "allow_multi_currency",
            "BOOLEAN NOT NULL DEFAULT TRUE",
        )
        .await?;
        add_column_if_missing(manager, "accounts", "org_unit_id", uuid_type).await?;
        if backend == DbBackend::Postgres {
            conn.execute_unprepared(
                "ALTER TABLE accounts ALTER COLUMN currency_code DROP NOT NULL;",
            )
            .await?;
        }

        // 3. Unify accounting period & closing on academic_calendars
        add_column_if_missing(manager, "academic_calendars", "closing_entry_id", uuid_type).await?;

        // 4. Update org_units table with branch clearing account
        add_column_if_missing(manager, "org_units", "clearing_account_id", uuid_type).await?;

        // 5. Update journal_entries header (linked to unified calendar & period)
        add_column_if_missing(manager, "journal_entries", "calendar_id", uuid_type).await?;
        add_column_if_missing(manager, "journal_entries", "period_id", uuid_type).await?;
        add_column_if_missing(manager, "journal_entries", "document_type", "TEXT NULL").await?;

        // 6. Update journal_entry_lines for multi-currency, cost centers, and branches
        add_column_if_missing(manager, "journal_entry_lines", "currency_code", "TEXT NULL").await?;
        add_column_if_missing(
            manager,
            "journal_entry_lines",
            "exchange_rate",
            &format!("{dec_type} NOT NULL DEFAULT 1.0"),
        )
        .await?;
        add_column_if_missing(
            manager,
            "journal_entry_lines",
            "base_debit_amount",
            &format!("{dec_type} NOT NULL DEFAULT 0.0"),
        )
        .await?;
        add_column_if_missing(
            manager,
            "journal_entry_lines",
            "base_credit_amount",
            &format!("{dec_type} NOT NULL DEFAULT 0.0"),
        )
        .await?;
        add_column_if_missing(manager, "journal_entry_lines", "org_unit_id", uuid_type).await?;
        add_column_if_missing(manager, "journal_entry_lines", "cost_center_id", uuid_type).await?;
        add_column_if_missing(
            manager,
            "journal_entry_lines",
            "line_index",
            "INTEGER NOT NULL DEFAULT 0",
        )
        .await?;

        // 7. Indexes & uniqueness constraints
        let index_stmts = [
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_cost_centers_org_code ON cost_centers (org_id, code);",
            "CREATE INDEX IF NOT EXISTS idx_cost_centers_org_path ON cost_centers (org_id, path);",
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_account_balances_unique_key ON account_balances (org_id, account_id, balance_key);",
            "CREATE INDEX IF NOT EXISTS idx_account_balances_lookup ON account_balances (org_id, account_id, currency_code);",
            "CREATE INDEX IF NOT EXISTS idx_account_balances_dims ON account_balances (org_id, calendar_id, org_unit_id, cost_center_id);",
            "CREATE INDEX IF NOT EXISTS idx_journal_lines_dims ON journal_entry_lines (account_id, currency_code, org_unit_id, cost_center_id);",
        ];

        for stmt in index_stmts {
            conn.execute_unprepared(stmt).await?;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared("DROP TABLE IF EXISTS account_balances;")
            .await?;
        conn.execute_unprepared("DROP TABLE IF EXISTS cost_centers;")
            .await?;
        Ok(())
    }
}
