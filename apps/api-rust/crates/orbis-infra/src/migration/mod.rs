pub use sea_orm_migration::prelude::*;

mod m20260101_000001_unified_schema;
mod m20261015_000001_assessment_provenance;
mod m20261017_000001_exam_session_details;
mod m20261028_000001_notifications;
mod m20261029_000001_lesson_attendance;
mod m20261030_000001_currency_symbol_position;
mod m20261031_000001_exam_hall_flag;
mod m20261104_000001_grade_absence_flag;
mod m20261105_000001_unique_student_root;
mod m20261124_000001_grade_unique_and_bulk_rollback;
mod m20261124_000002_grade_component_code;

mod m20261125_000001_exam_proctor_uniqueness;
mod m20261125_000002_autopilot_idempotency;
mod m20261125_000003_override_approval_policy;
mod m20261125_000004_refresh_stock_templates;
mod m20261125_000005_finance_ledger_indexes;
mod m20261127_000001_refresh_redesigned_stock_templates;
mod m20261127_000002_remove_monthly_exam_periods;
mod m20261128_000001_session_security_policies;
mod m20261129_000001_result_snapshots;
mod m20261129_000002_academic_scale_and_audit;
mod m20261201_000001_gpa_idempotency;
mod m20261201_000002_finance_report_sources;
mod m20261202_000001_jobs;
mod m20261202_000002_grade_import_staging;
mod m20261202_000003_admission_pipeline_report;
mod m20261202_000004_report_catalog_json;
mod m20261203_000001_grade_approval_permission;
mod m20261203_000002_grade_component_id_uniqueness;
mod m20261203_000003_correct_auto_fee_installment_marker;
mod m20261203_000004_fee_billing_idempotency;
mod m20261203_000005_catalog_code_uniqueness;
mod m20261203_000006_progression_target_enrollment;
mod m20261204_000001_finance_report_contracts;
mod m20261204_000002_grade_component_type;
mod m20261205_000001_grade_import_enrollment_target;
mod m20261206_000001_progression_jobs_shared;
mod m20261207_000001_audit_events;
mod m20261207_000002_audit_report_source;
mod m20261207_000003_unify_audit_events;
mod m20261208_000001_validate_student_enrollment_states;
mod m20261208_000002_event_dispatch_indexes;
mod m20261208_000003_attendance_tenant_scope;
mod m20261208_000004_behavior_tenant_scope;
mod m20261209_000001_secret_number_uniqueness;
mod m20261209_000002_seating_number_uniqueness;
mod m20261209_000003_time_slot_uniqueness;
mod m20261209_000004_lesson_uniqueness;
mod m20261209_000005_period_type_uniqueness;
mod m20261209_000006_exchange_rate_uniqueness;
mod m20261209_000007_group_uniqueness;
mod m20261209_000008_exam_control_accuracy;
mod m20261210_000001_person_ledger_accounts;
mod m20261210_000002_employee_compensation;
mod m20261211_000001_accounting_engine_rebuild;
mod m20261211_000002_fix_sqlite_numeric_defaults;
mod m20261211_000003_sqlite_real_affinity;
mod m20261211_000004_tax_support;
mod m20261212_000001_person_normalized_name;
mod m20261212_000002_portrait_registers;
mod m20261212_000003_ministry_certificate;
mod m20261212_000004_ministry_certificate_uuid;
mod m20261212_000005_grade_register_readability;
mod m20261212_000006_sync_withdrawn_enrollments;
mod m20261212_000007_grade_register_auto_columns;
mod m20261213_000001_lesson_substitutions;
mod m20261213_000002_assessment_scheme_integrity;
mod m20261213_000003_subject_default_scheme;
mod m20261214_000001_exam_control_erp;
mod m20261214_000002_control_system_rebuild;
mod m20261214_000003_secret_numbers_session_scope;
mod m20261214_000004_portrait_exam_registers;
mod m20261214_000005_door_sign_pagination;
mod m20261214_000006_organization_entitlements;
mod m20261214_000007_lms_schema;
mod m20261216_000001_seed_lms_admin_permissions;
mod m20261216_000002_live_schema;
mod m20261217_000001_seed_mulverse_clearing_account;
mod m20261217_000002_seed_live_admin_permissions;

