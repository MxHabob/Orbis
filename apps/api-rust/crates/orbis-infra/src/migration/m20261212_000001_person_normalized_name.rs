use orbis_domain::arabic::build_person_normalized_name;
use sea_orm::DbBackend;
use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::Statement;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();

        if !manager.has_column("persons", "normalized_name").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(Persons::Table)
                        .add_column(ColumnDef::new(Persons::NormalizedName).text().null())
                        .to_owned(),
                )
                .await?;
        }

        // Backfill existing persons using the exact Rust normalization function so
        // PostgreSQL and SQLite share identical normalized search/sort keys.
        let rows = db
            .query_all(Statement::from_string(
                db.get_database_backend(),
                "SELECT id, first_name, middle_name, last_name, first_name_ar, middle_name_ar, last_name_ar, display_name FROM persons",
            ))
            .await?;

        for row in rows {
            let first_name: String = row.try_get("", "first_name").unwrap_or_default();
            let middle_name: Option<String> = row.try_get("", "middle_name").ok().flatten();
            let last_name: String = row.try_get("", "last_name").unwrap_or_default();
            let first_name_ar: Option<String> = row.try_get("", "first_name_ar").ok().flatten();
            let middle_name_ar: Option<String> = row.try_get("", "middle_name_ar").ok().flatten();
            let last_name_ar: Option<String> = row.try_get("", "last_name_ar").ok().flatten();
            let display_name: Option<String> = row.try_get("", "display_name").ok().flatten();

            let normalized = build_person_normalized_name(
                &first_name,
                middle_name.as_deref(),
                &last_name,
                first_name_ar.as_deref(),
                middle_name_ar.as_deref(),
                last_name_ar.as_deref(),
                display_name.as_deref(),
            );

            let id: uuid::Uuid = row.try_get("", "id")?;
            match db.get_database_backend() {
                DbBackend::Postgres => {
                    db.execute(Statement::from_sql_and_values(
                        DbBackend::Postgres,
                        "UPDATE persons SET normalized_name = $1 WHERE id = $2",
                        vec![normalized.into(), id.into()],
                    ))
                    .await?;
                }
                _ => {
                    db.execute(Statement::from_sql_and_values(
                        DbBackend::Sqlite,
                        "UPDATE persons SET normalized_name = ?1 WHERE id = ?2",
                        vec![normalized.into(), id.into()],
                    ))
                    .await?;
                }
            }
        }

        // B-tree index for fast alphabetical ORDER BY on normalized_name
        db.execute_unprepared(
            "CREATE INDEX IF NOT EXISTS idx_persons_normalized_name ON persons (normalized_name)",
        )
        .await?;

        // GIN trigram index on PostgreSQL for sub-millisecond substring LIKE '%...%' search
        if db.get_database_backend() == DbBackend::Postgres {
            let _ = db
                .execute_unprepared("CREATE EXTENSION IF NOT EXISTS pg_trgm")
                .await;
            let _ = db
                .execute_unprepared(
                    "CREATE INDEX IF NOT EXISTS idx_persons_normalized_name_trgm ON persons USING gin (normalized_name gin_trgm_ops)",
                )
                .await;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let _ = db
            .execute_unprepared("DROP INDEX IF EXISTS idx_persons_normalized_name_trgm")
            .await;
        let _ = db
            .execute_unprepared("DROP INDEX IF EXISTS idx_persons_normalized_name")
            .await;

        if manager.has_column("persons", "normalized_name").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(Persons::Table)
                        .drop_column(Persons::NormalizedName)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}

#[derive(DeriveIden)]
enum Persons {
    Table,
    NormalizedName,
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database};

    #[tokio::test]
    async fn sqlite_backfill_handles_existing_blob_uuid_persons() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE persons (
                id BLOB PRIMARY KEY,
                first_name TEXT NOT NULL,
                middle_name TEXT,
                last_name TEXT NOT NULL,
                first_name_ar TEXT,
                middle_name_ar TEXT,
                last_name_ar TEXT,
                display_name TEXT
            );",
        )
        .await
        .unwrap();

        let id = uuid::Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO persons (id, first_name, last_name, first_name_ar, last_name_ar) VALUES (?1, ?2, ?3, ?4, ?5)",
            vec![
                id.into(),
                "Fuad".into(),
                "Ali".into(),
                "فؤاد".into(),
                "علي".into(),
            ],
        ))
        .await
        .unwrap();

        let manager = SchemaManager::new(&db);
        Migration.up(&manager).await.unwrap();

        let row = db
            .query_one(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT normalized_name FROM persons WHERE id = ?1",
                vec![id.into()],
            ))
            .await
            .unwrap()
            .unwrap();
        let norm: String = row.try_get("", "normalized_name").unwrap();
        assert_eq!(norm, "فواد علي fuad ali");
    }
}
