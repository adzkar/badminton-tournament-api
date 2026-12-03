use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Match::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(Match::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(Match::TournamentId).uuid().not_null())
                    .col(ColumnDef::new(Match::RoundId).uuid().not_null())
                    .col(ColumnDef::new(Match::PairAId).uuid().null())
                    .col(ColumnDef::new(Match::PairBId).uuid().null())
                    .col(ColumnDef::new(Match::WinnerId).uuid().null())
                    .col(ColumnDef::new(Match::LoserId).uuid().null())
                    .col(ColumnDef::new(Match::NextMatchId).uuid().null())
                    .col(ColumnDef::new(Match::NextMatchSlot).string_len(10).null())
                    .col(ColumnDef::new(Match::CourtId).uuid().null())
                    .col(ColumnDef::new(Match::PointsToWin).small_integer().null())
                    .col(ColumnDef::new(Match::ShuttlesUsed).small_integer().null())
                    .col(
                        ColumnDef::new(Match::ScheduledAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Match::StartedAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Match::CompletedAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Match::Status)
                            .string_len(20)
                            .not_null()
                            .default("pending"),
                    )
                    .col(ColumnDef::new(Match::WalkoverReason).text().null())
                    .col(ColumnDef::new(Match::PlayerAId).uuid().null())
                    .col(ColumnDef::new(Match::PlayerA2Id).uuid().null())
                    .col(ColumnDef::new(Match::PlayerBId).uuid().null())
                    .col(ColumnDef::new(Match::PlayerB2Id).uuid().null())
                    .col(ColumnDef::new(Match::CommunityAId).uuid().null())
                    .col(ColumnDef::new(Match::CommunityBId).uuid().null())
                    .col(
                        ColumnDef::new(Match::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Match::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_match_tournament")
                            .from(Match::Table, Match::TournamentId)
                            .to(Tournaments::Table, Tournaments::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_match_round")
                            .from(Match::Table, Match::RoundId)
                            .to(Round::Table, Round::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_match_pair_a")
                            .from(Match::Table, Match::PairAId)
                            .to(PlayerPairs::Table, PlayerPairs::Id)
                            .on_delete(ForeignKeyAction::SetNull),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_match_pair_b")
                            .from(Match::Table, Match::PairBId)
                            .to(PlayerPairs::Table, PlayerPairs::Id)
                            .on_delete(ForeignKeyAction::SetNull),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_match_winner")
                            .from(Match::Table, Match::WinnerId)
                            .to(PlayerPairs::Table, PlayerPairs::Id)
                            .on_delete(ForeignKeyAction::SetNull),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_match_loser")
                            .from(Match::Table, Match::LoserId)
                            .to(PlayerPairs::Table, PlayerPairs::Id)
                            .on_delete(ForeignKeyAction::SetNull),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_match_next_match")
                            .from(Match::Table, Match::NextMatchId)
                            .to(Match::Table, Match::Id)
                            .on_delete(ForeignKeyAction::SetNull),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_match_court")
                            .from(Match::Table, Match::CourtId)
                            .to(Courts::Table, Courts::Id)
                            .on_delete(ForeignKeyAction::SetNull),
                    )
                    .to_owned(),
            )
            .await?;

        // Create indexes for performance
        manager
            .create_index(
                Index::create()
                    .name("idx_match_phase_status_scheduled")
                    .table(Match::Table)
                    .col(Match::RoundId)
                    .col(Match::Status)
                    .col(Match::ScheduledAt)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_match_court_scheduled")
                    .table(Match::Table)
                    .col(Match::CourtId)
                    .col(Match::ScheduledAt)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_match_pair_a")
                    .table(Match::Table)
                    .col(Match::PairAId)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_match_pair_b")
                    .table(Match::Table)
                    .col(Match::PairBId)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_match_player_a")
                    .table(Match::Table)
                    .col(Match::PlayerAId)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_match_player_a2")
                    .table(Match::Table)
                    .col(Match::PlayerA2Id)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_match_player_b")
                    .table(Match::Table)
                    .col(Match::PlayerBId)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_match_player_b2")
                    .table(Match::Table)
                    .col(Match::PlayerB2Id)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_match_community_a")
                    .table(Match::Table)
                    .col(Match::CommunityAId)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_match_community_b")
                    .table(Match::Table)
                    .col(Match::CommunityBId)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Drop indexes first
        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_community_b")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_community_a")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_player_b2")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_player_b")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_player_a2")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_player_a")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_pair_b")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_pair_a")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_court_scheduled")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(
                Index::drop()
                    .name("idx_match_phase_status_scheduled")
                    .table(Match::Table)
                    .to_owned(),
            )
            .await?;

        // Drop table
        manager
            .drop_table(Table::drop().table(Match::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Tournaments {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Round {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum PlayerPairs {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Courts {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Match {
    Table,
    Id,
    TournamentId,
    RoundId,
    PairAId,
    PairBId,
    WinnerId,
    LoserId,
    NextMatchId,
    NextMatchSlot,
    CourtId,
    PointsToWin,
    ShuttlesUsed,
    ScheduledAt,
    StartedAt,
    CompletedAt,
    Status,
    WalkoverReason,
    PlayerAId,
    PlayerA2Id,
    PlayerBId,
    PlayerB2Id,
    CommunityAId,
    CommunityBId,
    CreatedAt,
    UpdatedAt,
}