pub struct Migrator;

pub(crate) async fn ensure_no_rows(
    manager: &SchemaManager<'_>,
    query: &str,
    message: &str,
) -> Result<(), sea_orm::DbErr> {
    let statement = sea_orm::Statement::from_string(
        manager.get_database_backend(),
        format!("SELECT 1 AS found FROM ({query}) AS violations LIMIT 1"),
    );
    if manager
        .get_connection()
        .query_one(statement)
        .await?
        .is_some()
    {
        return Err(sea_orm::DbErr::Custom(message.to_owned()));
    }
    Ok(())
}

pub(crate) async fn sqlite_validate_and_apply(
    manager: &SchemaManager<'_>,
    checks: &[(&str, &str)],
    statements: &[&str],
) -> Result<(), sea_orm::DbErr> {
    use sea_orm::TransactionTrait;
    for (query, message) in checks {
        ensure_no_rows(manager, query, message).await?;
    }
    let txn = manager.get_connection().begin().await?;
    for statement in statements {
        txn.execute_unprepared(statement).await?;
    }
    txn.commit().await
}

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20260101_000001_unified_schema::Migration),
            Box::new(m20261015_000001_assessment_provenance::Migration),
            Box::new(m20261017_000001_exam_session_details::Migration),
            Box::new(m20261028_000001_notifications::Migration),
            Box::new(m20261029_000001_lesson_attendance::Migration),
            Box::new(m20261030_000001_currency_symbol_position::Migration),
            Box::new(m20261031_000001_exam_hall_flag::Migration),
            Box::new(m20261104_000001_grade_absence_flag::Migration),
            Box::new(m20261105_000001_unique_student_root::Migration),
            Box::new(m20261124_000001_grade_unique_and_bulk_rollback::Migration),
            Box::new(m20261124_000002_grade_component_code::Migration),
            Box::new(m20261125_000001_exam_proctor_uniqueness::Migration),
            Box::new(m20261125_000002_autopilot_idempotency::Migration),
            Box::new(m20261125_000003_override_approval_policy::Migration),
            Box::new(m20261125_000004_refresh_stock_templates::Migration),
            Box::new(m20261125_000005_finance_ledger_indexes::Migration),
            Box::new(m20261127_000001_refresh_redesigned_stock_templates::Migration),
            Box::new(m20261127_000002_remove_monthly_exam_periods::Migration),
            Box::new(m20261128_000001_session_security_policies::Migration),
            Box::new(m20261129_000001_result_snapshots::Migration),
            Box::new(m20261129_000002_academic_scale_and_audit::Migration),
            Box::new(m20261201_000001_gpa_idempotency::Migration),
            Box::new(m20261201_000002_finance_report_sources::Migration),
            Box::new(m20261202_000001_jobs::Migration),
            Box::new(m20261202_000002_grade_import_staging::Migration),
            Box::new(m20261202_000003_admission_pipeline_report::Migration),
            Box::new(m20261202_000004_report_catalog_json::Migration),
            Box::new(m20261203_000001_grade_approval_permission::Migration),
            Box::new(m20261203_000002_grade_component_id_uniqueness::Migration),
            Box::new(m20261203_000003_correct_auto_fee_installment_marker::Migration),
            Box::new(m20261203_000004_fee_billing_idempotency::Migration),
            Box::new(m20261203_000005_catalog_code_uniqueness::Migration),
            Box::new(m20261203_000006_progression_target_enrollment::Migration),
            Box::new(m20261204_000001_finance_report_contracts::Migration),
            Box::new(m20261204_000002_grade_component_type::Migration),
            Box::new(m20261205_000001_grade_import_enrollment_target::Migration),
            Box::new(m20261206_000001_progression_jobs_shared::Migration),
            Box::new(m20261207_000001_audit_events::Migration),
            Box::new(m20261207_000002_audit_report_source::Migration),
            Box::new(m20261207_000003_unify_audit_events::Migration),
            Box::new(m20261208_000001_validate_student_enrollment_states::Migration),
            Box::new(m20261208_000002_event_dispatch_indexes::Migration),
            Box::new(m20261208_000003_attendance_tenant_scope::Migration),
            Box::new(m20261208_000004_behavior_tenant_scope::Migration),
            Box::new(m20261209_000001_secret_number_uniqueness::Migration),
            Box::new(m20261209_000002_seating_number_uniqueness::Migration),
            Box::new(m20261209_000003_time_slot_uniqueness::Migration),
            Box::new(m20261209_000004_lesson_uniqueness::Migration),
            Box::new(m20261209_000005_period_type_uniqueness::Migration),
            Box::new(m20261209_000006_exchange_rate_uniqueness::Migration),
            Box::new(m20261209_000007_group_uniqueness::Migration),
            Box::new(m20261209_000008_exam_control_accuracy::Migration),
            Box::new(m20261210_000001_person_ledger_accounts::Migration),
            Box::new(m20261210_000002_employee_compensation::Migration),
            Box::new(m20261211_000001_accounting_engine_rebuild::Migration),
            Box::new(m20261211_000002_fix_sqlite_numeric_defaults::Migration),
            Box::new(m20261211_000003_sqlite_real_affinity::Migration),
            Box::new(m20261211_000004_tax_support::Migration),
            Box::new(m20261212_000001_person_normalized_name::Migration),
            Box::new(m20261212_000002_portrait_registers::Migration),
            Box::new(m20261212_000003_ministry_certificate::Migration),
            Box::new(m20261212_000004_ministry_certificate_uuid::Migration),
            Box::new(m20261212_000005_grade_register_readability::Migration),
            Box::new(m20261212_000006_sync_withdrawn_enrollments::Migration),
            Box::new(m20261212_000007_grade_register_auto_columns::Migration),
            Box::new(m20261213_000001_lesson_substitutions::Migration),
            Box::new(m20261213_000002_assessment_scheme_integrity::Migration),
            Box::new(m20261213_000003_subject_default_scheme::Migration),
            Box::new(m20261214_000001_exam_control_erp::Migration),
            Box::new(m20261214_000002_control_system_rebuild::Migration),
            Box::new(m20261214_000003_secret_numbers_session_scope::Migration),
            Box::new(m20261214_000004_portrait_exam_registers::Migration),
            Box::new(m20261214_000005_door_sign_pagination::Migration),
            Box::new(m20261214_000006_organization_entitlements::Migration),
            Box::new(m20261214_000007_lms_schema::Migration),
            Box::new(m20261216_000001_seed_lms_admin_permissions::Migration),
            Box::new(m20261216_000002_live_schema::Migration),
            Box::new(m20261217_000001_seed_mulverse_clearing_account::Migration),
            Box::new(m20261217_000002_seed_live_admin_permissions::Migration),
        ]
    }
}

