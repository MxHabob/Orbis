use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();

        // 1. Ensure at most one `is_default = TRUE` scheme per (org_id, level).
        db.execute_unprepared(
            "UPDATE assessment_schemes
             SET is_default = FALSE
             WHERE id IN (
               SELECT id FROM (
                 SELECT id,
                        ROW_NUMBER() OVER (
                          PARTITION BY org_id, level
                          ORDER BY updated_at DESC, created_at DESC, id DESC
                        ) AS rn
                 FROM assessment_schemes
                 WHERE is_default = TRUE
               ) ranked
               WHERE rn > 1
             );",
        )
        .await?;

        db.execute_unprepared(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_assessment_schemes_single_default
             ON assessment_schemes (org_id, level)
             WHERE is_default = TRUE;",
        )
        .await?;

        // 2. Promote `academic_periods.assessment_scheme_id` to a real indexed column.
        if !manager
            .has_column("academic_periods", "assessment_scheme_id")
            .await?
        {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("academic_periods"))
                        .add_column(
                            ColumnDef::new(Alias::new("assessment_scheme_id"))
                                .uuid()
                                .null(),
                        )
                        .to_owned(),
                )
                .await?;
        }

        db.execute_unprepared(
            "CREATE INDEX IF NOT EXISTS idx_academic_periods_scheme
             ON academic_periods (assessment_scheme_id);",
        )
        .await?;

        // Backfill valid `assessment_scheme_id` values from legacy `metadata` JSON.
        match manager.get_database_backend() {
            sea_orm::DatabaseBackend::Postgres => {
                db.execute_unprepared(
                    "UPDATE academic_periods AS ap
                     SET assessment_scheme_id = s.id
                     FROM assessment_schemes AS s
                     WHERE ap.assessment_scheme_id IS NULL
                       AND ap.metadata IS NOT NULL
                       AND ap.metadata::jsonb ->> 'assessment_scheme_id' = s.id::text;",
                )
                .await?;
            }
            _ => {
                db.execute_unprepared(
                    "UPDATE academic_periods
                     SET assessment_scheme_id = (
                       SELECT s.id
                       FROM assessment_schemes AS s
                       WHERE CAST(s.id AS TEXT) = json_extract(academic_periods.metadata, '$.assessment_scheme_id')
                       LIMIT 1
                     )
                     WHERE assessment_scheme_id IS NULL
                       AND metadata IS NOT NULL
                       AND json_extract(metadata, '$.assessment_scheme_id') IS NOT NULL;",
                )
                .await?;
            }
        }

        // 3. Add `assessment_scheme_id` to `sections` so classes/divisions (e.g. Grade 9)
        //    can bind a shared assessment scheme across all their subjects.
        if !manager
            .has_column("sections", "assessment_scheme_id")
            .await?
        {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("sections"))
                        .add_column(
                            ColumnDef::new(Alias::new("assessment_scheme_id"))
                                .uuid()
                                .null(),
                        )
                        .to_owned(),
                )
                .await?;
        }

        db.execute_unprepared(
            "CREATE INDEX IF NOT EXISTS idx_sections_assessment_scheme
             ON sections (assessment_scheme_id);",
        )
        .await?;

        // 4. Case-insensitive uniqueness on `grades.component_code` to prevent
        //    duplicate rows such as 'Term_Exam' vs 'term_exam'.
        db.execute_unprepared(
            "DELETE FROM grades
             WHERE id IN (
               SELECT id FROM (
                 SELECT id,
                        ROW_NUMBER() OVER (
                          PARTITION BY org_id, student_id, period_id, section_subject_id, LOWER(component_code)
                          ORDER BY updated_at DESC, created_at DESC, id DESC
                        ) AS rn
                 FROM grades
                 WHERE component_code IS NOT NULL
               ) ranked
               WHERE rn > 1
             );",
        )
        .await?;

        db.execute_unprepared(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_grades_unique_component_code_ci
             ON grades (org_id, student_id, period_id, section_subject_id, LOWER(component_code))
             WHERE component_code IS NOT NULL;",
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("DROP INDEX IF EXISTS idx_grades_unique_component_code_ci;")
            .await?;
        db.execute_unprepared("DROP INDEX IF EXISTS idx_sections_assessment_scheme;")
            .await?;
        db.execute_unprepared("DROP INDEX IF EXISTS idx_academic_periods_scheme;")
            .await?;
        db.execute_unprepared("DROP INDEX IF EXISTS idx_assessment_schemes_single_default;")
            .await?;

        if manager
            .has_column("sections", "assessment_scheme_id")
            .await?
        {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("sections"))
                        .drop_column(Alias::new("assessment_scheme_id"))
                        .to_owned(),
                )
                .await?;
        }

        if manager
            .has_column("academic_periods", "assessment_scheme_id")
            .await?
        {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("academic_periods"))
                        .drop_column(Alias::new("assessment_scheme_id"))
                        .to_owned(),
                )
                .await?;
        }

        Ok(())
    }
}
