use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let table = Table::create()
            .table(PlayerRegistration::Table)
            .col(
                ColumnDef::new(PlayerRegistration::Id)
                    .uuid()
                    .not_null()
                    .primary_key(),
            )
            .col(
                ColumnDef::new(PlayerRegistration::TournamentId)
                    .uuid()
                    .not_null(),
            )
            .foreign_key(
                ForeignKey::create()
                    .name("fk_player_registrations_tournament_id")
                    .from(PlayerRegistration::Table, PlayerRegistration::TournamentId)
                    .to(Tournaments::Table, Tournaments::Id)
                    .on_delete(ForeignKeyAction::Cascade),
            )
            .col(
                ColumnDef::new(PlayerRegistration::PlayerId)
                    .uuid()
                    .not_null(),
            )
            .foreign_key(
                ForeignKey::create()
                    .name("fk_player_registrations_player_id")
                    .from(PlayerRegistration::Table, PlayerRegistration::PlayerId)
                    .to(Players::Table, Players::Id),
            )
            .col(
                ColumnDef::new(PlayerRegistration::RegisteredAt)
                    .timestamp_with_time_zone()
                    .not_null()
                    .default(Expr::current_timestamp()),
            )
            .col(
                ColumnDef::new(PlayerRegistration::RegisteredBy)
                    .string_len(50)
                    .not_null(),
            )
            .col(ColumnDef::new(PlayerRegistration::DeviceInfo).text())
            .index(
                Index::create()
                    .name("idx_player_registrations_unique")
                    .col(PlayerRegistration::TournamentId)
                    .col(PlayerRegistration::PlayerId)
                    .unique(),
            )
            .to_owned();

        manager.create_table(table).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(PlayerRegistration::Table)
                    .cascade()
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum PlayerRegistration {
    Table,
    Id,
    TournamentId,
    PlayerId,
    RegisteredAt,
    RegisteredBy,
    DeviceInfo,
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
