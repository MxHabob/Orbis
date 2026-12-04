use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let duplicate = db
            .query_one(sea_orm::Statement::from_string(
                manager.get_database_backend(),
                "SELECT 1 AS duplicate FROM grades \
                 WHERE component_id IS NOT NULL AND component_code IS NULL \
                 GROUP BY org_id, student_id, period_id, section_subject_id, component_id \
                 HAVING COUNT(*) > 1 LIMIT 1"
                    .to_owned(),
            ))
            .await?;
        if duplicate.is_some() {
            return Err(DbErr::Custom(
                "Duplicate legacy grade component IDs exist; reconcile grades before applying component identity uniqueness".into(),
            ));
        }
        db.execute_unprepared(
            r#"CREATE UNIQUE INDEX IF NOT EXISTS idx_grades_unique_legacy_component_id
               ON grades (org_id, student_id, period_id, section_subject_id, component_id)
               WHERE component_id IS NOT NULL AND component_code IS NULL;"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS idx_grades_unique_legacy_component_id")
            .await?;
        Ok(())
    }
}
