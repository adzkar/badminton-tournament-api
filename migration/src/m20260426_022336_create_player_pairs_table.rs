use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let table = Table::create()
            .table(PlayerPairs::Table)
            .if_not_exists()
            .col(
                ColumnDef::new(PlayerPairs::Id)
                    .uuid()
                    .not_null()
                    .primary_key(),
            )
            .col(ColumnDef::new(PlayerPairs::TournamentId).uuid().not_null())
            .foreign_key(
                ForeignKey::create()
                    .name("fk_player_pairs_tournament")
                    .from(PlayerPairs::Table, PlayerPairs::TournamentId)
                    .to(Tournaments::Table, Tournaments::Id)
                    .on_delete(ForeignKeyAction::Cascade),
            )
            .col(ColumnDef::new(PlayerPairs::Player1Id).uuid().not_null())
            .foreign_key(
                ForeignKey::create()
                    .name("fk_player_pairs_player1")
                    .from(PlayerPairs::Table, PlayerPairs::Player1Id)
                    .to(Players::Table, Players::Id),
            )
            .col(ColumnDef::new(PlayerPairs::Player2Id).uuid().not_null())
            .foreign_key(
                ForeignKey::create()
                    .name("fk_player_pairs_player2")
                    .from(PlayerPairs::Table, PlayerPairs::Player2Id)
                    .to(Players::Table, Players::Id),
            )
            .col(
                ColumnDef::new(PlayerPairs::Status)
                    .string_len(20)
                    .not_null()
                    .default("active"),
            )
            .col(ColumnDef::new(PlayerPairs::Notes).text())
            .col(
                ColumnDef::new(PlayerPairs::CreatedAt)
                    .timestamp_with_time_zone()
                    .not_null()
                    .default(Expr::current_timestamp()),
            )
            .col(
                ColumnDef::new(PlayerPairs::UpdatedAt)
                    .timestamp_with_time_zone()
                    .not_null()
                    .default(Expr::current_timestamp()),
            )
            .col(ColumnDef::new(PlayerPairs::DeletedAt).timestamp_with_time_zone())
            .to_owned();

        manager.create_table(table).await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_player_pairs_tournament")
                    .table(PlayerPairs::Table)
                    .col(PlayerPairs::TournamentId)
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(PlayerPairs::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum PlayerPairs {
    Table,
    Id,
    TournamentId,
    Player1Id,
    Player2Id,
    Status,
    Notes,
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
