use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Phase::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(Phase::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(Phase::TournamentId).uuid().not_null())
                    .col(ColumnDef::new(Phase::Type).string_len(20).not_null())
                    .col(ColumnDef::new(Phase::Name).string_len(100).not_null())
                    .col(ColumnDef::new(Phase::Sequence).small_integer().not_null())
                    .col(
                        ColumnDef::new(Phase::DeletedAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Phase::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Phase::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_phase_tournament")
                            .from(Phase::Table, Phase::TournamentId)
                            .to(Tournaments::Table, Tournaments::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Phase::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Tournaments {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Phase {
    Table,
    Id,
    TournamentId,
    Type,
    Name,
    Sequence,
    DeletedAt,
    CreatedAt,
    UpdatedAt,
}
