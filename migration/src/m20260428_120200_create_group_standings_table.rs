use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(GroupStanding::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(GroupStanding::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(GroupStanding::GroupId).uuid().not_null())
                    .col(ColumnDef::new(GroupStanding::PairId).uuid().not_null())
                    .col(
                        ColumnDef::new(GroupStanding::MatchesPlayed)
                            .small_integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(GroupStanding::Wins)
                            .small_integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(GroupStanding::Losses)
                            .small_integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(GroupStanding::Pf)
                            .small_integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(GroupStanding::Pa)
                            .small_integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(GroupStanding::Pd)
                            .small_integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(GroupStanding::Position)
                            .small_integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(GroupStanding::TiebreakMethod)
                            .string_len(20)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(GroupStanding::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_group_standing_group")
                            .from(GroupStanding::Table, GroupStanding::GroupId)
                            .to(Groups::Table, Groups::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_group_standing_pair")
                            .from(GroupStanding::Table, GroupStanding::PairId)
                            .to(PlayerPairs::Table, PlayerPairs::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(GroupStanding::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Groups {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum PlayerPairs {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum GroupStanding {
    Table,
    Id,
    GroupId,
    PairId,
    MatchesPlayed,
    Wins,
    Losses,
    Pf,
    Pa,
    Pd,
    Position,
    TiebreakMethod,
    UpdatedAt,
}
