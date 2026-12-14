use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{DbBackend, TransactionTrait};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let backend = manager.get_database_backend();
        if backend == DbBackend::Sqlite {
            apply_sqlite(manager).await
        } else {
            let txn = manager.get_connection().begin().await?;
            apply_postgres(&txn).await?;
            txn.commit().await
        }
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        for stmt in [
            "DROP TABLE IF EXISTS exam_custody_logs",
            "DROP TABLE IF EXISTS exam_committee_assignments",
            "DROP TABLE IF EXISTS exam_committees",
        ] {
            conn.execute_unprepared(stmt).await?;
        }
        Ok(())
    }
}

async fn sqlite_has_column(
    txn: &sea_orm_migration::sea_orm::DatabaseTransaction,
    table: &str,
    col: &str,
) -> Result<bool, DbErr> {
    use sea_orm_migration::sea_orm::{ConnectionTrait, Statement};
    let rows = txn
        .query_all(Statement::from_string(
            DbBackend::Sqlite,
            format!("PRAGMA table_info({table})"),
        ))
        .await?;
    Ok(rows.iter().any(|r| {
        r.try_get::<String>("", "name")
            .map(|n| n.eq_ignore_ascii_case(col))
            .unwrap_or(false)
    }))
}

async fn add_sqlite_col_if_missing(
    txn: &sea_orm_migration::sea_orm::DatabaseTransaction,
    table: &str,
    col: &str,
    col_def: &str,
) -> Result<(), DbErr> {
    if !sqlite_has_column(txn, table, col).await? {
        txn.execute_unprepared(&format!("ALTER TABLE {table} ADD COLUMN {col} {col_def}"))
            .await?;
    }
    Ok(())
}

