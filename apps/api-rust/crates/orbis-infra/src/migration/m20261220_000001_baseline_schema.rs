use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, QueryFilter, Schema,
    Set, Statement, TransactionTrait,
};
use sea_orm_migration::prelude::*;
use uuid::Uuid;

use super::baseline_lms;
use crate::models::{
    academic_calendar, academic_period, account, account_balance, assessment_scheme, attendance,
    audit_event, behavior_record, cost_center, currency, custom_field_definition,
    discount_template, document, document_requirement, employee, enrollment, exam_committee,
    exam_committee_assignment, exam_custody_log, exam_proctor, exam_schedule, exam_session,
    exchange_rate, fee_template, folder, gpa_record, grade, grade_import_row, group,
    group_permission,
    integration::{integration_config, integration_secret},
    jobs, journal_entry, journal_entry_line, lesson_substitution, mfa_factor, mfa_recovery_code,
    notification, notification_preference, org_unit, organization, override_request, payment,
    period_type, person, prerequisite, progression_detail, progression_job,
    report::{
        report_definition, report_template, report_template_binding, report_template_version,
    },
    result_snapshot, role, role_permission, room, scheduled_lesson, seating_number, secret_number,
    section, section_subject, sequence_counter, student, student_fee, student_guardian, subject,
    time_slot, user, user_device, user_group_membership, user_identity, user_role_assignment,
    user_session,
    workflow::{workflow_action, workflow_execution, workflow_rule},
};

#[derive(DeriveMigrationName)]
pub struct Migration;

const MULVERSE_ACCOUNT_NAME_EN: &str = "Mulverse Subscriptions Payable";
const MULVERSE_ACCOUNT_NAME_AR: &str = "مستحقات اشتراكات مالفيرس";

const LMS_PERMISSIONS: [(&str, &str); 6] = [
    ("lms", "course:read"),
    ("lms", "course:write"),
    ("lms", "grade:write"),
    ("lms", "quiz:attempt"),
    ("lms", "discussion:write"),
    ("lms", "analytics:read"),
];

const LIVE_PERMISSIONS: [(&str, &str); 3] = [
    ("live", "session:read"),
    ("live", "session:manage"),
    ("live", "session:join"),
];

