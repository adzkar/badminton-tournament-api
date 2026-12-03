use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(SecondPlaceRanking::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(SecondPlaceRanking::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(SecondPlaceRanking::TournamentId)
                            .uuid()
                            .not_null(),
                    )
                    .col(ColumnDef::new(SecondPlaceRanking::PairId).uuid().not_null())
                    .col(
                        ColumnDef::new(SecondPlaceRanking::GroupId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SecondPlaceRanking::Rank)
                            .small_integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(SecondPlaceRanking::Advancement)
                            .string_len(20)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(SecondPlaceRanking::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_second_place_ranking_tournament")
                            .from(SecondPlaceRanking::Table, SecondPlaceRanking::TournamentId)
                            .to(Tournaments::Table, Tournaments::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_second_place_ranking_pair")
                            .from(SecondPlaceRanking::Table, SecondPlaceRanking::PairId)
                            .to(PlayerPairs::Table, PlayerPairs::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_second_place_ranking_group")
                            .from(SecondPlaceRanking::Table, SecondPlaceRanking::GroupId)
                            .to(Groups::Table, Groups::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(SecondPlaceRanking::Table).to_owned())
            .await
    }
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

#[derive(DeriveIden)]
enum Groups {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum SecondPlaceRanking {
    Table,
    Id,
    TournamentId,
    PairId,
    GroupId,
    Rank,
    Advancement,
    UpdatedAt,
}