#[cfg(test)]
mod sqlite_tests {
    use super::*;

    #[tokio::test]
    async fn finance_migrations_upgrade_existing_people_tables() {
        use sea_orm::{ConnectionTrait, Database};
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE students (id TEXT, org_id TEXT);
             CREATE TABLE accounts (id TEXT, org_id TEXT, code TEXT);
             CREATE TABLE employees (id TEXT, notes TEXT);
             INSERT INTO students VALUES ('12345678-1234-1234-1234-123456789abc', 'school');
             INSERT INTO accounts VALUES ('account', 'school', '1103-STU-12345678123412341234123456789ABC');",
        ).await.unwrap();
        let manager = SchemaManager::new(&db);
        m20261210_000001_person_ledger_accounts::Migration
            .up(&manager)
            .await
            .unwrap();
        m20261210_000002_employee_compensation::Migration
            .up(&manager)
            .await
            .unwrap();
        assert!(
            manager
                .has_column("employees", "compensation")
                .await
                .unwrap()
        );
        let row = db
            .query_one(sea_orm::Statement::from_string(
                db.get_database_backend(),
                "SELECT entity_type, entity_id FROM accounts WHERE id = 'account'",
            ))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.try_get::<String>("", "entity_type").unwrap(), "student");
        assert_eq!(
            row.try_get::<String>("", "entity_id").unwrap(),
            "12345678-1234-1234-1234-123456789abc"
        );
    }

    #[tokio::test]
    async fn all_migrations_apply_to_desktop_sqlite() {
        let db = sea_orm::Database::connect("sqlite::memory:")
            .await
            .expect("connect to SQLite");
        for migration in Migrator::migrations() {
            let name = migration.name().to_string();
            Migrator::up(&db, Some(1))
                .await
                .unwrap_or_else(|error| panic!("desktop SQLite migration {name} failed: {error}"));
        }
    }

    #[tokio::test]
    async fn sqlite_ministry_certificate_migration_repairs_template_listing() {
        use crate::models::report::report_template;
        use sea_orm::{ConnectionTrait, Database, EntityTrait, Statement};
        use uuid::Uuid;

        let db = Database::connect("sqlite::memory:").await.unwrap();
        let migration_count = Migrator::migrations()
            .iter()
            .position(|migration| {
                migration.name() == m20261212_000003_ministry_certificate::Migration.name()
            })
            .unwrap() as u32;
        Migrator::up(&db, Some(migration_count)).await.unwrap();
        db.execute_unprepared(
            "INSERT INTO report_templates
                (id, org_id, code, name, document_type, entity_type, status, version,
                 page_size, orientation, margins_json, document_json, locale, is_system,
                 is_default, created_by, created_at, updated_at)
             VALUES (randomblob(16), randomblob(16), 'academic.student-certificate-yemeni',
                     'Certificate', 'REPORT', 'student', 'published', 1, 'A4', 'portrait',
                     '{}', '{}', 'ar', TRUE, TRUE, randomblob(16),
                     CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
        )
        .await
        .unwrap();

        Migrator::up(&db, Some(1)).await.unwrap();
        let templates = report_template::Entity::find().all(&db).await.unwrap();
        assert_eq!(templates.len(), 2);
        let certificate = templates
            .iter()
            .find(|template| !template.is_default)
            .unwrap();
        let id = certificate.id;
        let code = certificate.code.as_deref().unwrap();
        db.execute(Statement::from_sql_and_values(
            db.get_database_backend(),
            "UPDATE report_templates SET id = $1 WHERE code = $2",
            [id.simple().to_string().into(), code.into()],
        ))
        .await
        .unwrap();
        db.execute(Statement::from_sql_and_values(
            db.get_database_backend(),
            "UPDATE report_templates SET master_template_id = $1 WHERE is_default = TRUE",
            [id.simple().to_string().into()],
        ))
        .await
        .unwrap();
        assert!(report_template::Entity::find().all(&db).await.is_err());

        Migrator::up(&db, Some(1)).await.unwrap();
        let templates = report_template::Entity::find().all(&db).await.unwrap();
        assert_eq!(templates.len(), 2);
        let certificate = templates.iter().find(|template| template.id == id).unwrap();
        assert_eq!(certificate.code.as_deref(), Some(code));
        assert_eq!(
            templates
                .iter()
                .find(|template| template.is_default)
                .unwrap()
                .master_template_id,
            Some(id)
        );
        assert_ne!(id, Uuid::nil());
    }

    #[tokio::test]
    async fn sqlite_journal_entries_decode_decimal_one_without_integer_mismatch() {
        use crate::models::{journal_entry, journal_entry_line};
        use sea_orm::{ActiveModelTrait, EntityTrait, Set, prelude::Decimal};

        let db = sea_orm::Database::connect("sqlite::memory:")
            .await
            .expect("connect to SQLite");
        Migrator::up(&db, None).await.expect("apply migrations");

        let je_id = uuid::Uuid::new_v4();
        let org_id = uuid::Uuid::new_v4();
        let acc_id = uuid::Uuid::new_v4();
        let line_id = uuid::Uuid::new_v4();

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
            created_at: Set(chrono::Utc::now().into()),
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
        .expect("insert journal_entry");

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
        .expect("insert journal_entry_line");

        let entries = journal_entry::Entity::find()
            .all(&db)
            .await
            .expect("decode journal_entries");
        assert_eq!(entries.len(), 1);
        let lines = journal_entry_line::Entity::find()
            .all(&db)
            .await
            .expect("decode journal_entry_lines");
        assert_eq!(lines.len(), 1);

        // Also test when SQLite stores integer 1 in exchange_rate (e.g., from legacy/migrated rows)
        use sea_orm::ConnectionTrait;
        db.execute_unprepared("UPDATE journal_entries SET exchange_rate = 1; UPDATE journal_entry_lines SET exchange_rate = 1;")
            .await
            .expect("update exchange_rate to integer 1");

        let entries2 = journal_entry::Entity::find()
            .all(&db)
            .await
            .expect("decode journal_entries with integer 1 exchange_rate");
        assert_eq!(entries2.len(), 1);

        let lines2 = journal_entry_line::Entity::find()
            .all(&db)
            .await
            .expect("decode journal_entry_lines with integer 1 exchange_rate");
        assert_eq!(lines2.len(), 1);
    }

    #[tokio::test]
    async fn sqlite_real_affinity_migration_fixes_numeric_exchange_rate() {
        use crate::models::journal_entry_line;
        use sea_orm::{ConnectionTrait, EntityTrait};

        let db = sea_orm::Database::connect("sqlite::memory:")
            .await
            .expect("connect to SQLite");
        let je_id = uuid::Uuid::new_v4();
        let acc_id = uuid::Uuid::new_v4();
        let line_id = uuid::Uuid::new_v4();
        db.execute_unprepared(
            "CREATE TABLE journal_entry_lines (
                id BLOB NOT NULL PRIMARY KEY,
                journal_entry_id BLOB NOT NULL,
                account_id BLOB NOT NULL,
                debit_amount NUMERIC NOT NULL DEFAULT 0.0,
                credit_amount NUMERIC NOT NULL DEFAULT 0.0,
                currency_code TEXT NULL,
                exchange_rate NUMERIC NOT NULL DEFAULT 1.0,
                base_debit_amount NUMERIC NOT NULL DEFAULT 0.0,
                base_credit_amount NUMERIC NOT NULL DEFAULT 0.0,
                org_unit_id BLOB NULL,
                cost_center_id BLOB NULL,
                line_index INTEGER NOT NULL DEFAULT 0,
                description TEXT NULL,
                entity_type TEXT NULL,
                entity_id BLOB NULL
            );",
        )
        .await
        .unwrap();

        let to_hex =
            |u: uuid::Uuid| -> String { u.as_bytes().iter().map(|b| format!("{b:02X}")).collect() };
        db.execute_unprepared(&format!(
            "INSERT INTO journal_entry_lines (id, journal_entry_id, account_id, debit_amount, credit_amount, exchange_rate, base_debit_amount, base_credit_amount, line_index)
             VALUES (X'{}', X'{}', X'{}', 100, 0, 1, 100, 0, 0);",
            to_hex(line_id),
            to_hex(je_id),
            to_hex(acc_id),
        ))
        .await
        .unwrap();

        let manager = SchemaManager::new(&db);
        m20261211_000003_sqlite_real_affinity::Migration
            .up(&manager)
            .await
            .unwrap();

        let lines = journal_entry_line::Entity::find()
            .all(&db)
            .await
            .expect("decode journal_entry_lines after real affinity migration");
        assert_eq!(lines.len(), 1);
    }

    #[tokio::test]
    async fn control_system_rebuild_migrates_fresh_and_existing_sqlite_dbs() {
        use sea_orm::Database;
        let fresh = Database::connect("sqlite::memory:").await.unwrap();
        Migrator::up(&fresh, None)
            .await
            .expect("fresh sqlite database must migrate cleanly");

        // Running again or when institution_scope already exists must also succeed
        let manager = SchemaManager::new(&fresh);
        m20261214_000002_control_system_rebuild::Migration
            .up(&manager)
            .await
            .expect("idempotent re-run must not fail on duplicate columns");

        // Simulate a legacy DB that had an older exam_committees table without `code`
        let legacy = Database::connect("sqlite::memory:").await.unwrap();
        Migrator::up(&legacy, Some(71)).await.unwrap();
        legacy
            .execute_unprepared("CREATE TABLE IF NOT EXISTS exam_committees (id BLOB PRIMARY KEY NOT NULL, org_id BLOB NOT NULL, exam_session_id BLOB NOT NULL, name TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)")
            .await
            .unwrap();
        Migrator::up(&legacy, None).await.expect(
            "legacy sqlite database with partial exam_control_erp schema must migrate cleanly",
        );
    }
}
