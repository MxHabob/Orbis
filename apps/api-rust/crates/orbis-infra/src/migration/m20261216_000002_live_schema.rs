use crate::models::{group, group_permission, organization, role_permission};
use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};
use sea_orm_migration::prelude::*;
use uuid::Uuid;

#[derive(DeriveMigrationName)]
pub struct Migration;

const LIVE_PERMISSIONS: [(&str, &str); 3] = [
    ("live", "session:read"),
    ("live", "session:manage"),
    ("live", "session:join"),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 1. live_sessions
        manager
            .create_table(
                Table::create()
                    .table(LiveSessions::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(LiveSessions::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(LiveSessions::OrgId).uuid().not_null())
                    .col(ColumnDef::new(LiveSessions::SectionSubjectId).uuid().null())
                    .col(
                        ColumnDef::new(LiveSessions::ScheduledLessonId)
                            .uuid()
                            .null(),
                    )
                    .col(ColumnDef::new(LiveSessions::LmsLessonId).uuid().null())
                    .col(ColumnDef::new(LiveSessions::HostUserId).uuid().not_null())
                    .col(
                        ColumnDef::new(LiveSessions::Title)
                            .string_len(255)
                            .not_null(),
                    )
                    .col(ColumnDef::new(LiveSessions::TitleAr).string_len(255).null())
                    .col(
                        ColumnDef::new(LiveSessions::Provider)
                            .string_len(32)
                            .not_null()
                            .default("livekit"),
                    )
                    .col(
                        ColumnDef::new(LiveSessions::RoomName)
                            .string_len(128)
                            .not_null(),
                    )
                    .col(ColumnDef::new(LiveSessions::ExternalJoinUrl).text().null())
                    .col(
                        ColumnDef::new(LiveSessions::Status)
                            .string_len(32)
                            .not_null()
                            .default("scheduled"),
                    )
                    .col(
                        ColumnDef::new(LiveSessions::ScheduledStartAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessions::StartedAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessions::EndedAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessions::RecordingStorageKey)
                            .string_len(512)
                            .null(),
                    )
                    .col(ColumnDef::new(LiveSessions::SettingsJson).text().null())
                    .col(
                        ColumnDef::new(LiveSessions::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessions::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_live_sessions_org_status")
                    .table(LiveSessions::Table)
                    .col(LiveSessions::OrgId)
                    .col(LiveSessions::Status)
                    .if_not_exists()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_live_sessions_org_section_subject")
                    .table(LiveSessions::Table)
                    .col(LiveSessions::OrgId)
                    .col(LiveSessions::SectionSubjectId)
                    .if_not_exists()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_live_sessions_room_name_unique")
                    .table(LiveSessions::Table)
                    .col(LiveSessions::RoomName)
                    .unique()
                    .if_not_exists()
                    .to_owned(),
            )
            .await?;

        // 2. live_session_participants
        manager
            .create_table(
                Table::create()
                    .table(LiveSessionParticipants::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(LiveSessionParticipants::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::OrgId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::SessionId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::UserId)
                            .uuid()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::StudentId)
                            .uuid()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::Role)
                            .string_len(32)
                            .not_null()
                            .default("student"),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::JoinedAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::LeftAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::DurationSecs)
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::AttendanceMarked)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(LiveSessionParticipants::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_live_participants_org_session_user")
                    .table(LiveSessionParticipants::Table)
                    .col(LiveSessionParticipants::OrgId)
                    .col(LiveSessionParticipants::SessionId)
                    .col(LiveSessionParticipants::UserId)
                    .unique()
                    .if_not_exists()
                    .to_owned(),
            )
            .await?;

        // 3. Seed Live permissions for existing organizations (org_admin, super_admin, system admin groups)
        let db = manager.get_connection();
        let now = Utc::now();
        let orgs = organization::Entity::find().all(db).await?;
        for org in orgs {
            for role_id in ["org_admin", "super_admin"] {
                let existing = role_permission::Entity::find()
                    .filter(role_permission::Column::OrgId.eq(org.id))
                    .filter(role_permission::Column::RoleId.eq(role_id))
                    .filter(role_permission::Column::Resource.eq("live"))
                    .all(db)
                    .await?;

                for (resource, action) in LIVE_PERMISSIONS {
                    let already_present = existing
                        .iter()
                        .any(|rp| rp.resource == resource && rp.action == action);
                    if !already_present {
                        role_permission::ActiveModel {
                            id: Set(Uuid::new_v4()),
                            role_id: Set(role_id.to_string()),
                            org_id: Set(org.id),
                            resource: Set(resource.to_string()),
                            action: Set(action.to_string()),
                            condition: Set(None),
                            created_at: Set(now),
                        }
                        .insert(db)
                        .await?;
                    }
                }
            }

            let sys_groups = group::Entity::find()
                .filter(group::Column::OrgId.eq(org.id))
                .filter(group::Column::IsSystem.eq(true))
                .all(db)
                .await?;

            for grp in sys_groups {
                let existing_gp = group_permission::Entity::find()
                    .filter(group_permission::Column::OrgId.eq(org.id))
                    .filter(group_permission::Column::GroupId.eq(grp.id))
                    .all(db)
                    .await?;

                let is_admin_group = existing_gp
                    .iter()
                    .any(|gp| gp.permission == "organization:write");
                if !is_admin_group {
                    continue;
                }

                for (resource, action) in LIVE_PERMISSIONS {
                    let full_perm = format!("{resource}:{action}");
                    let already_present = existing_gp.iter().any(|gp| gp.permission == full_perm);
                    if !already_present {
                        group_permission::ActiveModel {
                            id: Set(Uuid::new_v4()),
                            org_id: Set(org.id),
                            group_id: Set(grp.id),
                            permission: Set(full_perm),
                            created_at: Set(now),
                        }
                        .insert(db)
                        .await?;
                    }
                }
            }
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(LiveSessionParticipants::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(
                Table::drop()
                    .table(LiveSessions::Table)
                    .if_exists()
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum LiveSessions {
    Table,
    Id,
    OrgId,
    SectionSubjectId,
    ScheduledLessonId,
    LmsLessonId,
    HostUserId,
    Title,
    TitleAr,
    Provider,
    RoomName,
    ExternalJoinUrl,
    Status,
    ScheduledStartAt,
    StartedAt,
    EndedAt,
    RecordingStorageKey,
    SettingsJson,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum LiveSessionParticipants {
    Table,
    Id,
    OrgId,
    SessionId,
    UserId,
    StudentId,
    Role,
    JoinedAt,
    LeftAt,
    DurationSecs,
    AttendanceMarked,
    CreatedAt,
    UpdatedAt,
}
