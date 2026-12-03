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
                   SET data_provider_key = 'finance.aged_receivables',
                       parameters_json = '[{"key":"date_range","label":"Due-date range","labelAr":"فترة الاستحقاق","paramType":"date_range","required":false,"sortOrder":0}]',
                       version = version + 1,
                       updated_at = CURRENT_TIMESTAMP
                   WHERE code = 'rep.finance.aged-receivables'
                     AND is_system = TRUE;

                   UPDATE report_definitions
                   SET parameters_json = '[{"key":"student_id","label":"Student","labelAr":"الطالب","paramType":"id","required":false,"entityType":"student","sortOrder":0}]',
                       version = version + 1,
                       updated_at = CURRENT_TIMESTAMP
                   WHERE code = 'rep.finance.student-statement'
                     AND is_system = TRUE
                     AND parameters_json = '[]';

                   UPDATE report_definitions
                   SET is_active = FALSE,
                       version = version + 1,
                       updated_at = CURRENT_TIMESTAMP
                   WHERE code IN (
                       'rep.finance.family-statement',
                       'rep.finance.scholarships-audit',
                       'rep.finance.revenue-realization'
                   ) AND is_system = TRUE;"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        // Do not reactivate report definitions that have no truthful provider.
        Ok(())
    }
}
