use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 1. Add is_deprived (الحرمان) flag to grades table
        if !manager.has_column("grades", "is_deprived").await? {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("grades"))
                        .add_column(
                            ColumnDef::new(Alias::new("is_deprived"))
                                .boolean()
                                .not_null()
                                .default(false),
                        )
                        .to_owned(),
                )
                .await?;
        }

        // 2. Create immutable grade_audit_logs table for full edit history
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("grade_audit_logs"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("org_id")).uuid().not_null())
                    .col(ColumnDef::new(Alias::new("grade_id")).uuid().not_null())
                    .col(ColumnDef::new(Alias::new("student_id")).uuid().not_null())
                    .col(ColumnDef::new(Alias::new("period_id")).uuid().not_null())
                    .col(
                        ColumnDef::new(Alias::new("section_subject_id"))
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("action"))
                            .string_len(32)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("old_score"))
                            .decimal_len(10, 4)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("new_score"))
                            .decimal_len(10, 4)
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("old_flags_json")).text().null())
                    .col(ColumnDef::new(Alias::new("new_flags_json")).text().null())
                    .col(ColumnDef::new(Alias::new("reason")).text().null())
                    .col(ColumnDef::new(Alias::new("actor_id")).uuid().null())
                    .col(
                        ColumnDef::new(Alias::new("changed_at"))
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;

        // 3. Composite scale indexes for multi-million-row academic workloads
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_grades_org_period_subj_student")
                    .table(Alias::new("grades"))
                    .col(Alias::new("org_id"))
                    .col(Alias::new("period_id"))
                    .col(Alias::new("section_subject_id"))
                    .col(Alias::new("student_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_grades_org_student_period")
                    .table(Alias::new("grades"))
                    .col(Alias::new("org_id"))
                    .col(Alias::new("student_id"))
                    .col(Alias::new("period_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_enrollments_org_section_period_status")
                    .table(Alias::new("enrollments"))
                    .col(Alias::new("org_id"))
                    .col(Alias::new("section_id"))
                    .col(Alias::new("period_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_result_snapshots_org_cal_type_state")
                    .table(Alias::new("result_snapshots"))
                    .col(Alias::new("org_id"))
                    .col(Alias::new("calendar_id"))
                    .col(Alias::new("result_type"))
                    .col(Alias::new("state"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_grade_audit_logs_org_grade_changed")
                    .table(Alias::new("grade_audit_logs"))
                    .col(Alias::new("org_id"))
                    .col(Alias::new("grade_id"))
                    .col(Alias::new("changed_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("grade_audit_logs"))
                    .if_exists()
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
