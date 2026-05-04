use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Transaction::Table)
                    .if_not_exists()
                    .col(uuid(Transaction::Id).not_null().primary_key())
                    .col(uuid(Transaction::TournamentId).not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_transaction_tournament")
                            .from(Transaction::Table, Transaction::TournamentId)
                            .to(Tournaments::Table, Tournaments::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .col(uuid(Transaction::PlayerId).not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_transaction_player")
                            .from(Transaction::Table, Transaction::PlayerId)
                            .to(Players::Table, Players::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .col(integer(Transaction::TransactionType).not_null())
                    .col(string(Transaction::PaymentMethod).not_null())
                    .col(integer(Transaction::Amount).not_null())
                    .col(string_null(Transaction::Notes))
                    .col(date(Transaction::TransactedAt).not_null())
                    .col(uuid(Transaction::CreatedBy).not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_transaction_created_by")
                            .from(Transaction::Table, Transaction::CreatedBy)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .col(
                        timestamp_with_time_zone(Transaction::CreatedAt)
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        timestamp_with_time_zone(Transaction::UpdatedAt)
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(timestamp_with_time_zone_null(Transaction::DeletedAt))
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Transaction::Table).to_owned())
            .await
    }
}

// TODO: Variant name matches database column name in migration - keep for SeaORM compatibility
#[allow(clippy::enum_variant_names)]
#[derive(DeriveIden)]
enum Transaction {
    Table,
    Id,
    TournamentId,
    PlayerId,
    TransactionType,
    PaymentMethod,
    Amount,
    Notes,
    TransactedAt,
    CreatedBy,
    CreatedAt,
    UpdatedAt,
    DeletedAt,
}

#[derive(DeriveIden)]
enum Tournaments {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Players {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Users {
    Table,
    Id,
}
