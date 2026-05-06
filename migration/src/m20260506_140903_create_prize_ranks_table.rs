use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(PrizeRank::Table)
                    .if_not_exists()
                    .col(uuid(PrizeRank::Id).not_null().primary_key())
                    .col(uuid(PrizeRank::TournamentId).not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_prize_rank_tournament")
                            .from(PrizeRank::Table, PrizeRank::TournamentId)
                            .to(Tournaments::Table, Tournaments::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .col(integer(PrizeRank::Rank).not_null())
                    .col(uuid(PrizeRank::PairId).not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_prize_rank_pair")
                            .from(PrizeRank::Table, PrizeRank::PairId)
                            .to(PlayerPairs::Table, PlayerPairs::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .col(integer(PrizeRank::GrossAmount).not_null())
                    .col(integer(PrizeRank::ShuttleDeduction).not_null().default(0))
                    .col(integer(PrizeRank::NetAmount).not_null())
                    .col(
                        timestamp_with_time_zone(PrizeRank::CreatedAt)
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        timestamp_with_time_zone(PrizeRank::UpdatedAt)
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(timestamp_with_time_zone_null(PrizeRank::DeletedAt))
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(PrizeRank::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum PrizeRank {
    Table,
    Id,
    TournamentId,
    Rank,
    PairId,
    GrossAmount,
    ShuttleDeduction,
    NetAmount,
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
enum PlayerPairs {
    Table,
    Id,
}
