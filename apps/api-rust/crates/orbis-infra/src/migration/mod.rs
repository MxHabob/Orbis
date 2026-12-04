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
}