async fn apply_postgres(
    txn: &sea_orm_migration::sea_orm::DatabaseTransaction,
) -> Result<(), DbErr> {
    let stmts = [
        // 1. Upgrade exam_sessions
        "ALTER TABLE exam_sessions ADD COLUMN IF NOT EXISTS institution_scope TEXT NOT NULL DEFAULT 'school'",
        "ALTER TABLE exam_sessions ADD COLUMN IF NOT EXISTS control_policy JSONB NOT NULL DEFAULT '{}'::jsonb",
        "ALTER TABLE exam_sessions ADD COLUMN IF NOT EXISTS seating_locked BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE exam_sessions ADD COLUMN IF NOT EXISTS secrets_locked BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE exam_sessions ADD COLUMN IF NOT EXISTS grades_approved_at TIMESTAMPTZ NULL",
        "ALTER TABLE exam_sessions ADD COLUMN IF NOT EXISTS grades_approved_by UUID NULL",
        "ALTER TABLE exam_sessions ADD COLUMN IF NOT EXISTS results_published_at TIMESTAMPTZ NULL",
        // 2. Upgrade exam_schedules (nullable section_subject_id for universities/institutes)
        "ALTER TABLE exam_schedules ALTER COLUMN section_subject_id DROP NOT NULL",
        "ALTER TABLE exam_schedules ADD COLUMN IF NOT EXISTS org_id UUID NULL",
        "ALTER TABLE exam_schedules ADD COLUMN IF NOT EXISTS subject_id UUID NULL",
        "ALTER TABLE exam_schedules ADD COLUMN IF NOT EXISTS grade_level_id UUID NULL",
        "ALTER TABLE exam_schedules ADD COLUMN IF NOT EXISTS section_id UUID NULL",
        "ALTER TABLE exam_schedules ADD COLUMN IF NOT EXISTS max_score DOUBLE PRECISION NULL",
        "ALTER TABLE exam_schedules ADD COLUMN IF NOT EXISTS passing_score DOUBLE PRECISION NULL",
        "ALTER TABLE exam_schedules ADD COLUMN IF NOT EXISTS exam_type TEXT NOT NULL DEFAULT 'written'",
        "ALTER TABLE exam_schedules ADD COLUMN IF NOT EXISTS component_code TEXT NULL",
        "ALTER TABLE exam_schedules ADD COLUMN IF NOT EXISTS notes TEXT NULL",
        "UPDATE exam_schedules es SET org_id = s.org_id FROM exam_sessions s WHERE es.exam_session_id = s.id AND es.org_id IS NULL",
        // 3. exam_committees
        "CREATE TABLE IF NOT EXISTS exam_committees (
            id UUID PRIMARY KEY,
            org_id UUID NOT NULL,
            exam_session_id UUID NOT NULL REFERENCES exam_sessions(id) ON DELETE CASCADE,
            room_id UUID NULL,
            code TEXT NOT NULL,
            name TEXT NOT NULL,
            name_ar TEXT NULL,
            location TEXT NULL,
            capacity INTEGER NOT NULL DEFAULT 30,
            committee_type TEXT NOT NULL DEFAULT 'independent',
            rule_group TEXT NULL,
            sort_order INTEGER NOT NULL DEFAULT 0,
            notes TEXT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_exam_committees_session_code ON exam_committees (exam_session_id, code)",
        "CREATE INDEX IF NOT EXISTS idx_exam_committees_session ON exam_committees (exam_session_id, sort_order)",
        // 4. exam_committee_assignments
        "CREATE TABLE IF NOT EXISTS exam_committee_assignments (
            id UUID PRIMARY KEY,
            org_id UUID NOT NULL,
            exam_session_id UUID NOT NULL REFERENCES exam_sessions(id) ON DELETE CASCADE,
            committee_id UUID NOT NULL REFERENCES exam_committees(id) ON DELETE CASCADE,
            exam_schedule_id UUID NULL REFERENCES exam_schedules(id) ON DELETE CASCADE,
            student_id UUID NOT NULL,
            grade_level_id UUID NULL,
            section_id UUID NULL,
            subgroup_label TEXT NULL,
            seat_position INTEGER NOT NULL DEFAULT 1,
            is_pinned BOOLEAN NOT NULL DEFAULT FALSE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_committee_assign_session_student ON exam_committee_assignments (exam_session_id, student_id) WHERE exam_schedule_id IS NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_committee_assign_schedule_student ON exam_committee_assignments (exam_schedule_id, student_id) WHERE exam_schedule_id IS NOT NULL",
        "CREATE INDEX IF NOT EXISTS idx_committee_assign_committee ON exam_committee_assignments (committee_id, seat_position)",
        // 5. Upgrade seating_numbers
        "ALTER TABLE seating_numbers ADD COLUMN IF NOT EXISTS org_id UUID NULL",
        "ALTER TABLE seating_numbers ADD COLUMN IF NOT EXISTS committee_id UUID NULL",
        "ALTER TABLE seating_numbers ADD COLUMN IF NOT EXISTS grade_level_id UUID NULL",
        "ALTER TABLE seating_numbers ADD COLUMN IF NOT EXISTS section_id UUID NULL",
        "ALTER TABLE seating_numbers ADD COLUMN IF NOT EXISTS sort_order INTEGER NOT NULL DEFAULT 0",
        "ALTER TABLE seating_numbers ADD COLUMN IF NOT EXISTS is_locked BOOLEAN NOT NULL DEFAULT FALSE",
        "UPDATE seating_numbers sn SET org_id = s.org_id FROM exam_sessions s WHERE sn.exam_session_id = s.id AND sn.org_id IS NULL",
        // 6. Upgrade secret_numbers (nullable exam_schedule_id + session-wide support + delivery)
        "ALTER TABLE secret_numbers ALTER COLUMN exam_schedule_id DROP NOT NULL",
        "ALTER TABLE secret_numbers ADD COLUMN IF NOT EXISTS org_id UUID NULL",
        "ALTER TABLE secret_numbers ADD COLUMN IF NOT EXISTS exam_session_id UUID NULL",
        "ALTER TABLE secret_numbers ADD COLUMN IF NOT EXISTS format TEXT NOT NULL DEFAULT 'numeric'",
        "ALTER TABLE secret_numbers ADD COLUMN IF NOT EXISTS is_delivered BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE secret_numbers ADD COLUMN IF NOT EXISTS delivered_at TIMESTAMPTZ NULL",
        "ALTER TABLE secret_numbers ADD COLUMN IF NOT EXISTS delivered_by UUID NULL",
        "ALTER TABLE secret_numbers ADD COLUMN IF NOT EXISTS is_locked BOOLEAN NOT NULL DEFAULT FALSE",
        "UPDATE secret_numbers sec SET exam_session_id = sch.exam_session_id FROM exam_schedules sch WHERE sec.exam_schedule_id = sch.id AND sec.exam_session_id IS NULL",
        "UPDATE secret_numbers sec SET org_id = s.org_id FROM exam_sessions s WHERE sec.exam_session_id = s.id AND sec.org_id IS NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_number ON secret_numbers (exam_session_id, btrim(secret_number)) WHERE exam_schedule_id IS NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_student ON secret_numbers (exam_session_id, student_id) WHERE exam_schedule_id IS NULL",
        // 7. Extend shared attendances table for exam hall attendance (single source of truth)
        "ALTER TABLE attendances ADD COLUMN IF NOT EXISTS exam_session_id UUID NULL",
        "ALTER TABLE attendances ADD COLUMN IF NOT EXISTS exam_schedule_id UUID NULL",
        "ALTER TABLE attendances ADD COLUMN IF NOT EXISTS committee_id UUID NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_attendances_exam_schedule_student ON attendances (exam_schedule_id, student_id) WHERE exam_schedule_id IS NOT NULL",
        // 8. exam_custody_logs (physical envelope chain-of-custody)
        "CREATE TABLE IF NOT EXISTS exam_custody_logs (
            id UUID PRIMARY KEY,
            org_id UUID NOT NULL,
            exam_session_id UUID NOT NULL REFERENCES exam_sessions(id) ON DELETE CASCADE,
            exam_schedule_id UUID NOT NULL REFERENCES exam_schedules(id) ON DELETE CASCADE,
            committee_id UUID NULL REFERENCES exam_committees(id) ON DELETE SET NULL,
            event_type TEXT NOT NULL,
            envelope_code TEXT NULL,
            seal_number TEXT NULL,
            paper_count INTEGER NOT NULL DEFAULT 0,
            absent_count INTEGER NOT NULL DEFAULT 0,
            recorded_by UUID NULL,
            verified_by UUID NULL,
            notes TEXT NULL,
            occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )",
        "CREATE INDEX IF NOT EXISTS idx_exam_custody_session_schedule ON exam_custody_logs (exam_session_id, exam_schedule_id)",
        // 9. Add exam provenance to grades
        "ALTER TABLE grades ADD COLUMN IF NOT EXISTS exam_session_id UUID NULL",
        "ALTER TABLE grades ADD COLUMN IF NOT EXISTS exam_schedule_id UUID NULL",
        "ALTER TABLE grades ADD COLUMN IF NOT EXISTS secret_number_id UUID NULL",
        "CREATE INDEX IF NOT EXISTS idx_grades_exam_schedule ON grades (exam_schedule_id) WHERE exam_schedule_id IS NOT NULL",
    ];

    for stmt in stmts {
        txn.execute_unprepared(stmt).await?;
    }
    Ok(())
}

