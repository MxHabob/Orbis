use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let connection = manager.get_connection();
        connection
            .execute_unprepared(
                "CREATE TABLE IF NOT EXISTS cumulative_gpa_record_history (
                    id UUID PRIMARY KEY,
                    org_id UUID NOT NULL,
                    student_id UUID NOT NULL,
                    period_id UUID NOT NULL,
                    term_attempted_credits DECIMAL NOT NULL,
                    term_earned_credits DECIMAL NOT NULL,
                    term_points DECIMAL NOT NULL,
                    term_gpa DECIMAL NOT NULL,
                    cumulative_attempted_credits DECIMAL NOT NULL,
                    cumulative_earned_credits DECIMAL NOT NULL,
                    cumulative_points DECIMAL NOT NULL,
                    cumulative_gpa DECIMAL NOT NULL,
                    standing VARCHAR NOT NULL,
                    calculated_at TIMESTAMP WITH TIME ZONE NOT NULL,
                    archived_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT CURRENT_TIMESTAMP
                )",
            )
            .await?;

        connection
            .execute_unprepared(
                "INSERT INTO cumulative_gpa_record_history (
                    id, org_id, student_id, period_id,
                    term_attempted_credits, term_earned_credits, term_points, term_gpa,
                    cumulative_attempted_credits, cumulative_earned_credits,
                    cumulative_points, cumulative_gpa, standing, calculated_at
                )
                SELECT id, org_id, student_id, period_id,
                       term_attempted_credits, term_earned_credits, term_points, term_gpa,
                       cumulative_attempted_credits, cumulative_earned_credits,
                       cumulative_points, cumulative_gpa, standing, calculated_at
                FROM (
                    SELECT records.*,
                           ROW_NUMBER() OVER (
                               PARTITION BY org_id, student_id, period_id
                               ORDER BY calculated_at DESC, id DESC
                           ) AS record_rank
                    FROM cumulative_gpa_records records
                ) ranked
                WHERE record_rank > 1
                ON CONFLICT (id) DO NOTHING",
            )
            .await?;

        connection
            .execute_unprepared(
                "DELETE FROM cumulative_gpa_records
                 WHERE id IN (SELECT id FROM cumulative_gpa_record_history)",
            )
            .await?;

        connection
            .execute_unprepared(
                "CREATE UNIQUE INDEX IF NOT EXISTS idx_cumulative_gpa_org_student_period
                 ON cumulative_gpa_records (org_id, student_id, period_id)",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let connection = manager.get_connection();
        connection
            .execute_unprepared("DROP INDEX IF EXISTS idx_cumulative_gpa_org_student_period")
            .await?;
        connection
            .execute_unprepared(
                "INSERT INTO cumulative_gpa_records (
                    id, org_id, student_id, period_id,
                    term_attempted_credits, term_earned_credits, term_points, term_gpa,
                    cumulative_attempted_credits, cumulative_earned_credits,
                    cumulative_points, cumulative_gpa, standing, calculated_at
                )
                SELECT id, org_id, student_id, period_id,
                       term_attempted_credits, term_earned_credits, term_points, term_gpa,
                       cumulative_attempted_credits, cumulative_earned_credits,
                       cumulative_points, cumulative_gpa, standing, calculated_at
                FROM cumulative_gpa_record_history
                ON CONFLICT (id) DO NOTHING",
            )
            .await?;
        connection
            .execute_unprepared("DROP TABLE IF EXISTS cumulative_gpa_record_history")
            .await?;
        Ok(())
    }
}
