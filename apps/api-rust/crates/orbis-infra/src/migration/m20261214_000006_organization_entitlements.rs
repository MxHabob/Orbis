use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(OrganizationEntitlements::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(OrganizationEntitlements::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(OrganizationEntitlements::OrganizationId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(OrganizationEntitlements::ModuleId)
                            .string_len(64)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(OrganizationEntitlements::Enabled)
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(OrganizationEntitlements::ConfigJson)
                            .text()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(OrganizationEntitlements::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_org_entitlements_org_module")
                    .table(OrganizationEntitlements::Table)
                    .col(OrganizationEntitlements::OrganizationId)
                    .col(OrganizationEntitlements::ModuleId)
                    .unique()
                    .if_not_exists()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(OrganizationEntitlements::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum OrganizationEntitlements {
    Table,
    Id,
    OrganizationId,
    ModuleId,
    Enabled,
    ConfigJson,
    UpdatedAt,
}
