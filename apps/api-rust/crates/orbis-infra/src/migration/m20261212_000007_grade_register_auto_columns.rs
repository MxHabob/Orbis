use sea_orm::{ConnectionTrait, Statement};
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let design =
            crate::repositories::template_catalog::default_teacher_manual_grade_sheet_template();
        db.execute(Statement::from_sql_and_values(
            db.get_database_backend(),
            "UPDATE report_templates SET document_json = $1
             WHERE code = $2 AND document_json LIKE '%\"tgs-register-grid\"%'
               AND is_system = TRUE AND status = 'published'
               AND version = 1 AND published_version = 1
               AND updated_at = created_at AND deleted_at IS NULL",
            [design.7.to_string().into(), design.0.into()],
        ))
        .await?;
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
