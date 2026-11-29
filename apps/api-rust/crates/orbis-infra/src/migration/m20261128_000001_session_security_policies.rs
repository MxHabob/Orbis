use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let columns: [(&str, ColumnDef); 10] = [
            (
                "previous_refresh_token",
                ColumnDef::new(Alias::new("previous_refresh_token"))
                    .text()
                    .null()
                    .to_owned(),
            ),
            (
                "platform",
                ColumnDef::new(Alias::new("platform"))
                    .string_len(32)
                    .not_null()
                    .default("web")
                    .to_owned(),
            ),
            (
                "revoked_reason",
                ColumnDef::new(Alias::new("revoked_reason"))
                    .string_len(128)
                    .null()
                    .to_owned(),
            ),
            (
                "absolute_expires_at",
                ColumnDef::new(Alias::new("absolute_expires_at"))
                    .timestamp_with_time_zone()
                    .null()
                    .to_owned(),
            ),
            (
                "rotated_at",
                ColumnDef::new(Alias::new("rotated_at"))
                    .timestamp_with_time_zone()
                    .null()
                    .to_owned(),
            ),
            (
                "client_ip",
                ColumnDef::new(Alias::new("client_ip"))
                    .string_len(128)
                    .null()
                    .to_owned(),
            ),
            (
                "user_agent",
                ColumnDef::new(Alias::new("user_agent"))
                    .text()
                    .null()
                    .to_owned(),
            ),
            (
                "device_name",
                ColumnDef::new(Alias::new("device_name"))
                    .string_len(255)
                    .null()
                    .to_owned(),
            ),
            (
                "device_os",
                ColumnDef::new(Alias::new("device_os"))
                    .string_len(128)
                    .null()
                    .to_owned(),
            ),
            (
                "device_browser",
                ColumnDef::new(Alias::new("device_browser"))
                    .string_len(128)
                    .null()
                    .to_owned(),
            ),
        ];

        for (col_name, mut col_def) in columns {
            if !manager.has_column("user_sessions", col_name).await? {
                manager
                    .alter_table(
                        Table::alter()
                            .table(Alias::new("user_sessions"))
                            .add_column(&mut col_def)
                            .to_owned(),
                    )
                    .await?;
            }
        }

        let indexes = [
            ("idx_user_sessions_user_id", "user_id"),
            ("idx_user_sessions_family_id", "family_id"),
            ("idx_user_sessions_refresh_token", "refresh_token"),
            ("idx_user_sessions_prev_refresh", "previous_refresh_token"),
        ];
        for (idx_name, col) in indexes {
            manager
                .create_index(
                    Index::create()
                        .name(idx_name)
                        .table(Alias::new("user_sessions"))
                        .col(Alias::new(col))
                        .if_not_exists()
                        .to_owned(),
                )
                .await?;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for idx_name in [
            "idx_user_sessions_prev_refresh",
            "idx_user_sessions_refresh_token",
            "idx_user_sessions_family_id",
            "idx_user_sessions_user_id",
        ] {
            manager
                .drop_index(
                    Index::drop()
                        .name(idx_name)
                        .table(Alias::new("user_sessions"))
                        .if_exists()
                        .to_owned(),
                )
                .await?;
        }

        for col_name in [
            "device_browser",
            "device_os",
            "device_name",
            "user_agent",
            "client_ip",
            "rotated_at",
            "absolute_expires_at",
            "revoked_reason",
            "platform",
            "previous_refresh_token",
        ] {
            if manager.has_column("user_sessions", col_name).await? {
                manager
                    .alter_table(
                        Table::alter()
                            .table(Alias::new("user_sessions"))
                            .drop_column(Alias::new(col_name))
                            .to_owned(),
                    )
                    .await?;
            }
        }
        Ok(())
    }
}
