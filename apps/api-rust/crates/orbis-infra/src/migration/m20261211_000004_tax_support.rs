use sea_orm::DbBackend;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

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
        let rate_type = if backend == DbBackend::Postgres {
            "NUMERIC(10, 4)"
        } else {
            "REAL"
        };
        let amt_type = if backend == DbBackend::Postgres {
            "NUMERIC(20, 4)"
        } else {
            "REAL"
        };
        let bool_type = if backend == DbBackend::Postgres {
            "BOOLEAN"
        } else {
            "INTEGER"
        };

        // 1. fee_templates tax configuration
        add_column_if_missing(
            manager,
            "fee_templates",
            "tax_rate",
            &format!("{rate_type} NOT NULL DEFAULT 0.0"),
        )
        .await?;
        add_column_if_missing(
            manager,
            "fee_templates",
            "is_tax_inclusive",
            &format!("{bool_type} NOT NULL DEFAULT 0"),
        )
        .await?;

        // 2. student_fees tax breakdown
        let added_subtotal = !manager
            .has_column("student_fees", "subtotal_amount")
            .await?;
        add_column_if_missing(
            manager,
            "student_fees",
            "subtotal_amount",
            &format!("{amt_type} NOT NULL DEFAULT 0.0"),
        )
        .await?;
        add_column_if_missing(
            manager,
            "student_fees",
            "tax_rate",
            &format!("{rate_type} NOT NULL DEFAULT 0.0"),
        )
        .await?;
        add_column_if_missing(
            manager,
            "student_fees",
            "tax_amount",
            &format!("{amt_type} NOT NULL DEFAULT 0.0"),
        )
        .await?;

        if added_subtotal {
            manager
                .get_connection()
                .execute_unprepared(
                    "UPDATE student_fees SET subtotal_amount = net_amount WHERE subtotal_amount = 0;",
                )
                .await?;
        }

        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
