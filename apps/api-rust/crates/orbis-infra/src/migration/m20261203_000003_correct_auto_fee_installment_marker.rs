use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "UPDATE student_fees
                 SET installment_number = NULL
                 WHERE installment_number = 1
                   AND notes LIKE 'Auto-assigned mandatory fee: %'",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "UPDATE student_fees
                 SET installment_number = 1
                 WHERE installment_number IS NULL
                   AND notes LIKE 'Auto-assigned mandatory fee: %'",
            )
            .await?;
        Ok(())
    }
}
