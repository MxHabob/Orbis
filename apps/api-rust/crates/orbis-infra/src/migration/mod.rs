use sea_orm::{DatabaseConnection, DbBackend, Statement, TransactionTrait};
pub use sea_orm_migration::prelude::*;
use std::path::PathBuf;

mod baseline_lms;
mod m20261220_000001_baseline_schema;
mod m20261221_000001_live_participant_connection;
mod m20270101_000001_ministry_sync;

pub const BASELINE_MIGRATION_NAME: &str = "m20261220_000001_baseline_schema";

const CONNECTION_MIGRATION_NAME: &str = "m20261221_000001_live_participant_connection";
const MINISTRY_SYNC_MIGRATION_NAME: &str = "m20270101_000001_ministry_sync";

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261220_000001_baseline_schema::Migration),
            Box::new(m20261221_000001_live_participant_connection::Migration),
            Box::new(m20270101_000001_ministry_sync::Migration),
        ]
    }
}

/// Reconciles legacy `seaql_migrations` rows from pre-baseline releases so
/// `m20261220_000001_baseline_schema` can run idempotently without failing on
/// missing historical migration files.
pub async fn reconcile_legacy_migrations(db: &DatabaseConnection) -> Result<bool, DbErr> {
    let schema_manager = SchemaManager::new(db);
    if !schema_manager.has_table("seaql_migrations").await? {
        return Ok(false);
    }

    let rows = db
        .query_all(Statement::from_string(
            db.get_database_backend(),
            "SELECT version FROM seaql_migrations".to_string(),
        ))
        .await?;

    let has_legacy = rows.iter().any(|row| {
        row.try_get::<String>("", "version")
            .map(|v| {
                v != BASELINE_MIGRATION_NAME
                    && v != CONNECTION_MIGRATION_NAME
                    && v != MINISTRY_SYNC_MIGRATION_NAME
            })
            .unwrap_or(false)
    });

    if !has_legacy {
        return Ok(false);
    }

    let txn = db.begin().await?;
    txn.execute(Statement::from_sql_and_values(
        db.get_database_backend(),
        "DELETE FROM seaql_migrations WHERE version NOT IN ($1, $2, $3)",
        [
            BASELINE_MIGRATION_NAME.into(),
            CONNECTION_MIGRATION_NAME.into(),
            MINISTRY_SYNC_MIGRATION_NAME.into(),
        ],
    ))
    .await?;
    txn.commit().await?;

    Ok(true)
}

/// Creates a safety snapshot (`<db_path>.pre-migration.bak`) before applying
/// pending migrations to a file-backed SQLite database.
pub async fn backup_sqlite_before_migration(
    db: &DatabaseConnection,
) -> Result<Option<PathBuf>, DbErr> {
    if db.get_database_backend() != DbBackend::Sqlite {
        return Ok(None);
    }

    let rows = db
        .query_all(Statement::from_string(
            DbBackend::Sqlite,
            "PRAGMA database_list".to_string(),
        ))
        .await?;

    let Some(db_file) = rows
        .first()
        .and_then(|r| r.try_get::<String>("", "file").ok())
        .filter(|p| !p.trim().is_empty())
    else {
        return Ok(None);
    };

    let db_path = PathBuf::from(&db_file);
    if !db_path.is_file()
        || std::fs::metadata(&db_path)
            .map(|m| m.len() == 0)
            .unwrap_or(true)
    {
        return Ok(None);
    }

    let backup_path = PathBuf::from(format!("{db_file}.pre-migration.bak"));
    if backup_path.exists() {
        let _ = std::fs::remove_file(&backup_path);
    }

    let escaped = backup_path
        .to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "''");
    if db
        .execute_unprepared(&format!("VACUUM INTO '{escaped}';"))
        .await
        .is_err()
    {
        std::fs::copy(&db_path, &backup_path)
            .map_err(|e| DbErr::Custom(format!("Pre-migration backup copy failed: {e}")))?;
    }

    Ok(Some(backup_path))
}

