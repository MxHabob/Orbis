use sea_orm::{ConnectionTrait, Statement};
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let (code, name, name_ar, entity, kind, size, orientation, document) =
            crate::repositories::template_catalog::default_yemen_preprinted_certificate();
        let uuid = if db.get_database_backend() == sea_orm::DbBackend::Sqlite {
            "randomblob(16)"
        } else {
            "gen_random_uuid()"
        };
        db.execute(Statement::from_sql_and_values(
            db.get_database_backend(),
            format!("INSERT INTO report_templates
             (id, org_id, code, name, name_ar, description, description_ar, document_type,
              entity_type, status, version, published_version, published_at, published_by,
              page_size, orientation, margins_json, document_json, locale, tags,
              is_system, is_default, created_by, created_at, updated_at)
             SELECT {uuid}, src.org_id, $1, $2, $3, $2, $3, $4, $5,
                    'published', 1, 1, src.created_at, src.created_by, $6, $7,
                    $8, $9, 'ar', src.tags, TRUE, FALSE, src.created_by, src.created_at, src.created_at
             FROM report_templates src
             WHERE src.code = 'academic.student-certificate-yemeni'
               AND src.deleted_at IS NULL AND src.is_system = TRUE
               AND NOT EXISTS (SELECT 1 FROM report_templates existing
                               WHERE existing.org_id = src.org_id AND existing.code = $1)"),
            vec![
                code.into(), name.into(), name_ar.into(), kind.into(), entity.into(),
                size.into(), orientation.into(),
                document["meta"]["pageSetup"]["margins"].to_string().into(),
                document.to_string().into(),
            ],
        ))
        .await?;
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        // Preserve any organization edits and published revisions.
        Ok(())
    }
}
