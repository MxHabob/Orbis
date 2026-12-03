use super::ensure_no_rows;
use sea_orm_migration::prelude::*;

use crate::models::{audit_event, report::report_audit_log};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            ensure_no_rows(manager,
                "SELECT id FROM report_audit_log INTERSECT SELECT id FROM audit_events UNION SELECT id FROM grade_audit_logs INTERSECT SELECT id FROM audit_events UNION SELECT r.id FROM report_audit_log r JOIN grade_audit_logs g ON g.id = r.id",
                "Audit identifiers conflict; reconcile duplicate IDs before unifying audit history",
            ).await?;
            if manager.has_table("audit_logs").await? {
                for table in ["audit_events", "report_audit_log", "grade_audit_logs"] {
                    ensure_no_rows(manager,
                        &format!("SELECT l.id FROM audit_logs l JOIN {table} t ON t.id = l.id"),
                        "Legacy audit_logs identifiers conflict; reconcile duplicate IDs before unifying audit history",
                    ).await?;
                }
                manager.get_connection().execute_unprepared(
                    "INSERT INTO audit_events (id, org_id, actor_id, actor_type, action, entity_type, entity_id, source, metadata, created_at) SELECT id, org_id, actor_id, COALESCE(actor_type, 'system'), action, entity_type, entity_id, 'cli', details, created_at FROM audit_logs"
                ).await?;
            }
            manager.get_connection().execute_unprepared(
                "INSERT INTO audit_events (id, org_id, actor_id, actor_type, action, entity_type, entity_id, source, metadata, created_at) SELECT id, org_id, actor_id, 'user', action, entity_type, entity_id, 'reports', details, created_at FROM report_audit_log"
            ).await?;
            manager.get_connection().execute_unprepared(
                "INSERT INTO audit_events (id, org_id, actor_id, actor_type, action, entity_type, entity_id, source, changes, metadata, created_at) \
                 SELECT id, org_id, actor_id, CASE WHEN actor_id IS NULL THEN 'system' ELSE 'user' END, 'grade.' || action, 'grade', grade_id, 'assessment', \
                 json_object('score', json_object('old', old_score, 'new', new_score), 'flags', json_object('old', json(NULLIF(old_flags_json, '')), 'new', json(NULLIF(new_flags_json, '')))), \
                 json_object('student_id', student_id, 'period_id', period_id, 'section_subject_id', section_subject_id, 'reason', reason), changed_at FROM grade_audit_logs"
            ).await?;
            for table in ["report_audit_log", "grade_audit_logs", "audit_logs"] {
                manager
                    .get_connection()
                    .execute_unprepared(&format!("DROP TABLE IF EXISTS {table}"))
                    .await?;
            }
        } else {
            manager
            .get_connection()
            .execute_unprepared(
                r#"DO $$
                   DECLARE legacy_conflict BOOLEAN;
                   BEGIN
                     IF EXISTS (
                       SELECT id FROM report_audit_log
                       INTERSECT
                       SELECT id FROM audit_events
                     ) OR EXISTS (
                       SELECT id FROM grade_audit_logs
                       INTERSECT
                       SELECT id FROM audit_events
                     ) OR EXISTS (
                       SELECT r.id FROM report_audit_log r
                       JOIN grade_audit_logs g ON g.id = r.id
                     ) THEN
                       RAISE EXCEPTION 'Audit identifiers conflict; reconcile duplicate IDs before unifying audit history';
                     END IF;
                     IF to_regclass('audit_logs') IS NOT NULL THEN
                       EXECUTE 'SELECT EXISTS (SELECT 1 FROM audit_logs l JOIN audit_events e ON e.id = l.id) OR EXISTS (SELECT 1 FROM audit_logs l JOIN report_audit_log r ON r.id = l.id) OR EXISTS (SELECT 1 FROM audit_logs l JOIN grade_audit_logs g ON g.id = l.id)'
                         INTO legacy_conflict;
                       IF legacy_conflict THEN
                         RAISE EXCEPTION 'Legacy audit_logs identifiers conflict; reconcile duplicate IDs before unifying audit history';
                       END IF;
                       EXECUTE 'INSERT INTO audit_events (id, org_id, actor_id, actor_type, action, entity_type, entity_id, source, metadata, created_at) SELECT id, org_id, actor_id, COALESCE(actor_type, ''system''), action, entity_type, entity_id, ''cli'', details::jsonb, created_at FROM audit_logs';
                     END IF;
                   END $$;

                   INSERT INTO audit_events (
                     id, org_id, actor_id, actor_type, action, entity_type, entity_id,
                     source, metadata, created_at
                   )
                   SELECT id, org_id, actor_id, 'user', action, entity_type, entity_id,
                          'reports', details, created_at
                   FROM report_audit_log;

                   INSERT INTO audit_events (
                     id, org_id, actor_id, actor_type, action, entity_type, entity_id,
                     source, changes, metadata, created_at
                   )
                   SELECT id, org_id, actor_id,
                          CASE WHEN actor_id IS NULL THEN 'system' ELSE 'user' END,
                          'grade.' || action, 'grade', grade_id, 'assessment',
                          jsonb_build_object(
                            'score', jsonb_build_object('old', old_score, 'new', new_score),
                            'flags', jsonb_build_object(
                              'old', NULLIF(old_flags_json, '')::jsonb,
                              'new', NULLIF(new_flags_json, '')::jsonb
                            )
                          ),
                          jsonb_build_object(
                            'student_id', student_id::text,
                            'period_id', period_id::text,
                            'section_subject_id', section_subject_id::text,
                            'reason', reason
                          ),
                          changed_at
                   FROM grade_audit_logs;

                   DROP TABLE report_audit_log;
                   DROP TABLE grade_audit_logs;
                   DROP TABLE IF EXISTS audit_logs;"#,
            )
            .await?;
        }

        manager
            .create_index(
                Index::create()
                    .name("idx_audit_events_grade_restore")
                    .table(audit_event::Entity)
                    .col(audit_event::Column::OrgId)
                    .col(audit_event::Column::EntityType)
                    .col(audit_event::Column::EntityId)
                    .col(audit_event::Column::Source)
                    .col(audit_event::Column::CreatedAt)
                    .if_not_exists()
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let schema = sea_orm::Schema::new(manager.get_database_backend());
        let mut report_table = schema.create_table_from_entity(report_audit_log::Entity);
        report_table.if_not_exists();
        manager.create_table(report_table).await?;

        manager
            .get_connection()
            .execute_unprepared(
                r#"CREATE TABLE IF NOT EXISTS grade_audit_logs (
                     id UUID PRIMARY KEY,
                     org_id UUID NOT NULL,
                     grade_id UUID NOT NULL,
                     student_id UUID NOT NULL,
                     period_id UUID NOT NULL,
                     section_subject_id UUID NOT NULL,
                     action VARCHAR(32) NOT NULL,
                     old_score DECIMAL(10,4),
                     new_score DECIMAL(10,4),
                     old_flags_json TEXT,
                     new_flags_json TEXT,
                     reason TEXT,
                     actor_id UUID,
                     changed_at TIMESTAMPTZ NOT NULL
                   );

                   INSERT INTO report_audit_log (
                     id, org_id, actor_id, action, entity_type, entity_id, details, created_at
                   )
                   SELECT id, org_id, COALESCE(actor_id, '00000000-0000-0000-0000-000000000000'::uuid),
                          action, entity_type, entity_id, metadata, created_at
                   FROM audit_events
                   WHERE source = 'reports'
                   ON CONFLICT (id) DO NOTHING;

                   INSERT INTO grade_audit_logs (
                     id, org_id, grade_id, student_id, period_id, section_subject_id,
                     action, old_score, new_score, old_flags_json, new_flags_json,
                     reason, actor_id, changed_at
                   )
                   SELECT id, org_id, entity_id,
                          (metadata->>'student_id')::uuid,
                          (metadata->>'period_id')::uuid,
                          (metadata->>'section_subject_id')::uuid,
                          regexp_replace(action, '^grade\.', ''),
                          NULLIF(changes #>> '{score,old}', '')::numeric,
                          NULLIF(changes #>> '{score,new}', '')::numeric,
                          NULLIF(changes->'flags'->'old', 'null'::jsonb)::text,
                          NULLIF(changes->'flags'->'new', 'null'::jsonb)::text,
                          metadata->>'reason', actor_id, created_at
                   FROM audit_events
                   WHERE entity_type = 'grade' AND source = 'assessment'
                   ON CONFLICT (id) DO NOTHING;

                   DELETE FROM audit_events WHERE source = 'reports';
                   DELETE FROM audit_events WHERE entity_type = 'grade' AND source = 'assessment';

                   CREATE TABLE IF NOT EXISTS audit_logs (
                     id UUID PRIMARY KEY,
                     org_id UUID NOT NULL,
                     action TEXT NOT NULL,
                     entity_type TEXT NOT NULL,
                     entity_id UUID NOT NULL,
                     actor_id UUID NOT NULL,
                     actor_type TEXT NOT NULL,
                     details TEXT,
                     created_at TIMESTAMPTZ NOT NULL
                   );
                   INSERT INTO audit_logs (id, org_id, action, entity_type, entity_id, actor_id, actor_type, details, created_at)
                   SELECT id, org_id, action, entity_type, entity_id,
                          COALESCE(actor_id, entity_id), actor_type, metadata::text, created_at
                   FROM audit_events WHERE source = 'cli'
                   ON CONFLICT (id) DO NOTHING;
                   DELETE FROM audit_events WHERE source = 'cli';
                   CREATE INDEX IF NOT EXISTS idx_grade_audit_logs_org_grade_changed
                     ON grade_audit_logs (org_id, grade_id, changed_at);"#,
            )
            .await?;
        Ok(())
    }
}
