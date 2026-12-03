use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"UPDATE report_definitions
                   SET description = 'Recorded report activity and persistent audit events for system changes',
                       description_ar = 'سجل عمليات التقارير وأحداث التدقيق الدائمة لتغييرات النظام المسجلة',
                       version = version + 1,
                       updated_at = CURRENT_TIMESTAMP
                   WHERE code = 'rep.admin.audit-trail-log'
                     AND is_system = TRUE"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"UPDATE report_definitions
                   SET description = 'Audit trail of critical user actions, permission checks, and data changes',
                       description_ar = 'سجل العمليات الحساسة وتعديلات البيانات وحركات الدخول للنظام',
                       version = version + 1,
                       updated_at = CURRENT_TIMESTAMP
                   WHERE code = 'rep.admin.audit-trail-log'
                     AND is_system = TRUE"#,
            )
            .await?;
        Ok(())
    }
}
