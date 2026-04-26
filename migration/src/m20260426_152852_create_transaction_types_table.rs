use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let table = Table::create()
            .table(TransactionType::Table)
            .col(
                ColumnDef::new(TransactionType::Id)
                    .small_integer()
                    .not_null()
                    .primary_key(),
            )
            .col(
                ColumnDef::new(TransactionType::Name)
                    .string()
                    .not_null()
                    .unique_key(),
            )
            .to_owned();

        manager.create_table(table).await?;

        // Insert seed data
        manager.get_connection().execute_unprepared(
            "INSERT INTO transaction_type (id, name) VALUES (1, 'registration_fee'), (2, 'shuttle_deposit'), (3, 'refund'), (4, 'prize_payout'), (5, 'other')"
        ).await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(TransactionType::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum TransactionType {
    Table,
    Id,
    Name,
}