/// Safely reconciles legacy migration records, creates a pre-migration SQLite
/// backup if pending migrations exist, and applies all pending migrations.
pub async fn run_migrations(db: &DatabaseConnection) -> Result<(), DbErr> {
    reconcile_legacy_migrations(db).await?;
    let pending = Migrator::get_pending_migrations(db).await?;
    if !pending.is_empty() {
        if let Err(err) = backup_sqlite_before_migration(db).await {
            tracing::warn!("Pre-migration SQLite safety backup skipped: {err}");
        }
        Migrator::up(db, None).await?;
    }
    Ok(())
}

/// Returns pending migration names, reconciling legacy `seaql_migrations`
/// entries first when the connection is writable.
pub async fn pending_migration_names(db: &DatabaseConnection) -> Result<Vec<String>, DbErr> {
    let _ = reconcile_legacy_migrations(db).await;
    match Migrator::get_pending_migrations(db).await {
        Ok(list) => Ok(list.into_iter().map(|m| m.name().to_string()).collect()),
        Err(err)
            if err
                .to_string()
                .contains("is missing, this migration has been applied") =>
        {
            Ok(vec![
                BASELINE_MIGRATION_NAME.to_string(),
                CONNECTION_MIGRATION_NAME.to_string(),
            ])
        }
        Err(err) => Err(err),
    }
}

