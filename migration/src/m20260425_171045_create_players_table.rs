use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let table = Table::create()
            .table(Players::Table)
            .col(ColumnDef::new(Players::Id).uuid().not_null().primary_key())
            .col(ColumnDef::new(Players::TournamentId).uuid().not_null())
            .foreign_key(
                ForeignKey::create()
                    .name("fk_players_tournament_id")
                    .from(Players::Table, Players::TournamentId)
                    .to(Tournaments::Table, Tournaments::Id)
                    .on_delete(ForeignKeyAction::Cascade),
            )
            .col(ColumnDef::new(Players::CommunityId).uuid().not_null())
            .foreign_key(
                ForeignKey::create()
                    .name("fk_players_community_id")
                    .from(Players::Table, Players::CommunityId)
                    .to(Communities::Table, Communities::Id),
            )
            .col(ColumnDef::new(Players::Name).string_len(100).not_null())
            .col(ColumnDef::new(Players::Phone).string_len(20))
            .col(
                ColumnDef::new(Players::CreatedAt)
                    .timestamp_with_time_zone()
                    .not_null()
                    .default(Expr::current_timestamp()),
            )
            .col(
                ColumnDef::new(Players::UpdatedAt)
                    .timestamp_with_time_zone()
                    .not_null()
                    .default(Expr::current_timestamp()),
            )
            .col(ColumnDef::new(Players::DeletedAt).timestamp_with_time_zone())
            .to_owned();

        manager.create_table(table).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Players::Table).cascade().to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Players {
    Table,
    Id,
    TournamentId,
    CommunityId,
    Name,
    Phone,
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
enum Communities {
    Table,
    Id,
}
