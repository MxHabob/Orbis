use super::ensure_no_rows;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            ensure_no_rows(
                manager,
                "SELECT p.id FROM progression_jobs p JOIN jobs j ON j.id = p.id",
                "Progression job identifiers conflict with the shared jobs table",
            )
            .await?;
            ensure_no_rows(manager,
                "SELECT d.id FROM progression_details d LEFT JOIN progression_jobs p ON p.id = d.job_id WHERE p.id IS NULL",
                "Progression details reference missing legacy jobs; reconcile orphan rows before migrating",
            ).await?;
            manager.get_connection().execute_unprepared(
                "INSERT INTO jobs (id, org_id, job_type, status, payload, result, progress, attempts, max_attempts, requested_by, idempotency_key, scheduled_at, started_at, heartbeat_at, completed_at, error_message, created_at, updated_at) \
                 SELECT id, org_id, 'student.progression', CASE WHEN status = 'failed' THEN 'failed' ELSE 'completed' END, \
                 json_object('source_period_id', source_period_id, 'target_period_id', target_period_id, 'name', name, 'executed_by', executed_by, 'executed_at', executed_at), \
                 json_object('progression_status', status, 'total_students', total_students, 'promoted_count', promoted_count, 'retained_count', retained_count, 'graduated_count', graduated_count, 'excluded_count', excluded_count), \
                 100, 1, 1, executed_by, NULL, NULL, COALESCE(executed_at, created_at), NULL, COALESCE(executed_at, created_at), NULL, created_at, updated_at FROM progression_jobs"
            ).await?;
            manager
                .get_connection()
                .execute_unprepared("DROP TABLE progression_jobs")
                .await?;
            return Ok(());
        }
        manager
            .get_connection()
            .execute_unprepared(
                r#"DO $$
                BEGIN
                    IF EXISTS (
                        SELECT 1 FROM progression_jobs p
                        JOIN jobs j ON j.id = p.id
                    ) THEN
                        RAISE EXCEPTION 'Progression job identifiers conflict with the shared jobs table';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM progression_details d
                        LEFT JOIN progression_jobs p ON p.id = d.job_id
                        WHERE p.id IS NULL
                    ) THEN
                        RAISE EXCEPTION 'Progression details reference missing legacy jobs; reconcile orphan rows before migrating';
                    END IF;
                END $$;

                INSERT INTO jobs (
                    id, org_id, job_type, status, payload, result, progress,
                    attempts, max_attempts, requested_by, idempotency_key,
                    scheduled_at, started_at, heartbeat_at, completed_at,
                    error_message, created_at, updated_at
                )
                SELECT id, org_id, 'student.progression',
                    CASE WHEN status = 'failed' THEN 'failed' ELSE 'completed' END,
                    jsonb_build_object(
                        'source_period_id', source_period_id,
                        'target_period_id', target_period_id,
                        'name', name,
                        'executed_by', executed_by,
                        'executed_at', executed_at
                    ),
                    jsonb_build_object(
                        'progression_status', status,
                        'total_students', total_students,
                        'promoted_count', promoted_count,
                        'retained_count', retained_count,
                        'graduated_count', graduated_count,
                        'excluded_count', excluded_count
                    ),
                    100, 1, 1, executed_by, NULL, NULL,
                    COALESCE(executed_at, created_at), NULL,
                    COALESCE(executed_at, created_at), NULL, created_at, updated_at
                FROM progression_jobs;

                DO $$
                DECLARE constraint_row RECORD;
                BEGIN
                    FOR constraint_row IN
                        SELECT conname
                        FROM pg_constraint
                        WHERE conrelid = 'progression_details'::regclass
                          AND confrelid = 'progression_jobs'::regclass
                    LOOP
                        EXECUTE format('ALTER TABLE progression_details DROP CONSTRAINT %I', constraint_row.conname);
                    END LOOP;
                END $$;

                ALTER TABLE progression_details
                    ADD CONSTRAINT fk_progression_details_job_jobs
                    FOREIGN KEY (job_id) REFERENCES jobs(id) ON DELETE RESTRICT;
                DROP TABLE progression_jobs;"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"CREATE TABLE progression_jobs (
                    id UUID PRIMARY KEY,
                    org_id UUID NOT NULL REFERENCES organizations(id),
                    source_period_id UUID NOT NULL,
                    target_period_id UUID,
                    name TEXT NOT NULL,
                    status TEXT NOT NULL,
                    total_students INTEGER NOT NULL DEFAULT 0,
                    promoted_count INTEGER NOT NULL DEFAULT 0,
                    retained_count INTEGER NOT NULL DEFAULT 0,
                    graduated_count INTEGER NOT NULL DEFAULT 0,
                    excluded_count INTEGER NOT NULL DEFAULT 0,
                    executed_by UUID,
                    executed_at TIMESTAMPTZ,
                    created_at TIMESTAMPTZ NOT NULL,
                    updated_at TIMESTAMPTZ NOT NULL
                );

                INSERT INTO progression_jobs (
                    id, org_id, source_period_id, target_period_id, name, status,
                    total_students, promoted_count, retained_count, graduated_count,
                    excluded_count, executed_by, executed_at, created_at, updated_at
                )
                SELECT id, org_id,
                    (payload->>'source_period_id')::uuid,
                    NULLIF(payload->>'target_period_id', '')::uuid,
                    COALESCE(payload->>'name', 'Student progression'),
                    COALESCE(result->>'progression_status', 'completed'),
                    COALESCE((result->>'total_students')::integer, 0),
                    COALESCE((result->>'promoted_count')::integer, 0),
                    COALESCE((result->>'retained_count')::integer, 0),
                    COALESCE((result->>'graduated_count')::integer, 0),
                    COALESCE((result->>'excluded_count')::integer, 0),
                    NULLIF(payload->>'executed_by', '')::uuid,
                    NULLIF(payload->>'executed_at', '')::timestamptz,
                    created_at, updated_at
                FROM jobs WHERE job_type = 'student.progression'
                ON CONFLICT (id) DO NOTHING;

                ALTER TABLE progression_details
                    DROP CONSTRAINT IF EXISTS fk_progression_details_job_jobs;
                ALTER TABLE progression_details
                    ADD CONSTRAINT fk_progression_details_job_progression_jobs
                    FOREIGN KEY (job_id) REFERENCES progression_jobs(id) ON DELETE RESTRICT;

                DELETE FROM jobs WHERE job_type = 'student.progression';"#,
            )
            .await?;
        Ok(())
    }
}