/// Returns applied migration names, gracefully handling pre-baseline legacy
/// `seaql_migrations` entries on read-only connections.
pub async fn applied_migration_names(db: &DatabaseConnection) -> Result<Vec<String>, DbErr> {
    let _ = reconcile_legacy_migrations(db).await;
    match Migrator::get_applied_migrations(db).await {
        Ok(list) => Ok(list.into_iter().map(|m| m.name().to_string()).collect()),
        Err(err)
            if err
                .to_string()
                .contains("is missing, this migration has been applied") =>
        {
            Ok(vec![])
        }
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{account, journal_entry, journal_entry_line, organization};
    use chrono::Utc;
    use sea_orm::{
        ActiveModelTrait, ColumnTrait, Database, EntityTrait, QueryFilter, Set, prelude::Decimal,
    };
    use uuid::Uuid;

    #[tokio::test]
    async fn fresh_sqlite_applies_baseline_and_is_idempotent() {
        let db = Database::connect("sqlite::memory:")
            .await
            .expect("connect to SQLite");

        run_migrations(&db)
            .await
            .expect("baseline migration should succeed on fresh sqlite");

        let pending = pending_migration_names(&db)
            .await
            .expect("check pending migrations");
        assert!(pending.is_empty());

        let applied = applied_migration_names(&db)
            .await
            .expect("check applied migrations");
        assert_eq!(
            applied,
            vec![
                BASELINE_MIGRATION_NAME.to_string(),
                CONNECTION_MIGRATION_NAME.to_string(),
                MINISTRY_SYNC_MIGRATION_NAME.to_string(),
            ]
        );

        // Re-running must be a no-op
        run_migrations(&db)
            .await
            .expect("idempotent re-run should succeed");
    }

    #[tokio::test]
    async fn reconciles_legacy_v1_2_46_sqlite_db_with_not_null_currency_and_numeric_affinity() {
        let db = Database::connect("sqlite::memory:")
            .await
            .expect("connect to SQLite");

        // Create baseline first, then simulate an older DB state
        run_migrations(&db).await.unwrap();

        let org_id = Uuid::new_v4();
        let now = Utc::now();
        organization::ActiveModel {
            id: Set(org_id),
            name: Set("Legacy School".to_string()),
            name_ar: Set(None),
            slug: Set("legacy-school".to_string()),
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
        .unwrap();

        // Simulate legacy accounts table with NOT NULL currency_code and legacy seaql_migrations
        db.execute_unprepared("PRAGMA foreign_keys = OFF;")
            .await
            .unwrap();
        db.execute_unprepared(
            "CREATE TABLE accounts__legacy (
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
            );
            DROP TABLE accounts;
            ALTER TABLE accounts__legacy RENAME TO accounts;
            DELETE FROM seaql_migrations;
            INSERT INTO seaql_migrations (version, applied_at) VALUES ('m20260101_000001_unified_schema', 1700000000);
            INSERT INTO seaql_migrations (version, applied_at) VALUES ('m20261211_000001_accounting_engine_rebuild', 1700000001);",
        )
        .await
        .unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = ON;")
            .await
            .unwrap();

        run_migrations(&db)
            .await
            .expect("legacy DB should reconcile and upgrade cleanly");

        let applied = applied_migration_names(&db).await.unwrap();
        assert_eq!(
            applied,
            vec![
                BASELINE_MIGRATION_NAME.to_string(),
                CONNECTION_MIGRATION_NAME.to_string(),
                MINISTRY_SYNC_MIGRATION_NAME.to_string(),
            ]
        );

        let seeded = account::Entity::find()
            .filter(account::Column::OrgId.eq(org_id))
            .all(&db)
            .await
            .unwrap();
        assert!(
            seeded
                .iter()
                .any(|a| a.name == "Mulverse Subscriptions Payable" && a.currency_code.is_none()),
            "mulverse clearing account should be seeded with NULL currency_code"
        );
    }

    #[tokio::test]
    async fn sqlite_journal_entries_decode_decimal_one() {
        let db = Database::connect("sqlite::memory:")
            .await
            .expect("connect to SQLite");
        run_migrations(&db).await.expect("apply baseline");

        let je_id = Uuid::new_v4();
        let org_id = Uuid::new_v4();
        let acc_id = Uuid::new_v4();
        let line_id = Uuid::new_v4();

        journal_entry::ActiveModel {
            id: Set(je_id),
            org_id: Set(org_id),
            reference_number: Set("JE-TEST-1".to_string()),
            accounting_date: Set(chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()),
            amount: Set(Decimal::from(100)),
            currency_code: Set("YER".to_string()),
            exchange_rate: Set(Decimal::ONE),
            base_amount: Set(Decimal::from(100)),
            debit_account_id: Set(Some(acc_id)),
            credit_account_id: Set(Some(acc_id)),
            description: Set("Test".to_string()),
            description_ar: Set(None),
            source_type: Set(Some("manual".to_string())),
            source_id: Set(None),
            status: Set(Some("posted".to_string())),
            is_reversed: Set(Some(false)),
            reversed_by: Set(None),
            reversal_reason: Set(None),
            created_by: Set(None),
            created_at: Set(Utc::now().into()),
            updated_at: Set(None),
            updated_by: Set(None),
            org_unit_id: Set(None),
            calendar_id: Set(None),
            period_id: Set(None),
            document_type: Set(Some("journal".to_string())),
            version: Set(1),
        }
        .insert(&db)
        .await
        .unwrap();

        journal_entry_line::ActiveModel {
            id: Set(line_id),
            journal_entry_id: Set(je_id),
            account_id: Set(acc_id),
            debit_amount: Set(Decimal::from(100)),
            credit_amount: Set(Decimal::ZERO),
            currency_code: Set(Some("YER".to_string())),
            exchange_rate: Set(Decimal::ONE),
            base_debit_amount: Set(Decimal::from(100)),
            base_credit_amount: Set(Decimal::ZERO),
            org_unit_id: Set(None),
            cost_center_id: Set(None),
            line_index: Set(0),
            description: Set(None),
            entity_type: Set(None),
            entity_id: Set(None),
        }
        .insert(&db)
        .await
        .unwrap();

        assert_eq!(
            journal_entry::Entity::find().all(&db).await.unwrap().len(),
            1
        );
        assert_eq!(
            journal_entry_line::Entity::find()
                .all(&db)
                .await
                .unwrap()
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn creates_pre_migration_backup_file_on_disk_sqlite() {
        let db_file = std::env::temp_dir().join(format!("orbis-mig-bak-{}.db", Uuid::new_v4()));
        let db_url = format!("sqlite://{}?mode=rwc", db_file.display());
        let db = Database::connect(&db_url).await.unwrap();

        // Simulate existing DB with legacy seaql_migrations
        db.execute_unprepared(
            "CREATE TABLE seaql_migrations (version TEXT PRIMARY KEY NOT NULL, applied_at INTEGER NOT NULL);
             INSERT INTO seaql_migrations VALUES ('m20260101_000001_unified_schema', 1700000000);",
        )
        .await
        .unwrap();

        run_migrations(&db).await.unwrap();

        let bak_file = PathBuf::from(format!("{}.pre-migration.bak", db_file.display()));
        assert!(bak_file.exists(), "pre-migration backup file should exist");

        db.close().await.unwrap();
        let _ = std::fs::remove_file(&db_file);
        let _ = std::fs::remove_file(&bak_file);
    }
}
