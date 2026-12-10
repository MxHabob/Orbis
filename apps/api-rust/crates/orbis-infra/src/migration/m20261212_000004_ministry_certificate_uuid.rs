use sea_orm::{ConnectionTrait, DbBackend, Statement, TransactionTrait};
use sea_orm_migration::prelude::*;
use uuid::Uuid;

use crate::repositories::template_catalog::YEMEN_PREPRINTED_CERTIFICATE;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        if db.get_database_backend() != DbBackend::Sqlite {
            return Ok(());
        }

        let tx = db.begin().await?;
        let rows = tx.query_all(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "SELECT id FROM report_templates WHERE code = $1 AND typeof(id) = 'text' AND length(id) = 32",
            [YEMEN_PREPRINTED_CERTIFICATE.into()],
        )).await?;

        if !rows.is_empty() {
            tx.execute_unprepared("PRAGMA defer_foreign_keys = ON")
                .await?;
        }
        for row in rows {
            let old_id: String = row.try_get("", "id")?;
            let id = Uuid::parse_str(&old_id).map_err(|error| {
                DbErr::Custom(format!("Invalid ministry certificate UUID: {error}"))
            })?;

            for (table, column) in [
                ("report_templates", "id"),
                ("report_templates", "master_template_id"),
                ("report_template_versions", "template_id"),
                ("report_template_bindings", "template_id"),
                ("report_jobs", "template_id"),
            ] {
                tx.execute(Statement::from_sql_and_values(
                    DbBackend::Sqlite,
                    format!("UPDATE {table} SET {column} = $1 WHERE {column} = $2"),
                    [id.into(), old_id.clone().into()],
                ))
                .await?;
            }
        }
        tx.commit().await
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
