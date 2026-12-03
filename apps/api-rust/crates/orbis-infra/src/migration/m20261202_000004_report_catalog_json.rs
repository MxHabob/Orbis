use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let cleanup_sql = if manager.get_database_backend() == sea_orm::DbBackend::Sqlite {
            r#"UPDATE report_definitions
               SET parameters_json = REPLACE(parameters_json, char(92) || '"', '"'),
                   required_permissions = REPLACE(required_permissions, char(92) || '"', '"'),
                   version = version + 1,
                   updated_at = CURRENT_TIMESTAMP
               WHERE is_system = TRUE
                 AND (instr(parameters_json, char(92)) > 0
                      OR instr(required_permissions, char(92)) > 0)"#
        } else {
            r#"UPDATE report_definitions
               SET parameters_json = REPLACE(parameters_json, CHR(92) || '"', '"'),
                   required_permissions = REPLACE(required_permissions, CHR(92) || '"', '"'),
                   version = version + 1,
                   updated_at = CURRENT_TIMESTAMP
               WHERE is_system = TRUE
                 AND (POSITION(CHR(92) IN parameters_json) > 0
                      OR POSITION(CHR(92) IN required_permissions) > 0)"#
        };
        manager
            .get_connection()
            .execute_unprepared(cleanup_sql)
            .await?;
        manager
            .get_connection()
            .execute_unprepared(
                r#"UPDATE report_definitions
                   SET parameters_json = CASE data_provider_key
                       WHEN 'academic.term_result' THEN '[{"key":"student_id","label":"Student","labelAr":"الطالب","paramType":"id","required":false,"entityType":"student","sortOrder":0},{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":1},{"key":"class_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":2}]'
                       WHEN 'academic.annual_result' THEN '[{"key":"student_id","label":"Student","labelAr":"الطالب","paramType":"id","required":false,"entityType":"student","sortOrder":0},{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":1},{"key":"year_id","label":"Academic year","labelAr":"العام الدراسي","paramType":"id","required":false,"entityType":"academic_calendar","sortOrder":2},{"key":"class_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":3}]'
                       WHEN 'academic.certificate' THEN '[{"key":"student_id","label":"Student","labelAr":"الطالب","paramType":"id","required":false,"entityType":"student","sortOrder":0},{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":1},{"key":"year_id","label":"Academic year","labelAr":"العام الدراسي","paramType":"id","required":false,"entityType":"academic_calendar","sortOrder":2},{"key":"class_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":3}]'
                       ELSE parameters_json
                   END,
                   version = version + 1,
                   updated_at = CURRENT_TIMESTAMP
                   WHERE is_system = TRUE
                     AND parameters_json = '[]'
                     AND data_provider_key IN ('academic.term_result', 'academic.annual_result', 'academic.certificate')"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        // Keep corrected JSON on rollback: restoring malformed defaults would
        // make existing report definitions unreadable again.
        Ok(())
    }
}
