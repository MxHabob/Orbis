use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(LessonSubstitutions::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(LessonSubstitutions::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(LessonSubstitutions::OrgId).uuid().not_null())
                    .col(
                        ColumnDef::new(LessonSubstitutions::PeriodId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(LessonSubstitutions::ScheduledLessonId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(LessonSubstitutions::SubstituteDate)
                            .date()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(LessonSubstitutions::OriginalTeacherId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(LessonSubstitutions::SubstituteTeacherId)
                            .uuid()
                            .not_null(),
                    )
                    .col(ColumnDef::new(LessonSubstitutions::Notes).text().null())
                    .col(
                        ColumnDef::new(LessonSubstitutions::Status)
                            .string()
                            .not_null()
                            .default("assigned"),
                    )
                    .col(ColumnDef::new(LessonSubstitutions::CreatedBy).uuid().null())
                    .col(
                        ColumnDef::new(LessonSubstitutions::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(LessonSubstitutions::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_lesson_substitutions_unique")
                    .if_not_exists()
                    .unique()
                    .table(LessonSubstitutions::Table)
                    .col(LessonSubstitutions::OrgId)
                    .col(LessonSubstitutions::ScheduledLessonId)
                    .col(LessonSubstitutions::SubstituteDate)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(LessonSubstitutions::Table).to_owned())
            .await?;
        Ok(())
    }
}

#[derive(DeriveIden)]
enum LessonSubstitutions {
    Table,
    Id,
    OrgId,
    PeriodId,
    ScheduledLessonId,
    SubstituteDate,
    OriginalTeacherId,
    SubstituteTeacherId,
    Notes,
    Status,
    CreatedBy,
    CreatedAt,
    UpdatedAt,
}