async fn create_table_from_entity<E>(manager: &SchemaManager<'_>, entity: E) -> Result<(), DbErr>
where
    E: sea_orm::EntityTrait,
{
    let builder = manager.get_database_backend();
    let schema = Schema::new(builder);
    let mut stmt = schema.create_table_from_entity(entity);
    stmt.if_not_exists();
    manager.create_table(stmt).await
}

async fn add_column_if_missing(
    manager: &SchemaManager<'_>,
    table: &str,
    col_name: &str,
    sql_def: &str,
) -> Result<(), DbErr> {
    if manager.has_table(table).await? && !manager.has_column(table, col_name).await? {
        manager
            .get_connection()
            .execute_unprepared(&format!(
                "ALTER TABLE {table} ADD COLUMN {col_name} {sql_def}"
            ))
            .await?;
    }
    Ok(())
}

/// Ensures `accounts` exists (recovering from an interrupted rebuild if needed)
/// and ensures `accounts.currency_code` is nullable on SQLite.
async fn ensure_sqlite_accounts_healthy(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    if manager.get_database_backend() != DbBackend::Sqlite {
        return Ok(());
    }

    let conn = manager.get_connection();
    if !manager.has_table("accounts").await? {
        if manager.has_table("accounts__nullable_fix").await? {
            conn.execute_unprepared("ALTER TABLE accounts__nullable_fix RENAME TO accounts;")
                .await?;
        } else {
            create_table_from_entity(manager, account::Entity).await?;
        }
    }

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

/// Ensures `journal_entry_lines` uses REAL affinity on SQLite so `Decimal` values like `1.0`
/// do not decode with an integer affinity mismatch.
async fn ensure_sqlite_journal_entry_lines_real_affinity(
    manager: &SchemaManager<'_>,
) -> Result<(), DbErr> {
    if manager.get_database_backend() != DbBackend::Sqlite {
        return Ok(());
    }
    let conn = manager.get_connection();
    let cols = conn
        .query_all(Statement::from_string(
            DbBackend::Sqlite,
            "PRAGMA table_info('journal_entry_lines')".to_string(),
        ))
        .await?;

    let needs_rebuild = cols.iter().any(|row| {
        let name: String = row.try_get("", "name").unwrap_or_default();
        let col_type: String = row
            .try_get::<String>("", "type")
            .unwrap_or_default()
            .to_ascii_uppercase();
        matches!(
            name.as_str(),
            "debit_amount"
                | "credit_amount"
                | "exchange_rate"
                | "base_debit_amount"
                | "base_credit_amount"
        ) && (col_type.contains("NUMERIC") || col_type.contains("DECIMAL"))
    });

    if !needs_rebuild {
        return Ok(());
    }

    let txn = conn.begin().await?;
    txn.execute_unprepared("PRAGMA defer_foreign_keys = ON;")
        .await?;
    txn.execute_unprepared(
        "DROP TABLE IF EXISTS journal_entry_lines__real_fix;
         CREATE TABLE journal_entry_lines__real_fix (
            id BLOB NOT NULL PRIMARY KEY,
            journal_entry_id BLOB NOT NULL,
            account_id BLOB NOT NULL,
            debit_amount REAL NOT NULL DEFAULT 0.0,
            credit_amount REAL NOT NULL DEFAULT 0.0,
            currency_code TEXT NULL,
            exchange_rate REAL NOT NULL DEFAULT 1.0,
            base_debit_amount REAL NOT NULL DEFAULT 0.0,
            base_credit_amount REAL NOT NULL DEFAULT 0.0,
            org_unit_id BLOB NULL,
            cost_center_id BLOB NULL,
            line_index INTEGER NOT NULL DEFAULT 0,
            description TEXT NULL,
            entity_type TEXT NULL,
            entity_id BLOB NULL
         );
         INSERT INTO journal_entry_lines__real_fix (
            id, journal_entry_id, account_id,
            debit_amount, credit_amount, currency_code,
            exchange_rate, base_debit_amount, base_credit_amount,
            org_unit_id, cost_center_id, line_index,
            description, entity_type, entity_id
         )
         SELECT
            id, journal_entry_id, account_id,
            CAST(COALESCE(debit_amount, 0.0) AS REAL),
            CAST(COALESCE(credit_amount, 0.0) AS REAL),
            currency_code,
            CAST(COALESCE(exchange_rate, 1.0) AS REAL),
            CAST(COALESCE(base_debit_amount, 0.0) AS REAL),
            CAST(COALESCE(base_credit_amount, 0.0) AS REAL),
            org_unit_id, cost_center_id, COALESCE(line_index, 0),
            description, entity_type, entity_id
         FROM journal_entry_lines;
         DROP TABLE journal_entry_lines;
         ALTER TABLE journal_entry_lines__real_fix RENAME TO journal_entry_lines;",
    )
    .await?;
    txn.commit().await?;

    Ok(())
}

async fn create_all_tables(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    // 1. Organization & IAM
    create_table_from_entity(manager, organization::Entity).await?;
    create_table_from_entity(manager, org_unit::Entity).await?;
    create_table_from_entity(manager, person::Entity).await?;
    create_table_from_entity(manager, user::Entity).await?;
    create_table_from_entity(manager, user_session::Entity).await?;
    create_table_from_entity(manager, role::Entity).await?;
    create_table_from_entity(manager, role_permission::Entity).await?;
    create_table_from_entity(manager, user_role_assignment::Entity).await?;
    create_table_from_entity(manager, user_identity::Entity).await?;
    create_table_from_entity(manager, mfa_factor::Entity).await?;
    create_table_from_entity(manager, mfa_recovery_code::Entity).await?;
    create_table_from_entity(manager, user_device::Entity).await?;

    // 2. Employee & Groups
    create_table_from_entity(manager, employee::Entity).await?;
    create_table_from_entity(manager, group::Entity).await?;
    create_table_from_entity(manager, user_group_membership::Entity).await?;
    create_table_from_entity(manager, group_permission::Entity).await?;

    // 3. Academic Structure
    create_table_from_entity(manager, academic_calendar::Entity).await?;
    create_table_from_entity(manager, period_type::Entity).await?;
    create_table_from_entity(manager, academic_period::Entity).await?;
    create_table_from_entity(manager, subject::Entity).await?;
    create_table_from_entity(manager, prerequisite::Entity).await?;
    create_table_from_entity(manager, section::Entity).await?;
    create_table_from_entity(manager, assessment_scheme::Entity).await?;
    create_table_from_entity(manager, section_subject::Entity).await?;

    // 4. Student Lifecycle
    create_table_from_entity(manager, student::Entity).await?;
    create_table_from_entity(manager, enrollment::Entity).await?;
    create_table_from_entity(manager, student_guardian::Entity).await?;
    create_table_from_entity(manager, progression_job::Entity).await?;
    create_table_from_entity(manager, progression_detail::Entity).await?;
    create_table_from_entity(manager, override_request::Entity).await?;

    // 5. Assessment & Grading
    create_table_from_entity(manager, grade::Entity).await?;
    create_table_from_entity(manager, gpa_record::Entity).await?;
    create_table_from_entity(manager, attendance::Entity).await?;
    create_table_from_entity(manager, behavior_record::Entity).await?;
    create_table_from_entity(manager, result_snapshot::Entity).await?;
    create_table_from_entity(manager, grade_import_row::Entity).await?;

    // 6. Exams & Control
    create_table_from_entity(manager, exam_session::Entity).await?;
    create_table_from_entity(manager, exam_schedule::Entity).await?;
    create_table_from_entity(manager, exam_proctor::Entity).await?;
    create_table_from_entity(manager, seating_number::Entity).await?;
    create_table_from_entity(manager, secret_number::Entity).await?;
    create_table_from_entity(manager, exam_committee::Entity).await?;
    create_table_from_entity(manager, exam_committee_assignment::Entity).await?;
    create_table_from_entity(manager, exam_custody_log::Entity).await?;

    // 7. Finance & Accounting
    create_table_from_entity(manager, currency::Entity).await?;
    create_table_from_entity(manager, exchange_rate::Entity).await?;
    create_table_from_entity(manager, account::Entity).await?;
    create_table_from_entity(manager, cost_center::Entity).await?;
    create_table_from_entity(manager, account_balance::Entity).await?;
    create_table_from_entity(manager, journal_entry::Entity).await?;
    create_table_from_entity(manager, journal_entry_line::Entity).await?;
    create_table_from_entity(manager, fee_template::Entity).await?;
    create_table_from_entity(manager, discount_template::Entity).await?;
    create_table_from_entity(manager, student_fee::Entity).await?;
    create_table_from_entity(manager, payment::Entity).await?;

    // 8. Documents & Storage
    create_table_from_entity(manager, document::Entity).await?;
    create_table_from_entity(manager, folder::Entity).await?;
    create_table_from_entity(manager, document_requirement::Entity).await?;
    create_table_from_entity(manager, custom_field_definition::Entity).await?;

    // 9. Integration, Automation, Notifications, Jobs & Audit
    create_table_from_entity(manager, integration_config::Entity).await?;
    create_table_from_entity(manager, integration_secret::Entity).await?;
    create_table_from_entity(manager, workflow_rule::Entity).await?;
    create_table_from_entity(manager, workflow_action::Entity).await?;
    create_table_from_entity(manager, workflow_execution::Entity).await?;
    create_table_from_entity(manager, jobs::Entity).await?;
    create_table_from_entity(manager, audit_event::Entity).await?;
    create_table_from_entity(manager, notification::Entity).await?;
    create_table_from_entity(manager, notification_preference::Entity).await?;

    // 10. Reporting
    create_table_from_entity(manager, report_definition::Entity).await?;
    create_table_from_entity(manager, report_template::Entity).await?;
    create_table_from_entity(manager, report_template_version::Entity).await?;
    create_table_from_entity(manager, report_template_binding::Entity).await?;

    // 11. Scheduling & Rooms
    create_table_from_entity(manager, room::Entity).await?;
    create_table_from_entity(manager, time_slot::Entity).await?;
    create_table_from_entity(manager, scheduled_lesson::Entity).await?;
    create_table_from_entity(manager, lesson_substitution::Entity).await?;

    // 12. Infrastructure & Entitlements
    create_table_from_entity(manager, sequence_counter::Entity).await?;
    manager
        .create_table(
            Table::create()
                .table(Alias::new("organization_entitlements"))
                .if_not_exists()
                .col(
                    ColumnDef::new(Alias::new("id"))
                        .uuid()
                        .not_null()
                        .primary_key(),
                )
                .col(
                    ColumnDef::new(Alias::new("organization_id"))
                        .uuid()
                        .not_null(),
                )
                .col(
                    ColumnDef::new(Alias::new("module_id"))
                        .string_len(64)
                        .not_null(),
                )
                .col(
                    ColumnDef::new(Alias::new("enabled"))
                        .boolean()
                        .not_null()
                        .default(true),
                )
                .col(ColumnDef::new(Alias::new("config_json")).text().null())
                .col(
                    ColumnDef::new(Alias::new("updated_at"))
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .to_owned(),
        )
        .await?;

    // 13. LMS & Live
    baseline_lms::create_lms_tables(manager).await?;
    create_live_tables(manager).await?;

    Ok(())
}

async fn create_live_tables(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(Alias::new("live_sessions"))
                .if_not_exists()
                .col(
                    ColumnDef::new(Alias::new("id"))
                        .uuid()
                        .not_null()
                        .primary_key(),
                )
                .col(ColumnDef::new(Alias::new("org_id")).uuid().not_null())
                .col(
                    ColumnDef::new(Alias::new("section_subject_id"))
                        .uuid()
                        .null(),
                )
                .col(
                    ColumnDef::new(Alias::new("scheduled_lesson_id"))
                        .uuid()
                        .null(),
                )
                .col(ColumnDef::new(Alias::new("lms_lesson_id")).uuid().null())
                .col(ColumnDef::new(Alias::new("host_user_id")).uuid().not_null())
                .col(
                    ColumnDef::new(Alias::new("title"))
                        .string_len(255)
                        .not_null(),
                )
                .col(
                    ColumnDef::new(Alias::new("title_ar"))
                        .string_len(255)
                        .null(),
                )
                .col(
                    ColumnDef::new(Alias::new("provider"))
                        .string_len(32)
                        .not_null()
                        .default("livekit"),
                )
                .col(
                    ColumnDef::new(Alias::new("room_name"))
                        .string_len(128)
                        .not_null(),
                )
                .col(
                    ColumnDef::new(Alias::new("external_join_url"))
                        .text()
                        .null(),
                )
                .col(
                    ColumnDef::new(Alias::new("status"))
                        .string_len(32)
                        .not_null()
                        .default("scheduled"),
                )
                .col(
                    ColumnDef::new(Alias::new("scheduled_start_at"))
                        .timestamp_with_time_zone()
                        .null(),
                )
                .col(
                    ColumnDef::new(Alias::new("started_at"))
                        .timestamp_with_time_zone()
                        .null(),
                )
                .col(
                    ColumnDef::new(Alias::new("ended_at"))
                        .timestamp_with_time_zone()
                        .null(),
                )
                .col(
                    ColumnDef::new(Alias::new("recording_storage_key"))
                        .string_len(512)
                        .null(),
                )
                .col(ColumnDef::new(Alias::new("settings_json")).text().null())
                .col(
                    ColumnDef::new(Alias::new("created_at"))
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(
                    ColumnDef::new(Alias::new("updated_at"))
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .to_owned(),
        )
        .await?;

    manager
        .create_table(
            Table::create()
                .table(Alias::new("live_session_participants"))
                .if_not_exists()
                .col(
                    ColumnDef::new(Alias::new("id"))
                        .uuid()
                        .not_null()
                        .primary_key(),
                )
                .col(ColumnDef::new(Alias::new("org_id")).uuid().not_null())
                .col(ColumnDef::new(Alias::new("session_id")).uuid().not_null())
                .col(ColumnDef::new(Alias::new("user_id")).uuid().null())
                .col(ColumnDef::new(Alias::new("student_id")).uuid().null())
                .col(
                    ColumnDef::new(Alias::new("role"))
                        .string_len(32)
                        .not_null()
                        .default("student"),
                )
                .col(
                    ColumnDef::new(Alias::new("joined_at"))
                        .timestamp_with_time_zone()
                        .null(),
                )
                .col(
                    ColumnDef::new(Alias::new("left_at"))
                        .timestamp_with_time_zone()
                        .null(),
                )
                .col(
                    ColumnDef::new(Alias::new("duration_secs"))
                        .integer()
                        .not_null()
                        .default(0),
                )
                .col(
                    ColumnDef::new(Alias::new("attendance_marked"))
                        .boolean()
                        .not_null()
                        .default(false),
                )
                .col(
                    ColumnDef::new(Alias::new("created_at"))
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(
                    ColumnDef::new(Alias::new("updated_at"))
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .to_owned(),
        )
        .await
}

async fn ensure_legacy_columns_and_fixes(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    let backend = manager.get_database_backend();
    let conn = manager.get_connection();
    let uuid_type = if backend == DbBackend::Postgres {
        "UUID NULL"
    } else {
        "TEXT NULL"
    };
    let dec_type = if backend == DbBackend::Postgres {
        "NUMERIC(20, 4)"
    } else {
        "REAL"
    };
    let rate_type = if backend == DbBackend::Postgres {
        "NUMERIC(10, 4)"
    } else {
        "REAL"
    };
    let bool_false = if backend == DbBackend::Postgres {
        "BOOLEAN NOT NULL DEFAULT FALSE"
    } else {
        "INTEGER NOT NULL DEFAULT 0"
    };
    let bool_true = if backend == DbBackend::Postgres {
        "BOOLEAN NOT NULL DEFAULT TRUE"
    } else {
        "INTEGER NOT NULL DEFAULT 1"
    };
    let ts_type = if backend == DbBackend::Postgres {
        "TIMESTAMPTZ NULL"
    } else {
        "TEXT NULL"
    };
    let json_type = if backend == DbBackend::Postgres {
        "JSONB NULL"
    } else {
        "TEXT NULL"
    };

    // Drop legacy tables superseded by unified tables
    conn.execute_unprepared("DROP TABLE IF EXISTS fiscal_years;")
        .await?;
    conn.execute_unprepared("DROP TABLE IF EXISTS autopilot_tasks;")
        .await?;
    conn.execute_unprepared("DROP TABLE IF EXISTS report_jobs;")
        .await?;
    conn.execute_unprepared("DROP TABLE IF EXISTS report_audit_log;")
        .await?;
    conn.execute_unprepared("DROP TABLE IF EXISTS grade_audit_logs;")
        .await?;
    conn.execute_unprepared("DROP TABLE IF EXISTS audit_logs;")
        .await?;

    // Accounts table health + legacy columns
    ensure_sqlite_accounts_healthy(manager).await?;
    if manager.has_column("accounts", "balances").await? {
        conn.execute_unprepared("ALTER TABLE accounts DROP COLUMN balances;")
            .await?;
    }
    add_column_if_missing(manager, "accounts", "entity_type", "TEXT NULL").await?;
    add_column_if_missing(manager, "accounts", "entity_id", uuid_type).await?;
    add_column_if_missing(manager, "accounts", "allow_multi_currency", bool_true).await?;
    add_column_if_missing(manager, "accounts", "org_unit_id", uuid_type).await?;
    if backend == DbBackend::Postgres {
        conn.execute_unprepared("ALTER TABLE accounts ALTER COLUMN currency_code DROP NOT NULL;")
            .await?;
    }

    // Finance & Accounting
    add_column_if_missing(manager, "academic_calendars", "closing_entry_id", uuid_type).await?;
    add_column_if_missing(manager, "org_units", "clearing_account_id", uuid_type).await?;
    add_column_if_missing(manager, "journal_entries", "calendar_id", uuid_type).await?;
    add_column_if_missing(manager, "journal_entries", "period_id", uuid_type).await?;
    add_column_if_missing(manager, "journal_entries", "document_type", "TEXT NULL").await?;
    add_column_if_missing(manager, "journal_entry_lines", "currency_code", "TEXT NULL").await?;
    add_column_if_missing(
        manager,
        "journal_entry_lines",
        "exchange_rate",
        &format!("{dec_type} NOT NULL DEFAULT 1.0"),
    )
    .await?;
    add_column_if_missing(
        manager,
        "journal_entry_lines",
        "base_debit_amount",
        &format!("{dec_type} NOT NULL DEFAULT 0.0"),
    )
    .await?;
    add_column_if_missing(
        manager,
        "journal_entry_lines",
        "base_credit_amount",
        &format!("{dec_type} NOT NULL DEFAULT 0.0"),
    )
    .await?;
    add_column_if_missing(manager, "journal_entry_lines", "org_unit_id", uuid_type).await?;
    add_column_if_missing(manager, "journal_entry_lines", "cost_center_id", uuid_type).await?;
    add_column_if_missing(
        manager,
        "journal_entry_lines",
        "line_index",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    ensure_sqlite_journal_entry_lines_real_affinity(manager).await?;

    add_column_if_missing(
        manager,
        "fee_templates",
        "tax_rate",
        &format!("{rate_type} NOT NULL DEFAULT 0.0"),
    )
    .await?;
    add_column_if_missing(manager, "fee_templates", "is_tax_inclusive", bool_false).await?;
    add_column_if_missing(manager, "student_fees", "billing_key", "TEXT NULL").await?;
    add_column_if_missing(
        manager,
        "student_fees",
        "subtotal_amount",
        &format!("{dec_type} NOT NULL DEFAULT 0.0"),
    )
    .await?;
    add_column_if_missing(
        manager,
        "student_fees",
        "tax_rate",
        &format!("{rate_type} NOT NULL DEFAULT 0.0"),
    )
    .await?;
    add_column_if_missing(
        manager,
        "student_fees",
        "tax_amount",
        &format!("{dec_type} NOT NULL DEFAULT 0.0"),
    )
    .await?;
    add_column_if_missing(
        manager,
        "currencies",
        "symbol_position",
        "TEXT NOT NULL DEFAULT 'after'",
    )
    .await?;

    // HR & People
    add_column_if_missing(manager, "employees", "compensation", json_type).await?;
    add_column_if_missing(manager, "persons", "normalized_name", "TEXT NULL").await?;

    // Academics & Grades
    add_column_if_missing(
        manager,
        "assessment_schemes",
        "source_document",
        "TEXT NULL",
    )
    .await?;
    add_column_if_missing(
        manager,
        "assessment_schemes",
        "source_authority",
        "TEXT NULL",
    )
    .await?;
    add_column_if_missing(
        manager,
        "assessment_schemes",
        "verification_status",
        "TEXT NULL",
    )
    .await?;
    add_column_if_missing(manager, "assessment_schemes", "effective_date", ts_type).await?;
    add_column_if_missing(
        manager,
        "assessment_schemes",
        "policy_version",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    add_column_if_missing(
        manager,
        "assessment_schemes",
        "min_attendance_ratio",
        "DOUBLE PRECISION NULL",
    )
    .await?;
    add_column_if_missing(
        manager,
        "assessment_schemes",
        "pass_threshold",
        "DOUBLE PRECISION NULL",
    )
    .await?;
    add_column_if_missing(
        manager,
        "academic_periods",
        "assessment_scheme_id",
        uuid_type,
    )
    .await?;
    add_column_if_missing(manager, "sections", "assessment_scheme_id", uuid_type).await?;
    add_column_if_missing(
        manager,
        "subjects",
        "default_assessment_scheme_id",
        uuid_type,
    )
    .await?;
    add_column_if_missing(
        manager,
        "progression_details",
        "target_enrollment_id",
        uuid_type,
    )
    .await?;
    add_column_if_missing(
        manager,
        "academic_override_requests",
        "approval_policy_version",
        "INTEGER NULL",
    )
    .await?;
    add_column_if_missing(manager, "grades", "is_excused", bool_false).await?;
    add_column_if_missing(manager, "grades", "is_deprived", bool_false).await?;
    add_column_if_missing(manager, "grades", "component_code", "TEXT NULL").await?;
    add_column_if_missing(manager, "grades", "component_type", "TEXT NULL").await?;
    add_column_if_missing(manager, "grades", "exam_session_id", uuid_type).await?;
    add_column_if_missing(manager, "grades", "exam_schedule_id", uuid_type).await?;
    add_column_if_missing(manager, "grades", "secret_number_id", uuid_type).await?;
    add_column_if_missing(manager, "grade_import_rows", "enrollment_id", uuid_type).await?;
    add_column_if_missing(manager, "rooms", "is_exam_hall", bool_false).await?;
    add_column_if_missing(manager, "attendances", "exam_session_id", uuid_type).await?;
    add_column_if_missing(manager, "attendances", "exam_schedule_id", uuid_type).await?;
    add_column_if_missing(manager, "attendances", "committee_id", uuid_type).await?;

    // Exams & Control
    add_column_if_missing(manager, "exam_sessions", "name_ar", "TEXT NULL").await?;
    add_column_if_missing(
        manager,
        "exam_sessions",
        "session_type",
        "TEXT NOT NULL DEFAULT 'final'",
    )
    .await?;
    add_column_if_missing(
        manager,
        "exam_sessions",
        "institution_scope",
        "TEXT NOT NULL DEFAULT 'school'",
    )
    .await?;
    add_column_if_missing(
        manager,
        "exam_sessions",
        "control_policy",
        if backend == DbBackend::Postgres {
            "JSONB NOT NULL DEFAULT '{}'::jsonb"
        } else {
            "TEXT NOT NULL DEFAULT '{}'"
        },
    )
    .await?;
    add_column_if_missing(manager, "exam_sessions", "seating_locked", bool_false).await?;
    add_column_if_missing(manager, "exam_sessions", "secrets_locked", bool_false).await?;
    add_column_if_missing(manager, "exam_sessions", "grades_approved_at", ts_type).await?;
    add_column_if_missing(manager, "exam_sessions", "grades_approved_by", uuid_type).await?;
    add_column_if_missing(manager, "exam_sessions", "results_published_at", ts_type).await?;

    add_column_if_missing(manager, "exam_schedules", "org_id", uuid_type).await?;
    add_column_if_missing(manager, "exam_schedules", "subject_id", uuid_type).await?;
    add_column_if_missing(manager, "exam_schedules", "grade_level_id", uuid_type).await?;
    add_column_if_missing(manager, "exam_schedules", "section_id", uuid_type).await?;
    add_column_if_missing(
        manager,
        "exam_schedules",
        "max_score",
        "DOUBLE PRECISION NULL",
    )
    .await?;
    add_column_if_missing(
        manager,
        "exam_schedules",
        "passing_score",
        "DOUBLE PRECISION NULL",
    )
    .await?;
    add_column_if_missing(
        manager,
        "exam_schedules",
        "exam_type",
        "TEXT NOT NULL DEFAULT 'written'",
    )
    .await?;
    add_column_if_missing(manager, "exam_schedules", "component_code", "TEXT NULL").await?;
    add_column_if_missing(manager, "exam_schedules", "notes", "TEXT NULL").await?;

    add_column_if_missing(manager, "seating_numbers", "org_id", uuid_type).await?;
    add_column_if_missing(manager, "seating_numbers", "committee_id", uuid_type).await?;
    add_column_if_missing(manager, "seating_numbers", "grade_level_id", uuid_type).await?;
    add_column_if_missing(manager, "seating_numbers", "section_id", uuid_type).await?;
    add_column_if_missing(
        manager,
        "seating_numbers",
        "sort_order",
        "INTEGER NOT NULL DEFAULT 0",
    )
    .await?;
    add_column_if_missing(manager, "seating_numbers", "is_locked", bool_false).await?;

    add_column_if_missing(manager, "secret_numbers", "org_id", uuid_type).await?;
    add_column_if_missing(manager, "secret_numbers", "exam_session_id", uuid_type).await?;
    add_column_if_missing(
        manager,
        "secret_numbers",
        "format",
        "TEXT NOT NULL DEFAULT 'numeric'",
    )
    .await?;
    add_column_if_missing(manager, "secret_numbers", "is_delivered", bool_false).await?;
    add_column_if_missing(manager, "secret_numbers", "delivered_at", ts_type).await?;
    add_column_if_missing(manager, "secret_numbers", "delivered_by", uuid_type).await?;
    add_column_if_missing(manager, "secret_numbers", "is_locked", bool_false).await?;

    // User Sessions
    add_column_if_missing(
        manager,
        "user_sessions",
        "previous_refresh_token",
        "TEXT NULL",
    )
    .await?;
    add_column_if_missing(
        manager,
        "user_sessions",
        "platform",
        "TEXT NOT NULL DEFAULT 'web'",
    )
    .await?;
    add_column_if_missing(manager, "user_sessions", "revoked_reason", "TEXT NULL").await?;
    add_column_if_missing(manager, "user_sessions", "absolute_expires_at", ts_type).await?;
    add_column_if_missing(manager, "user_sessions", "rotated_at", ts_type).await?;
    add_column_if_missing(manager, "user_sessions", "client_ip", "TEXT NULL").await?;
    add_column_if_missing(manager, "user_sessions", "user_agent", "TEXT NULL").await?;
    add_column_if_missing(manager, "user_sessions", "device_name", "TEXT NULL").await?;
    add_column_if_missing(manager, "user_sessions", "device_os", "TEXT NULL").await?;
    add_column_if_missing(manager, "user_sessions", "device_browser", "TEXT NULL").await?;

    Ok(())
}

async fn create_all_indexes_and_triggers(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    let db = manager.get_connection();
    let backend = manager.get_database_backend();

    let indexes = [
        // Academic & Enrollment
        "CREATE INDEX IF NOT EXISTS idx_enrollments_student_period ON enrollments (student_id, period_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_enrollments_unique ON enrollments (org_id, student_id, period_id, section_id, attempt_number)",
        "CREATE INDEX IF NOT EXISTS idx_enrollments_org_section_period_status ON enrollments (org_id, section_id, period_id, status)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_section_subjects_unique ON section_subjects (org_id, section_id, subject_id, period_id)",
        "CREATE INDEX IF NOT EXISTS idx_sections_org ON sections (org_id, section_type)",
        "CREATE INDEX IF NOT EXISTS idx_sections_code ON sections (org_id, code)",
        "CREATE INDEX IF NOT EXISTS idx_sections_assessment_scheme ON sections (assessment_scheme_id)",
        "CREATE INDEX IF NOT EXISTS idx_periods_calendar ON academic_periods (calendar_id)",
        "CREATE INDEX IF NOT EXISTS idx_periods_org ON academic_periods (org_id)",
        "CREATE INDEX IF NOT EXISTS idx_academic_periods_scheme ON academic_periods (assessment_scheme_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_period_types_org_code ON period_types (org_id, code)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_subjects_org_code ON subjects (org_id, code)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_prerequisites_unique ON prerequisites (org_id, subject_id, prerequisite_subject_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_assessment_schemes_single_default ON assessment_schemes (org_id) WHERE is_default = TRUE",
        "CREATE INDEX IF NOT EXISTS idx_progression_details_target_enrollment ON progression_details (target_enrollment_id) WHERE target_enrollment_id IS NOT NULL",
        // Students & Grades
        "CREATE INDEX IF NOT EXISTS idx_students_org ON students (org_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_students_org_number ON students (org_id, student_number)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_students_org_person ON students (org_id, person_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_guardians_student_guardian ON student_guardians (student_id, guardian_id)",
        "CREATE INDEX IF NOT EXISTS idx_grades_section_subject_period ON grades (section_subject_id, period_id)",
        "CREATE INDEX IF NOT EXISTS idx_grades_student_period ON grades (student_id, period_id)",
        "CREATE INDEX IF NOT EXISTS idx_grades_org_period_subj_student ON grades (org_id, period_id, section_subject_id, student_id)",
        "CREATE INDEX IF NOT EXISTS idx_grades_org_student_period ON grades (org_id, student_id, period_id)",
        "CREATE INDEX IF NOT EXISTS idx_grades_exam_schedule ON grades (exam_schedule_id) WHERE exam_schedule_id IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_grades_unique_component_code_ci ON grades (org_id, student_id, section_subject_id, period_id, LOWER(COALESCE(component_code, '')))",
        "CREATE INDEX IF NOT EXISTS idx_result_snapshots_scope ON result_snapshots (org_id, period_id, result_type, state)",
        "CREATE INDEX IF NOT EXISTS idx_result_snapshots_learner_key ON result_snapshots (org_id, learner_id, result_key, revision)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_grade_import_rows_job_row ON grade_import_rows (job_id, row_number)",
        "CREATE INDEX IF NOT EXISTS idx_grade_import_rows_org_job ON grade_import_rows (org_id, job_id, row_number)",
        // Attendance & Behavior
        "CREATE INDEX IF NOT EXISTS idx_attendances_student_date ON attendances (student_id, attendance_date)",
        "CREATE INDEX IF NOT EXISTS idx_attendances_org_section_date ON attendances (org_id, section_id, attendance_date)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_attendances_lesson_unique ON attendances (student_id, scheduled_lesson_id, attendance_date) WHERE scheduled_lesson_id IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_attendances_legacy_unique ON attendances (student_id, section_subject_id, attendance_date) WHERE scheduled_lesson_id IS NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_attendances_exam_schedule_student ON attendances (exam_schedule_id, student_id) WHERE exam_schedule_id IS NOT NULL",
        "CREATE INDEX IF NOT EXISTS idx_behavior_records_org_student ON behavior_records (org_id, student_id)",
        // Exams & Control
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_exam_schedules_session_offering ON exam_schedules (exam_session_id, section_subject_id) WHERE section_subject_id IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_exam_committees_session_code ON exam_committees (exam_session_id, code)",
        "CREATE INDEX IF NOT EXISTS idx_exam_committees_session ON exam_committees (exam_session_id, sort_order)",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_committee_assign_session_student ON exam_committee_assignments (exam_session_id, student_id) WHERE exam_schedule_id IS NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_committee_assign_schedule_student ON exam_committee_assignments (exam_schedule_id, student_id) WHERE exam_schedule_id IS NOT NULL",
        "CREATE INDEX IF NOT EXISTS idx_committee_assign_committee ON exam_committee_assignments (committee_id, seat_position)",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_schedule_number ON secret_numbers (exam_schedule_id, trim(secret_number)) WHERE exam_schedule_id IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_schedule_student ON secret_numbers (exam_schedule_id, student_id) WHERE exam_schedule_id IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_number ON secret_numbers (exam_session_id, trim(secret_number)) WHERE exam_schedule_id IS NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_secret_numbers_session_student ON secret_numbers (exam_session_id, student_id) WHERE exam_schedule_id IS NULL",
        "CREATE INDEX IF NOT EXISTS idx_exam_custody_session_schedule ON exam_custody_logs (exam_session_id, exam_schedule_id)",
        // Finance
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_exchange_rates_org_pair_effective ON exchange_rates (org_id, base_currency_id, target_currency_id, effective_date)",
        "CREATE INDEX IF NOT EXISTS idx_payments_student ON payments (student_id)",
        "CREATE INDEX IF NOT EXISTS idx_payments_org_date ON payments (org_id, paid_at)",
        "CREATE INDEX IF NOT EXISTS idx_student_fees_student_period ON student_fees (student_id, period_id)",
        "CREATE INDEX IF NOT EXISTS idx_student_fees_org_status ON student_fees (org_id, status)",
        "CREATE INDEX IF NOT EXISTS idx_student_fees_org_due_date ON student_fees (org_id, due_date)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_cost_centers_org_code ON cost_centers (org_id, code)",
        "CREATE INDEX IF NOT EXISTS idx_cost_centers_org_path ON cost_centers (org_id, path)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_account_balances_unique_key ON account_balances (org_id, account_id, balance_key)",
        "CREATE INDEX IF NOT EXISTS idx_account_balances_lookup ON account_balances (org_id, account_id, currency_code)",
        "CREATE INDEX IF NOT EXISTS idx_account_balances_dims ON account_balances (org_id, calendar_id, org_unit_id, cost_center_id)",
        "CREATE INDEX IF NOT EXISTS idx_journal_entries_org_date ON journal_entries (org_id, accounting_date)",
        "CREATE INDEX IF NOT EXISTS idx_journal_entries_source ON journal_entries (org_id, source_type, source_id)",
        "CREATE INDEX IF NOT EXISTS idx_journal_entry_lines_entry ON journal_entry_lines (journal_entry_id)",
        "CREATE INDEX IF NOT EXISTS idx_jel_entry_id ON journal_entry_lines (journal_entry_id)",
        "CREATE INDEX IF NOT EXISTS idx_jel_account_id ON journal_entry_lines (account_id)",
        "CREATE INDEX IF NOT EXISTS idx_jel_cost_center_id ON journal_entry_lines (cost_center_id)",
        "CREATE INDEX IF NOT EXISTS idx_journal_lines_dims ON journal_entry_lines (account_id, currency_code, org_unit_id, cost_center_id)",
        // Employees, IAM, Sessions & Groups
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_employees_org_number ON employees (org_id, employee_number)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_employees_org_person ON employees (org_id, person_id)",
        "CREATE INDEX IF NOT EXISTS idx_users_org ON users (org_id)",
        "CREATE INDEX IF NOT EXISTS idx_users_person ON users (person_id)",
        "CREATE INDEX IF NOT EXISTS idx_user_sessions_access_token ON user_sessions (token)",
        "CREATE INDEX IF NOT EXISTS idx_user_sessions_user_id ON user_sessions (user_id)",
        "CREATE INDEX IF NOT EXISTS idx_user_sessions_family_id ON user_sessions (family_id)",
        "CREATE INDEX IF NOT EXISTS idx_user_sessions_refresh_token ON user_sessions (refresh_token)",
        "CREATE INDEX IF NOT EXISTS idx_user_sessions_prev_refresh ON user_sessions (previous_refresh_token)",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_groups_org_name ON groups (org_id, name)",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_group_membership_org_user_group ON user_group_memberships (org_id, user_id, group_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_group_permission_org_group_permission ON group_permissions (org_id, group_id, permission)",
        // Documents, Reports, Scheduling, Jobs, Audit, Entitlements, Live
        "CREATE INDEX IF NOT EXISTS idx_documents_org ON documents (org_id)",
        "CREATE INDEX IF NOT EXISTS idx_documents_entity ON documents (entity_type, entity_id)",
        "CREATE INDEX IF NOT EXISTS idx_documents_folder ON documents (folder_id)",
        "CREATE INDEX IF NOT EXISTS idx_report_definitions_org ON report_definitions (org_id, domain, category)",
        "CREATE INDEX IF NOT EXISTS idx_scheduled_lessons_section ON scheduled_lessons (section_subject_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_lesson_substitutions_unique ON lesson_substitutions (org_id, scheduled_lesson_id, substitute_date)",
        "CREATE UNIQUE INDEX IF NOT EXISTS uq_time_slots_period_day_index ON time_slots (period_id, day_of_week, slot_index)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_sequence_counters_unique ON sequence_counters (org_id, sequence_type, academic_calendar)",
        "CREATE INDEX IF NOT EXISTS idx_jobs_org_type_status_created ON jobs (org_id, job_type, status, created_at DESC)",
        "CREATE INDEX IF NOT EXISTS idx_jobs_queue ON jobs (status, scheduled_at, created_at)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_jobs_idempotency ON jobs (org_id, job_type, idempotency_key)",
        "CREATE INDEX IF NOT EXISTS idx_audit_events_org_created ON audit_events (org_id, created_at)",
        "CREATE INDEX IF NOT EXISTS idx_audit_events_entity_created ON audit_events (org_id, entity_type, entity_id, created_at)",
        "CREATE INDEX IF NOT EXISTS idx_audit_events_grade_restore ON audit_events (org_id, entity_type, entity_id, source, created_at)",
        "CREATE INDEX IF NOT EXISTS idx_notifications_recipient_org ON notifications (org_id, recipient_user_id, created_at)",
        "CREATE INDEX IF NOT EXISTS idx_notifications_unread ON notifications (org_id, recipient_user_id, is_read)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_notifications_correlation ON notifications (correlation_id)",
        "CREATE INDEX IF NOT EXISTS idx_notifications_expires ON notifications (expires_at)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_notification_prefs_unique ON notification_preferences (user_id, org_id, category)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_org_entitlements_org_module ON organization_entitlements (organization_id, module_id)",
        "CREATE INDEX IF NOT EXISTS idx_live_sessions_org_status ON live_sessions (org_id, status)",
        "CREATE INDEX IF NOT EXISTS idx_live_sessions_org_section_subject ON live_sessions (org_id, section_subject_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_live_sessions_room_name_unique ON live_sessions (room_name)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_live_participants_org_session_user ON live_session_participants (org_id, session_id, user_id)",
    ];

    for stmt in indexes {
        db.execute_unprepared(stmt).await?;
    }

    // Validation triggers for SQLite
    if backend == DbBackend::Sqlite {
        let rules = [
            (
                "students",
                "status",
                "'active', 'inactive', 'on_leave', 'suspended', 'withdrawn', 'transferred_out', 'graduated', 'expelled'",
                false,
            ),
            (
                "students",
                "standing",
                "'good_standing', 'good', 'honor_list', 'warning_1', 'warning_2', 'warning_3', 'probation', 'dismissed'",
                false,
            ),
            (
                "enrollments",
                "status",
                "'active', 'pending_approval', 'on_hold', 'withdrawn', 'transferred', 'completed', 'failed', 'graduated', 'suspended'",
                false,
            ),
            (
                "enrollments",
                "study_mode",
                "'regular', 'homeschooled', 'auditor', 'visiting', 'distance_learning', 'part_time', 'exchange', 'special_needs'",
                true,
            ),
        ];
        for (table, column, allowed, nullable) in rules {
            let invalid = if nullable {
                format!("NEW.{column} IS NOT NULL AND NEW.{column} NOT IN ({allowed})")
            } else {
                format!("NEW.{column} NOT IN ({allowed})")
            };
            for operation in ["INSERT", "UPDATE"] {
                let name = format!("ck_{table}_{column}_{}", operation.to_lowercase());
                let statement = format!(
                    "CREATE TRIGGER IF NOT EXISTS {name} BEFORE {operation} ON {table} FOR EACH ROW WHEN {invalid} BEGIN SELECT RAISE(ABORT, 'Invalid {table}.{column}'); END"
                );
                db.execute_unprepared(&statement).await?;
            }
        }
        for operation in ["INSERT", "UPDATE"] {
            let name = format!("ck_attendances_org_{}", operation.to_lowercase());
            let statement = format!(
                "CREATE TRIGGER IF NOT EXISTS {name} BEFORE {operation} ON attendances FOR EACH ROW WHEN NEW.org_id IS NULL BEGIN SELECT RAISE(ABORT, 'Attendance organization is required'); END"
            );
            db.execute_unprepared(&statement).await?;
        }
    }

    Ok(())
}

async fn seed_existing_orgs(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    let db = manager.get_connection();
    let now = Utc::now();

    let orgs = organization::Entity::find().all(db).await?;
    for org in orgs {
        // 1. Seed Mulverse clearing account if missing
        let existing_accounts = account::Entity::find()
            .filter(account::Column::OrgId.eq(org.id))
            .all(db)
            .await?;

        let already_exists = existing_accounts.iter().any(|acc| {
            acc.name == MULVERSE_ACCOUNT_NAME_EN
                || acc.name_ar.as_deref() == Some(MULVERSE_ACCOUNT_NAME_AR)
        });
        if !already_exists {
            let find_by_code = |code: &str| existing_accounts.iter().find(|acc| acc.code == code);
            let chosen = if let Some(parent_2104) = find_by_code("2104") {
                ["210408", "210498", "210499"]
                    .into_iter()
                    .find(|c| find_by_code(c).is_none())
                    .map(|c| (c.to_string(), Some(parent_2104.id)))
            } else if let Some(parent_21) = find_by_code("21") {
                ["2105", "2109", "2199"]
                    .into_iter()
                    .find(|c| find_by_code(c).is_none())
                    .map(|c| (c.to_string(), Some(parent_21.id)))
            } else {
                let fallback_parent = find_by_code("2").map(|acc| acc.id);
                ["210408", "2105", "2199"]
                    .into_iter()
                    .find(|c| find_by_code(c).is_none())
                    .map(|c| (c.to_string(), fallback_parent))
            };

            if let Some((code, parent_id)) = chosen {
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
        }

        // 2. Seed LMS & Live admin permissions on org_admin / super_admin and system admin groups
        let all_perms = LMS_PERMISSIONS
            .iter()
            .chain(LIVE_PERMISSIONS.iter())
            .copied()
            .collect::<Vec<_>>();

        for role_id in ["org_admin", "super_admin"] {
            let existing_rp = role_permission::Entity::find()
                .filter(role_permission::Column::OrgId.eq(org.id))
                .filter(role_permission::Column::RoleId.eq(role_id))
                .all(db)
                .await?;

            for (resource, action) in &all_perms {
                if !existing_rp
                    .iter()
                    .any(|rp| rp.resource == *resource && rp.action == *action)
                {
                    role_permission::ActiveModel {
                        id: Set(Uuid::new_v4()),
                        role_id: Set(role_id.to_string()),
                        org_id: Set(org.id),
                        resource: Set((*resource).to_string()),
                        action: Set((*action).to_string()),
                        condition: Set(None),
                        created_at: Set(now),
                    }
                    .insert(db)
                    .await?;
                }
            }
        }

        let sys_groups = group::Entity::find()
            .filter(group::Column::OrgId.eq(org.id))
            .filter(group::Column::IsSystem.eq(true))
            .all(db)
            .await?;

        for grp in sys_groups {
            let existing_gp = group_permission::Entity::find()
                .filter(group_permission::Column::OrgId.eq(org.id))
                .filter(group_permission::Column::GroupId.eq(grp.id))
                .all(db)
                .await?;

            if !existing_gp
                .iter()
                .any(|gp| gp.permission == "organization:write")
            {
                continue;
            }

            for (resource, action) in &all_perms {
                let full_perm = format!("{resource}:{action}");
                if !existing_gp.iter().any(|gp| gp.permission == full_perm) {
                    group_permission::ActiveModel {
                        id: Set(Uuid::new_v4()),
                        org_id: Set(org.id),
                        group_id: Set(grp.id),
                        permission: Set(full_perm),
                        created_at: Set(now),
                    }
                    .insert(db)
                    .await?;
                }
            }
        }
    }

    Ok(())
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        create_all_tables(manager).await?;
        ensure_legacy_columns_and_fixes(manager).await?;
        create_all_indexes_and_triggers(manager).await?;
        seed_existing_orgs(manager).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        baseline_lms::drop_lms_tables(manager).await?;
        let db = manager.get_connection();
        let tables = [
            "live_session_participants",
            "live_sessions",
            "organization_entitlements",
            "sequence_counters",
            "lesson_substitutions",
            "scheduled_lessons",
            "time_slots",
            "rooms",
            "report_template_bindings",
            "report_template_version",
            "report_template_versions",
            "report_templates",
            "report_definitions",
            "notification_preferences",
            "notifications",
            "audit_events",
            "jobs",
            "workflow_executions",
            "workflow_actions",
            "workflow_rules",
            "integration_secrets",
            "integration_configs",
            "custom_field_definitions",
            "document_requirements",
            "folders",
            "documents",
            "payments",
            "student_fees",
            "discount_templates",
            "fee_templates",
            "journal_entry_lines",
            "journal_entries",
            "account_balances",
            "cost_centers",
            "accounts",
            "exchange_rates",
            "currencies",
            "exam_custody_logs",
            "exam_committee_assignments",
            "exam_committees",
            "secret_numbers",
            "seating_numbers",
            "exam_proctors",
            "exam_schedules",
            "exam_sessions",
            "grade_import_rows",
            "result_snapshots",
            "behavior_records",
            "attendances",
            "cumulative_gpa_records",
            "grades",
            "academic_override_requests",
            "progression_details",
            "progression_jobs",
            "student_guardians",
            "enrollments",
            "students",
            "section_subjects",
            "sections",
            "assessment_schemes",
            "prerequisites",
            "subjects",
            "academic_periods",
            "period_types",
            "academic_calendars",
            "group_permissions",
            "user_group_memberships",
            "groups",
            "employees",
            "user_devices",
            "mfa_recovery_codes",
            "mfa_factors",
            "user_identities",
            "user_role_assignments",
            "role_permissions",
            "roles",
            "user_sessions",
            "users",
            "persons",
            "org_units",
            "organizations",
        ];
        for table in tables {
            db.execute_unprepared(&format!("DROP TABLE IF EXISTS {table}"))
                .await?;
        }
        Ok(())
    }
}
