use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Phase::Table)
                    .add_column(
                        ColumnDef::new(Phase::SecondPlaceSlots)
                            .small_integer()
                            .null(),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Phase::Table)
                    .drop_column(Phase::SecondPlaceSlots)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum Phase {
    Table,
    SecondPlaceSlots,
}
