use crate::models::{account, organization};
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, QueryFilter, Schema,
    Set, Statement, TransactionTrait,
};
use sea_orm_migration::prelude::*;
use uuid::Uuid;

#[derive(DeriveMigrationName)]
pub struct Migration;

const MULVERSE_ACCOUNT_NAME_EN: &str = "Mulverse Subscriptions Payable";
const MULVERSE_ACCOUNT_NAME_AR: &str = "مستحقات اشتراكات مالفيرس";

async fn ensure_accounts_table_exists(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    if manager.has_table("accounts").await? {
        return Ok(());
    }

    let conn = manager.get_connection();
    if manager.get_database_backend() == DbBackend::Sqlite
        && manager.has_table("accounts__nullable_fix").await?
    {
        conn.execute_unprepared("ALTER TABLE accounts__nullable_fix RENAME TO accounts;")
            .await?;
        return Ok(());
    }

    let schema = Schema::new(manager.get_database_backend());
    let mut stmt = schema.create_table_from_entity(account::Entity);
    stmt.if_not_exists();
    manager.create_table(stmt).await
}

async fn ensure_sqlite_currency_code_nullable(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    if manager.get_database_backend() != DbBackend::Sqlite {
        return Ok(());
    }
    ensure_accounts_table_exists(manager).await?;

    let conn = manager.get_connection();
    let cols = conn
        .query_all(Statement::from_string(
            DbBackend::Sqlite,
            "PRAGMA table_info('accounts')".to_string(),
        ))
        .await?;

    let currency_not_null = cols.iter().any(|row| {
        let name: String = row.try_get("", "name").unwrap_or_default();
        let notnull: i64 = row.try_get("", "notnull").unwrap_or(0);
        name == "currency_code" && notnull != 0
    });
    if !currency_not_null {
        return Ok(());
    }

    let table_row = conn
        .query_one(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = 'accounts'".to_string(),
        ))
        .await?;
    let Some(create_sql) = table_row.and_then(|r| r.try_get::<String>("", "sql").ok()) else {
        return Ok(());
    };

    let index_rows = conn
        .query_all(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT sql FROM sqlite_schema WHERE type = 'index' AND tbl_name = 'accounts' AND sql IS NOT NULL".to_string(),
        ))
        .await?;
    let index_sqls: Vec<String> = index_rows
        .into_iter()
        .filter_map(|r| r.try_get::<String>("", "sql").ok())
        .collect();

    // Rewrite `accounts` table name and drop `NOT NULL` from `currency_code` column definition.
    let temp_sql = if create_sql.contains("\"accounts\"") {
        create_sql.replacen("\"accounts\"", "\"accounts__nullable_fix\"", 1)
    } else if create_sql.contains("`accounts`") {
        create_sql.replacen("`accounts`", "`accounts__nullable_fix`", 1)
    } else {
        create_sql.replacen("accounts", "accounts__nullable_fix", 1)
    };
    let fixed_sql = temp_sql
        .split(',')
        .map(|part| {
            if part.contains("currency_code") {
                part.replace(" NOT NULL", "")
                    .replace(" not null", "")
                    .replace(" Not Null", "")
            } else {
                part.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(",");

    let txn = conn.begin().await?;
    txn.execute_unprepared("PRAGMA defer_foreign_keys = ON;")
        .await?;
    txn.execute_unprepared("DROP TABLE IF EXISTS accounts__nullable_fix;")
        .await?;
    txn.execute_unprepared(&fixed_sql).await?;
    txn.execute_unprepared("INSERT INTO accounts__nullable_fix SELECT * FROM accounts;")
        .await?;
    txn.execute_unprepared("DROP TABLE accounts;").await?;
    txn.execute_unprepared("ALTER TABLE accounts__nullable_fix RENAME TO accounts;")
        .await?;
    for idx_sql in index_sqls {
        txn.execute_unprepared(&idx_sql).await?;
    }
    txn.commit().await?;

    Ok(())
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        ensure_sqlite_currency_code_nullable(manager).await?;
        let db = manager.get_connection();
        let now = Utc::now();

        let orgs = organization::Entity::find().all(db).await?;
        for org in orgs {
            let existing = account::Entity::find()
                .filter(account::Column::OrgId.eq(org.id))
                .all(db)
                .await?;

            let already_exists = existing.iter().any(|acc| {
                acc.name == MULVERSE_ACCOUNT_NAME_EN
                    || acc.name_ar.as_deref() == Some(MULVERSE_ACCOUNT_NAME_AR)
            });
            if already_exists {
                continue;
            }

            let find_by_code = |code: &str| existing.iter().find(|acc| acc.code == code);

            let (code, parent_id) = if let Some(parent_2104) = find_by_code("2104") {
                let chosen_code = ["210408", "210498", "210499"]
                    .into_iter()
                    .find(|candidate| find_by_code(candidate).is_none());
                match chosen_code {
                    Some(c) => (c.to_string(), Some(parent_2104.id)),
                    None => continue,
                }
            } else if let Some(parent_21) = find_by_code("21") {
                let chosen_code = ["2105", "2109", "2199"]
                    .into_iter()
                    .find(|candidate| find_by_code(candidate).is_none());
                match chosen_code {
                    Some(c) => (c.to_string(), Some(parent_21.id)),
                    None => continue,
                }
            } else {
                let fallback_parent = find_by_code("2").map(|acc| acc.id);
                let chosen_code = ["210408", "2105", "2199"]
                    .into_iter()
                    .find(|candidate| find_by_code(candidate).is_none());
                match chosen_code {
                    Some(c) => (c.to_string(), fallback_parent),
                    None => continue,
                }
            };

            account::ActiveModel {
                id: Set(Uuid::new_v4()),
                org_id: Set(org.id),
                code: Set(code),
                name: Set(MULVERSE_ACCOUNT_NAME_EN.to_string()),
                name_ar: Set(Some(MULVERSE_ACCOUNT_NAME_AR.to_string())),
                account_type: Set("liability".to_string()),
                sub_type: Set(None),
                parent_id: Set(parent_id),
                entity_type: Set(None),
                entity_id: Set(None),
                currency_code: Set(None),
                allow_multi_currency: Set(true),
                org_unit_id: Set(None),
                is_active: Set(true),
                created_by: Set(None),
                updated_by: Set(None),
                version: Set(1),
                created_at: Set(now.into()),
                updated_at: Set(now.into()),
            }
            .insert(db)
            .await?;
        }

        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migration::Migrator;
    use sea_orm::Database;
    use sea_orm_migration::MigratorTrait;

    #[tokio::test]
    async fn sqlite_migration_relaxes_legacy_not_null_currency_code_and_seeds_clearing_account() {
        let db = Database::connect("sqlite::memory:")
            .await
            .expect("sqlite memory db should open");

        // Simulate an older desktop SQLite DB where `accounts.currency_code` had `NOT NULL`
        // and `m20261211_000001_accounting_engine_rebuild` already ran.
        Migrator::up(&db, Some(60))
            .await
            .expect("initial migrations should succeed");

        let org_id = Uuid::new_v4();
        let now = Utc::now();
        organization::ActiveModel {
            id: Set(org_id),
            name: Set("Test School".to_string()),
            name_ar: Set(None),
            slug: Set("test-school".to_string()),
            code: Set(None),
            institution_type: Set("school".to_string()),
            timezone: Set("Asia/Aden".to_string()),
            locale: Set("ar".to_string()),
            date_format: Set(None),
            format_locale: Set(None),
            time_format: Set(None),
            is_hijri_enabled: Set(false),
            base_currency_code: Set(Some("YER".to_string())),
            settings: Set(None),
            features: Set(None),
            logo: Set(None),
            favicon: Set(None),
            primary_color: Set(None),
            is_active: Set(true),
            is_verified: Set(true),
            is_deleted: Set(false),
            deleted_at: Set(None),
            deleted_by: Set(None),
            current_period_id: Set(None),
            metadata: Set(None),
            created_by: Set(None),
            updated_by: Set(None),
            version: Set(1),
            created_at: Set(now.into()),
            updated_at: Set(now.into()),
        }
        .insert(&db)
        .await
        .expect("org should insert");

        db.execute_unprepared("PRAGMA foreign_keys = OFF;")
            .await
            .unwrap();
        db.execute_unprepared(
            "CREATE TABLE accounts__legacy_not_null (
                id BLOB NOT NULL PRIMARY KEY,
                org_id BLOB NOT NULL,
                code TEXT NOT NULL,
                name TEXT NOT NULL,
                name_ar TEXT NULL,
                account_type TEXT NOT NULL,
                sub_type TEXT NULL,
                parent_id BLOB NULL,
                entity_type TEXT NULL,
                entity_id BLOB NULL,
                currency_code TEXT NOT NULL,
                allow_multi_currency BOOLEAN NOT NULL DEFAULT TRUE,
                org_unit_id BLOB NULL,
                is_active BOOLEAN NOT NULL DEFAULT TRUE,
                created_by BLOB NULL,
                updated_by BLOB NULL,
                version INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );",
        )
        .await
        .unwrap();
        db.execute_unprepared("DROP TABLE accounts;").await.unwrap();
        db.execute_unprepared("ALTER TABLE accounts__legacy_not_null RENAME TO accounts;")
            .await
            .unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = ON;")
            .await
            .unwrap();

        Migrator::up(&db, None)
            .await
            .expect("remaining migrations including mulverse clearing seed should succeed");

        let seeded = account::Entity::find()
            .filter(account::Column::OrgId.eq(org_id))
            .all(&db)
            .await
            .expect("accounts should query");
        assert!(
            seeded
                .iter()
                .any(|a| a.name == MULVERSE_ACCOUNT_NAME_EN && a.currency_code.is_none()),
            "mulverse clearing account should be seeded with NULL currency_code"
        );
    }

    #[tokio::test]
    async fn sqlite_migration_recovers_when_accounts_table_is_missing_or_leftover_temp_exists() {
        let db = Database::connect("sqlite::memory:")
            .await
            .expect("sqlite memory db should open");

        Migrator::up(&db, Some(60))
            .await
            .expect("initial migrations should succeed");

        // Simulate a previously interrupted rebuild where `accounts` was dropped
        // and only `accounts__nullable_fix` remained.
        db.execute_unprepared("PRAGMA foreign_keys = OFF;")
            .await
            .unwrap();
        db.execute_unprepared("ALTER TABLE accounts RENAME TO accounts__nullable_fix;")
            .await
            .unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = ON;")
            .await
            .unwrap();

        Migrator::up(&db, None)
            .await
            .expect("migration should recover accounts from leftover temp table");

        let count = account::Entity::find()
            .all(&db)
            .await
            .expect("accounts table should exist and be queryable")
            .len();
        assert_eq!(count, 0);

        // Also verify recovery when `accounts` is completely absent.
        let db_missing = Database::connect("sqlite::memory:")
            .await
            .expect("sqlite memory db should open");
        Migrator::up(&db_missing, Some(60))
            .await
            .expect("initial migrations should succeed");
        db_missing
            .execute_unprepared("DROP TABLE accounts;")
            .await
            .unwrap();

        Migrator::up(&db_missing, None)
            .await
            .expect("migration should recreate accounts table if missing");
        let _ = account::Entity::find()
            .all(&db_missing)
            .await
            .expect("recreated accounts table should be queryable");
    }
}
