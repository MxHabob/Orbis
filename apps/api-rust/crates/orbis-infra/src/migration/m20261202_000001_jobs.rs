use sea_orm_migration::prelude::*;

use crate::models::{autopilot_task, jobs, report::report_job};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let builder = manager.get_database_backend();
        let schema = sea_orm::Schema::new(builder);
        let mut table = schema.create_table_from_entity(jobs::Entity);
        table.if_not_exists();
        manager.create_table(table).await?;

        for statement in [
            "CREATE INDEX IF NOT EXISTS idx_jobs_org_type_status_created ON jobs (org_id, job_type, status, created_at DESC)",
            "CREATE INDEX IF NOT EXISTS idx_jobs_queue ON jobs (status, scheduled_at, created_at)",
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_jobs_idempotency ON jobs (org_id, job_type, idempotency_key)",
        ] {
            manager
                .get_connection()
                .execute_unprepared(statement)
                .await?;
        }

        // Preserve existing report history while moving new lifecycle writes to jobs.
        if builder == sea_orm::DbBackend::Sqlite {
            manager.get_connection().execute_unprepared(
                "INSERT OR IGNORE INTO jobs (id, org_id, job_type, status, payload, result, progress, attempts, max_attempts, requested_by, idempotency_key, scheduled_at, started_at, heartbeat_at, completed_at, error_message, created_at, updated_at) \
                 SELECT id, org_id, 'report.generate', status, \
                        json_object('report_definition_id', report_definition_id, 'template_id', template_id, 'report_code', report_code, 'parameters', json(parameters), 'output_format', output_format, 'locale', locale), \
                        json_object('output_path', output_path, 'output_size_bytes', output_size_bytes), \
                        CASE WHEN status = 'completed' THEN 100 ELSE 0 END, 0, 3, requested_by, NULL, NULL, started_at, NULL, completed_at, error_message, created_at, COALESCE(completed_at, started_at, created_at) \
                 FROM report_jobs",
            ).await?;
            manager.get_connection().execute_unprepared(
                "INSERT OR IGNORE INTO jobs (id, org_id, job_type, status, payload, result, progress, attempts, max_attempts, requested_by, idempotency_key, scheduled_at, started_at, heartbeat_at, completed_at, error_message, created_at, updated_at) \
                 SELECT id, org_id, 'autopilot.' || task_type, CASE WHEN status = 'executing' THEN 'processing' ELSE status END, \
                        json_object('task_type', task_type, 'target_id', target_id, 'target_type', target_type, 'risk_level', risk_level, 'reason', reason, 'parameters', json(parameters), 'triggered_by', triggered_by), \
                        '{}', 0, attempts, max_retries, NULL, idempotency_key, scheduled_at, \
                        CASE WHEN status = 'executing' THEN updated_at ELSE NULL END, NULL, executed_at, error_log, created_at, updated_at \
                 FROM autopilot_tasks",
            ).await?;
        } else {
            manager.get_connection().execute_unprepared(
            "INSERT INTO jobs (id, org_id, job_type, status, payload, result, progress, attempts, max_attempts, requested_by, idempotency_key, scheduled_at, started_at, heartbeat_at, completed_at, error_message, created_at, updated_at) \
             SELECT id, org_id, 'report.generate', status, \
                    jsonb_build_object('report_definition_id', report_definition_id, 'template_id', template_id, 'report_code', report_code, 'parameters', parameters, 'output_format', output_format, 'locale', locale), \
                    jsonb_build_object('output_path', output_path, 'output_size_bytes', output_size_bytes), \
                    CASE WHEN status = 'completed' THEN 100 ELSE 0 END, 0, 3, requested_by, NULL, NULL, started_at, NULL, completed_at, error_message, created_at, COALESCE(completed_at, started_at, created_at) \
             FROM report_jobs ON CONFLICT (id) DO NOTHING"
        ).await?;
            manager.get_connection().execute_unprepared(
            "INSERT INTO jobs (id, org_id, job_type, status, payload, result, progress, attempts, max_attempts, requested_by, idempotency_key, scheduled_at, started_at, heartbeat_at, completed_at, error_message, created_at, updated_at) \
             SELECT id, org_id, 'autopilot.' || task_type, CASE WHEN status = 'executing' THEN 'processing' ELSE status END, \
                    jsonb_build_object('task_type', task_type, 'target_id', target_id, 'target_type', target_type, 'risk_level', risk_level, 'reason', reason, 'parameters', parameters, 'triggered_by', triggered_by), \
                    '{}'::jsonb, 0, attempts, max_retries, NULL, idempotency_key, scheduled_at, \
                    CASE WHEN status = 'executing' THEN updated_at ELSE NULL END, NULL, executed_at, error_log, created_at, updated_at \
             FROM autopilot_tasks ON CONFLICT (id) DO NOTHING"
        ).await?;
        }
        manager
            .drop_table(
                Table::drop()
                    .table(LegacyAutopilotTasks::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(
                Table::drop()
                    .table(LegacyReportJobs::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"DO $$
                   BEGIN
                     IF EXISTS (
                       SELECT 1 FROM jobs
                       WHERE job_type <> 'report.generate'
                         AND job_type NOT LIKE 'autopilot.%'
                     ) THEN
                       RAISE EXCEPTION 'Cannot roll back the shared jobs table while jobs exist that have no legacy destination';
                     END IF;
                   END $$;"#,
            )
            .await?;
        let builder = manager.get_database_backend();
        let schema = sea_orm::Schema::new(builder);
        let mut report_table = schema.create_table_from_entity(report_job::Entity);
        report_table.if_not_exists();
        manager.create_table(report_table).await?;
        let mut autopilot_table = schema.create_table_from_entity(autopilot_task::Entity);
        autopilot_table.if_not_exists();
        manager.create_table(autopilot_table).await?;
        manager.get_connection().execute_unprepared(
            "INSERT INTO report_jobs (id, org_id, report_definition_id, template_id, requested_by, report_code, parameters, output_format, locale, status, output_path, output_size_bytes, error_message, created_at, started_at, completed_at) \
             SELECT id, org_id, (payload->>'report_definition_id')::uuid, NULLIF(payload->>'template_id', '')::uuid, requested_by, payload->>'report_code', payload->'parameters', payload->>'output_format', payload->>'locale', status, result->>'output_path', NULLIF(result->>'output_size_bytes', '')::bigint, error_message, created_at, started_at, completed_at \
             FROM jobs WHERE job_type = 'report.generate' ON CONFLICT (id) DO NOTHING"
        ).await?;
        manager.get_connection().execute_unprepared(
            "INSERT INTO autopilot_tasks (id, org_id, task_type, status, target_id, target_type, risk_level, reason, parameters, scheduled_at, executed_at, attempts, max_retries, error_log, idempotency_key, triggered_by, created_at, updated_at) \
             SELECT id, org_id, payload->>'task_type', CASE WHEN status = 'processing' THEN 'executing' ELSE status END, NULLIF(payload->>'target_id', '')::uuid, payload->>'target_type', COALESCE(payload->>'risk_level', 'low'), payload->>'reason', payload->'parameters', scheduled_at, completed_at, attempts, max_attempts, error_message, idempotency_key, COALESCE(payload->>'triggered_by', 'policy'), created_at, updated_at \
             FROM jobs WHERE job_type LIKE 'autopilot.%' ON CONFLICT (id) DO NOTHING"
        ).await?;
        manager
            .get_connection()
            .execute_unprepared(
                "CREATE INDEX IF NOT EXISTS idx_report_jobs_org ON report_jobs (org_id)",
            )
            .await?;
        manager.get_connection().execute_unprepared(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_autopilot_org_idempotency ON autopilot_tasks (org_id, idempotency_key)"
        ).await?;
        manager
            .drop_table(Table::drop().table(Jobs::Table).if_exists().to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Jobs {
    Table,
}

#[derive(DeriveIden)]
enum LegacyReportJobs {
    Table,
}

#[derive(DeriveIden)]
enum LegacyAutopilotTasks {
    Table,
}
