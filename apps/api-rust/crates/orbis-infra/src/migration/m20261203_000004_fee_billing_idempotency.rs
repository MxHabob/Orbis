use super::ensure_no_rows;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if !manager.has_column("student_fees", "billing_key").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(StudentFees::Table)
                        .add_column(ColumnDef::new(StudentFees::BillingKey).string().null())
                        .to_owned(),
                )
                .await?;
        }

        manager
            .get_connection()
            .execute_unprepared(
                r#"UPDATE student_fees AS sf
                   SET billing_key = CASE
                     WHEN ft.frequency = 'once' THEN
                       'mandatory:' || sf.fee_template_id || ':student:' || sf.student_id || ':once'
                     ELSE
                       'mandatory:' || sf.fee_template_id || ':student:' || sf.student_id || ':period:' || sf.period_id
                   END
                   FROM fee_templates AS ft
                   WHERE ft.id = sf.fee_template_id
                     AND ft.org_id = sf.org_id
                     AND sf.billing_key IS NULL
                     AND sf.status NOT IN ('cancelled', 'refunded')
                     AND sf.notes LIKE 'Auto-assigned mandatory fee: %'"#,
            )
            .await?;
        ensure_no_rows(
            manager,
            "SELECT org_id, billing_key FROM student_fees WHERE billing_key IS NOT NULL GROUP BY org_id, billing_key HAVING COUNT(*) > 1",
            "Duplicate active mandatory fee billing keys exist; reconcile student fee invoices before enabling idempotency",
        ).await?;
        manager.get_connection().execute_unprepared(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_student_fees_org_billing_key ON student_fees (org_id, billing_key) WHERE billing_key IS NOT NULL"
        ).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS idx_student_fees_org_billing_key")
            .await?;
        if manager.has_column("student_fees", "billing_key").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(StudentFees::Table)
                        .drop_column(StudentFees::BillingKey)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}

#[derive(Iden)]
enum StudentFees {
    Table,
    BillingKey,
}