async fn apply_sqlite(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    let txn = manager.get_connection().begin().await?;

    // 1. Upgrade exam_sessions idempotently
    add_sqlite_col_if_missing(
        &txn,
        "exam_sessions",
        "institution_scope",
        "TEXT NOT NULL DEFAULT 'school'",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_sessions",
        "control_policy",
        "TEXT NOT NULL DEFAULT '{}'",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_sessions",
        "seating_locked",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_sessions",
        "secrets_locked",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    add_sqlite_col_if_missing(&txn, "exam_sessions", "grades_approved_at", "TEXT NULL").await?;
    add_sqlite_col_if_missing(&txn, "exam_sessions", "grades_approved_by", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "exam_sessions", "results_published_at", "TEXT NULL").await?;

    // 2. Rebuild exam_schedules only if not already upgraded
    if !sqlite_has_column(&txn, "exam_schedules", "subject_id").await? {
        for stmt in [
            "CREATE TABLE exam_schedules_new (
                id BLOB PRIMARY KEY NOT NULL,
                exam_session_id BLOB NOT NULL,
                section_subject_id BLOB NULL,
                org_id BLOB NULL,
                subject_id BLOB NULL,
                grade_level_id BLOB NULL,
                section_id BLOB NULL,
                exam_date TEXT NOT NULL,
                start_time TEXT NOT NULL,
                end_time TEXT NOT NULL,
                max_score REAL NULL,
                passing_score REAL NULL,
                exam_type TEXT NOT NULL DEFAULT 'written',
                component_code TEXT NULL,
                notes TEXT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
            "INSERT INTO exam_schedules_new (id, exam_session_id, section_subject_id, org_id, exam_date, start_time, end_time, created_at, updated_at)
             SELECT es.id, es.exam_session_id, es.section_subject_id, s.org_id, es.exam_date, es.start_time, es.end_time, es.created_at, es.updated_at
             FROM exam_schedules es
             LEFT JOIN exam_sessions s ON s.id = es.exam_session_id",
            "DROP TABLE exam_schedules",
            "ALTER TABLE exam_schedules_new RENAME TO exam_schedules",
            "CREATE UNIQUE INDEX IF NOT EXISTS uq_exam_schedules_session_offering ON exam_schedules (exam_session_id, section_subject_id) WHERE section_subject_id IS NOT NULL",
        ] {
            txn.execute_unprepared(stmt).await?;
        }
    }

    // 3. exam_committees & assignments (create if missing, then ensure all columns exist before indexing)
    txn.execute_unprepared(
        "CREATE TABLE IF NOT EXISTS exam_committees (
            id BLOB PRIMARY KEY NOT NULL,
            org_id BLOB NOT NULL,
            exam_session_id BLOB NOT NULL,
            room_id BLOB NULL,
            code TEXT NOT NULL DEFAULT '',
            name TEXT NOT NULL DEFAULT '',
            name_ar TEXT NULL,
            location TEXT NULL,
            capacity INTEGER NOT NULL DEFAULT 30,
            committee_type TEXT NOT NULL DEFAULT 'independent',
            rule_group TEXT NULL,
            sort_order INTEGER NOT NULL DEFAULT 0,
            notes TEXT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )",
    )
    .await?;
    add_sqlite_col_if_missing(&txn, "exam_committees", "room_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "exam_committees", "code", "TEXT NOT NULL DEFAULT ''").await?;
    add_sqlite_col_if_missing(&txn, "exam_committees", "name", "TEXT NOT NULL DEFAULT ''").await?;
    add_sqlite_col_if_missing(&txn, "exam_committees", "name_ar", "TEXT NULL").await?;
    add_sqlite_col_if_missing(&txn, "exam_committees", "location", "TEXT NULL").await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_committees",
        "capacity",
        "INTEGER NOT NULL DEFAULT 30",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_committees",
        "committee_type",
        "TEXT NOT NULL DEFAULT 'independent'",
    )
    .await?;
    add_sqlite_col_if_missing(&txn, "exam_committees", "rule_group", "TEXT NULL").await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_committees",
        "sort_order",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    add_sqlite_col_if_missing(&txn, "exam_committees", "notes", "TEXT NULL").await?;
    txn.execute_unprepared(
        "UPDATE exam_committees SET code = substr(hex(id), 1, 8) WHERE code IS NULL OR code = ''",
    )
    .await?;
    txn.execute_unprepared("CREATE UNIQUE INDEX IF NOT EXISTS uq_exam_committees_session_code ON exam_committees (exam_session_id, code)").await?;
    txn.execute_unprepared("CREATE INDEX IF NOT EXISTS idx_exam_committees_session ON exam_committees (exam_session_id, sort_order)").await?;

    txn.execute_unprepared(
        "CREATE TABLE IF NOT EXISTS exam_committee_assignments (
            id BLOB PRIMARY KEY NOT NULL,
            org_id BLOB NOT NULL,
            exam_session_id BLOB NOT NULL,
            committee_id BLOB NOT NULL,
            exam_schedule_id BLOB NULL,
            student_id BLOB NOT NULL,
            grade_level_id BLOB NULL,
            section_id BLOB NULL,
            subgroup_label TEXT NULL,
            seat_position INTEGER NOT NULL DEFAULT 1,
            is_pinned INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_committee_assignments",
        "exam_schedule_id",
        "BLOB NULL",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_committee_assignments",
        "grade_level_id",
        "BLOB NULL",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_committee_assignments",
        "section_id",
        "BLOB NULL",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_committee_assignments",
        "subgroup_label",
        "TEXT NULL",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_committee_assignments",
        "seat_position",
        "INTEGER NOT NULL DEFAULT 1",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_committee_assignments",
        "is_pinned",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    txn.execute_unprepared("CREATE UNIQUE INDEX IF NOT EXISTS uq_committee_assign_session_student ON exam_committee_assignments (exam_session_id, student_id) WHERE exam_schedule_id IS NULL").await?;
    txn.execute_unprepared("CREATE UNIQUE INDEX IF NOT EXISTS uq_committee_assign_schedule_student ON exam_committee_assignments (exam_schedule_id, student_id) WHERE exam_schedule_id IS NOT NULL").await?;
    txn.execute_unprepared("CREATE INDEX IF NOT EXISTS idx_committee_assign_committee ON exam_committee_assignments (committee_id, seat_position)").await?;

    // 4. Upgrade seating_numbers idempotently
    add_sqlite_col_if_missing(&txn, "seating_numbers", "org_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "seating_numbers", "committee_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "seating_numbers", "grade_level_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "seating_numbers", "section_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(
        &txn,
        "seating_numbers",
        "sort_order",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "seating_numbers",
        "is_locked",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    txn.execute_unprepared("UPDATE seating_numbers SET org_id = (SELECT org_id FROM exam_sessions WHERE exam_sessions.id = seating_numbers.exam_session_id) WHERE org_id IS NULL").await?;

    // 5. Rebuild secret_numbers only if not already upgraded
    if !sqlite_has_column(&txn, "secret_numbers", "exam_session_id").await? {
        for stmt in [
            "CREATE TABLE secret_numbers_new (
                id BLOB PRIMARY KEY NOT NULL,
                org_id BLOB NULL,
                exam_session_id BLOB NULL,
                exam_schedule_id BLOB NULL,
                student_id BLOB NOT NULL,
                secret_number TEXT NOT NULL,
                format TEXT NOT NULL DEFAULT 'numeric',
                is_delivered INTEGER NOT NULL DEFAULT 0,
                delivered_at TEXT NULL,
                delivered_by BLOB NULL,
                is_locked INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
            "INSERT INTO secret_numbers_new (id, org_id, exam_session_id, exam_schedule_id, student_id, secret_number, created_at, updated_at)
             SELECT sec.id, s.org_id, sch.exam_session_id, sec.exam_schedule_id, sec.student_id, sec.secret_number, sec.created_at, sec.updated_at
             FROM secret_numbers sec
             LEFT JOIN exam_schedules sch ON sch.id = sec.exam_schedule_id
             LEFT JOIN exam_sessions s ON s.id = sch.exam_session_id",
            "DROP TABLE secret_numbers",
            "ALTER TABLE secret_numbers_new RENAME TO secret_numbers",
            "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_schedule_number ON secret_numbers (exam_schedule_id, trim(secret_number)) WHERE exam_schedule_id IS NOT NULL",
            "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_schedule_student ON secret_numbers (exam_schedule_id, student_id) WHERE exam_schedule_id IS NOT NULL",
            "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_number ON secret_numbers (exam_session_id, trim(secret_number)) WHERE exam_schedule_id IS NULL",
            "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_student ON secret_numbers (exam_session_id, student_id) WHERE exam_schedule_id IS NULL",
        ] {
            txn.execute_unprepared(stmt).await?;
        }
    }

    // 6. Extend attendances idempotently
    add_sqlite_col_if_missing(&txn, "attendances", "exam_session_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "attendances", "exam_schedule_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "attendances", "committee_id", "BLOB NULL").await?;
    txn.execute_unprepared("CREATE UNIQUE INDEX IF NOT EXISTS uq_attendances_exam_schedule_student ON attendances (exam_schedule_id, student_id) WHERE exam_schedule_id IS NOT NULL").await?;

    // 7. exam_custody_logs
    txn.execute_unprepared(
        "CREATE TABLE IF NOT EXISTS exam_custody_logs (
            id BLOB PRIMARY KEY NOT NULL,
            org_id BLOB NOT NULL,
            exam_session_id BLOB NOT NULL,
            exam_schedule_id BLOB NOT NULL,
            committee_id BLOB NULL,
            event_type TEXT NOT NULL DEFAULT 'envelope_close',
            envelope_code TEXT NULL,
            seal_number TEXT NULL,
            paper_count INTEGER NOT NULL DEFAULT 0,
            absent_count INTEGER NOT NULL DEFAULT 0,
            recorded_by BLOB NULL,
            verified_by BLOB NULL,
            notes TEXT NULL,
            occurred_at TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )",
    )
    .await?;
    add_sqlite_col_if_missing(&txn, "exam_custody_logs", "committee_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "exam_custody_logs", "envelope_code", "TEXT NULL").await?;
    add_sqlite_col_if_missing(&txn, "exam_custody_logs", "seal_number", "TEXT NULL").await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_custody_logs",
        "paper_count",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    add_sqlite_col_if_missing(
        &txn,
        "exam_custody_logs",
        "absent_count",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    txn.execute_unprepared("CREATE INDEX IF NOT EXISTS idx_exam_custody_session_schedule ON exam_custody_logs (exam_session_id, exam_schedule_id)").await?;

    // 8. Extend grades idempotently
    add_sqlite_col_if_missing(&txn, "grades", "exam_session_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "grades", "exam_schedule_id", "BLOB NULL").await?;
    add_sqlite_col_if_missing(&txn, "grades", "secret_number_id", "BLOB NULL").await?;
    txn.execute_unprepared("CREATE INDEX IF NOT EXISTS idx_grades_exam_schedule ON grades (exam_schedule_id) WHERE exam_schedule_id IS NOT NULL").await?;

    txn.commit().await
}
