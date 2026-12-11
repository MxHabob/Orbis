use sea_orm::{ConnectionTrait, Statement};
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let layouts = [
            ("academic.teacher-manual-grade-sheet", "%\"tgs-table\"%"),
            (
                "academic.student-manual-attendance-sheet",
                "%\"att-table\"%",
            ),
            ("academic.class-schedule", "%\"sched-matrix\"%"),
        ];
        let templates = crate::repositories::template_catalog::get_master_template_definitions();
        for (code, old_layout) in layouts {
            let design = templates
                .iter()
                .find(|template| template.0 == code)
                .ok_or_else(|| DbErr::Custom(format!("Missing default print layout: {code}")))?;
            let body = design.7.to_string();
            let margins = design.7["meta"]["pageSetup"]["margins"].to_string();
            db.execute(Statement::from_sql_and_values(
                db.get_database_backend(),
                "UPDATE report_templates
                 SET document_json = $1, margins_json = $2, page_size = 'A4',
                     orientation = 'portrait', page_width_mm = NULL, page_height_mm = NULL
                 WHERE code = $3 AND document_json LIKE $4 AND is_system = TRUE
                   AND status = 'published' AND version = 1 AND published_version = 1
                   AND updated_at = created_at AND deleted_at IS NULL",
                vec![body.into(), margins.into(), code.into(), old_layout.into()],
            ))
            .await?;
        }
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        // Existing organizations may now use or customize the updated paper layouts.
        Ok(())
    }
}
