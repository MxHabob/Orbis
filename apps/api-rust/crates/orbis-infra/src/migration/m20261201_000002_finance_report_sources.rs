use sea_orm::{ConnectionTrait, Statement};
use sea_orm_migration::prelude::*;
use uuid::Uuid;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let connection = manager.get_connection();
        connection
            .execute_unprepared(
                "CREATE INDEX IF NOT EXISTS idx_student_fees_org_due_date
                 ON student_fees (org_id, due_date)",
            )
            .await?;
        connection
            .execute_unprepared(
                "CREATE INDEX IF NOT EXISTS idx_secret_numbers_schedule_number
                 ON secret_numbers (exam_schedule_id, secret_number)",
            )
            .await?;
        connection.execute_unprepared(
            "UPDATE report_definitions SET data_provider_key = CASE code
                WHEN 'rep.finance.trial-balance' THEN 'finance.trial_balance'
                WHEN 'rep.finance.income-statement' THEN 'finance.income_statement'
                WHEN 'rep.finance.balance-sheet' THEN 'finance.balance_sheet'
                WHEN 'rep.finance.general-ledger' THEN 'finance.general_ledger'
                WHEN 'rep.finance.journal-entries' THEN 'finance.journal_entries'
                WHEN 'rep.finance.aged-receivables' THEN 'finance.student_ar'
                WHEN 'rep.finance.daily-collection' THEN 'finance.cash_collection'
                WHEN 'rep.finance.fee-installment-schedules' THEN 'finance.installments'
                WHEN 'rep.finance.unpaid-students-roster' THEN 'finance.student_ar'
                WHEN 'rep.finance.expenses' THEN 'finance.expenses'
                WHEN 'rep.exam.secret-mapping' THEN 'exam.secret_mapping'
                ELSE data_provider_key END
             WHERE code IN (
                'rep.finance.trial-balance', 'rep.finance.income-statement',
                'rep.finance.balance-sheet', 'rep.finance.general-ledger',
                'rep.finance.journal-entries', 'rep.finance.aged-receivables',
                'rep.finance.daily-collection', 'rep.finance.fee-installment-schedules',
                'rep.finance.unpaid-students-roster', 'rep.finance.expenses',
                'rep.exam.secret-mapping'
             );
             UPDATE report_definitions SET is_active = FALSE
             WHERE code IN ('rep.finance.tax-summary', 'rep.finance.refund-vouchers-log');
             UPDATE report_definitions SET parameters_json = '[{\"key\":\"date_range\",\"label\":\"Date range\",\"labelAr\":\"الفترة الزمنية\",\"paramType\":\"date_range\",\"required\":false,\"sortOrder\":0}]'
             WHERE parameters_json = '[]' AND data_provider_key IN (
                'finance.student_ar', 'finance.installments', 'finance.cash_collection',
                'finance.trial_balance', 'finance.income_statement', 'finance.balance_sheet',
                'finance.general_ledger', 'finance.journal_entries', 'finance.expenses'
             );
             UPDATE report_definitions SET required_permissions = '[\"finance:read\"]'
             WHERE required_permissions = '[]' AND data_provider_key LIKE 'finance.%';
             UPDATE report_definitions SET required_permissions = '[\"secret_number:reveal\"]',
                parameters_json = '[{\"key\":\"exam_schedule_id\",\"label\":\"Exam schedule\",\"labelAr\":\"جدول الاختبار\",\"paramType\":\"id\",\"required\":true,\"entityType\":\"exam_schedule\",\"sortOrder\":0}]'
             WHERE code = 'rep.exam.secret-mapping'",
        ).await?;

        let organizations = connection
            .query_all(Statement::from_string(
                manager.get_database_backend(),
                "SELECT id FROM organizations",
            ))
            .await?;
        let now = chrono::Utc::now();
        for row in organizations {
            let org_id: Uuid = row.try_get("", "id")?;
            connection.execute(Statement::from_sql_and_values(
                manager.get_database_backend(),
                "INSERT INTO report_definitions (id, org_id, code, name, name_ar, domain, category, description, description_ar, parameters_json, required_permissions, supported_formats, data_provider_key, is_system, is_active, sort_order, version, created_at, updated_at)
                 SELECT $1, $2, 'rep.finance.expenses', 'Posted Operating Expenses', 'تقرير المصروفات المعتمدة', 'finance', 'accounting', 'Posted expense balances from the general ledger, by account and currency', 'المصروفات المرحلة من دفتر الأستاذ حسب الحساب والعملة', '[{\"key\":\"date_range\",\"label\":\"Date range\",\"labelAr\":\"الفترة الزمنية\",\"paramType\":\"date_range\",\"required\":false,\"sortOrder\":0}]', '[\"finance:read\"]', '[\"pdf\",\"csv\",\"xlsx\",\"html\"]', 'finance.expenses', TRUE, TRUE, 58, 1, $3, $3
                 WHERE NOT EXISTS (SELECT 1 FROM report_definitions WHERE org_id = $2 AND code = 'rep.finance.expenses')",
                vec![Uuid::new_v4().into(), org_id.into(), now.into()],
            )).await?;
            connection
                .execute(Statement::from_sql_and_values(
                    manager.get_database_backend(),
                    "INSERT INTO report_definitions (id, org_id, code, name, name_ar, domain, category, description, description_ar, parameters_json, required_permissions, supported_formats, data_provider_key, is_system, is_active, sort_order, version, created_at, updated_at)
                     SELECT $1, $2, 'rep.exam.secret-marking-roster', 'Secret Number Exam Marking Roster', 'كشف رصد الاختبار بالرقم السري دون أسماء', 'exam', 'control', 'Anonymous marking roster with secret and seating numbers, scoped to one exam schedule', 'كشف رصد مجهول الهوية يربط الرقم السري ورقم الجلوس بجدول اختبار واحد', '[{\"key\":\"exam_schedule_id\",\"label\":\"Exam schedule\",\"labelAr\":\"جدول الاختبار\",\"paramType\":\"id\",\"required\":true,\"entityType\":\"exam_schedule\",\"sortOrder\":0}]', '[\"grade:write\"]', '[\"pdf\",\"csv\",\"xlsx\",\"html\"]', 'exam.secret_marking_roster', TRUE, TRUE, 43, 1, $3, $3
                     WHERE NOT EXISTS (SELECT 1 FROM report_definitions WHERE org_id = $2 AND code = 'rep.exam.secret-marking-roster')",
                    vec![Uuid::new_v4().into(), org_id.into(), now.into()],
                ))
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS idx_student_fees_org_due_date")
            .await?;
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS idx_secret_numbers_schedule_number")
            .await?;
        manager.get_connection().execute_unprepared(
            "UPDATE report_definitions SET data_provider_key = 'finance.fee_collection'
             WHERE code IN (
                'rep.finance.trial-balance', 'rep.finance.income-statement',
                'rep.finance.balance-sheet', 'rep.finance.general-ledger',
                'rep.finance.journal-entries', 'rep.finance.aged-receivables',
                'rep.finance.daily-collection', 'rep.finance.fee-installment-schedules',
                'rep.finance.unpaid-students-roster'
             );
             UPDATE report_definitions SET is_active = TRUE
             WHERE code IN ('rep.finance.tax-summary', 'rep.finance.refund-vouchers-log');
             UPDATE report_definitions SET parameters_json = '[]'
             WHERE parameters_json = '[{\"key\":\"date_range\",\"label\":\"Date range\",\"labelAr\":\"الفترة الزمنية\",\"paramType\":\"date_range\",\"required\":false,\"sortOrder\":0}]'
               AND data_provider_key LIKE 'finance.%';
             UPDATE report_definitions SET required_permissions = '[]'
             WHERE required_permissions = '[\"finance:read\"]' AND data_provider_key LIKE 'finance.%';
             UPDATE report_definitions SET data_provider_key = 'exam.attendance_sheet', required_permissions = '[]', parameters_json = '[]'
             WHERE code = 'rep.exam.secret-mapping';
             DELETE FROM report_definitions WHERE code = 'rep.finance.expenses' AND data_provider_key = 'finance.expenses';
             DELETE FROM report_definitions WHERE code = 'rep.exam.secret-marking-roster' AND data_provider_key = 'exam.secret_marking_roster'",
        ).await?;
        Ok(())
    }
}
