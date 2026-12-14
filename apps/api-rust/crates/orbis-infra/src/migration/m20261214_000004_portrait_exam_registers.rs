use sea_orm::{ConnectionTrait, Statement};
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let assets = crate::repositories::template_assets::load_asset_templates();
        for code in [
            "examinations.hall-register",
            "examinations.control-grade-sheet",
        ] {
            let Some(asset) = assets.iter().find(|item| item.code == code) else {
                continue;
            };
            let body = asset.document.to_string();
            let margins = asset.document["meta"]["pageSetup"]["margins"].to_string();
            db.execute(Statement::from_sql_and_values(
                db.get_database_backend(),
                "UPDATE report_templates
                 SET document_json = $1,
                     margins_json = $2,
                     page_size = 'A4',
                     orientation = 'portrait',
                     page_width_mm = NULL,
                     page_height_mm = NULL
                 WHERE code = $3 AND is_system = TRUE AND deleted_at IS NULL",
                vec![body.into(), margins.into(), code.into()],
            ))
            .await?;
        }
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
