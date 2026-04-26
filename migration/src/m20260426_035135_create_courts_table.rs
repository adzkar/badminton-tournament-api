use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let table = Table::create()
            .table(Courts::Table)
            .col(ColumnDef::new(Courts::Id).uuid().not_null().primary_key())
            .col(ColumnDef::new(Courts::TournamentId).uuid().not_null())
            .col(ColumnDef::new(Courts::Name).string_len(100).not_null())
            .col(ColumnDef::new(Courts::DeletedAt).timestamp_with_time_zone())
            .foreign_key(
                ForeignKey::create()
                    .name("fk-courts-tournament_id")
                    .from(Courts::Table, Courts::TournamentId)
                    .to(Tournaments::Table, Tournaments::Id)
                    .on_delete(ForeignKeyAction::Cascade),
            )
            .to_owned();

        manager.create_table(table).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Courts::Table).cascade().to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Courts {
    Table,
    Id,
    TournamentId,
    Name,
    DeletedAt,
}

#[derive(DeriveIden)]
enum Tournaments {
    Table,
    Id,
}
