use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Round::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(Round::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(Round::PhaseId).uuid().not_null())
                    .col(ColumnDef::new(Round::Name).string_len(100).not_null())
                    .col(ColumnDef::new(Round::Sequence).small_integer().not_null())
                    .col(
                        ColumnDef::new(Round::DeletedAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Round::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Round::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_rounds_phase_id")
                            .from(Round::Table, Round::PhaseId)
                            .to(Phase::Table, Phase::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Round::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Round {
    Table,
    Id,
    PhaseId,
    Name,
    Sequence,
    DeletedAt,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Phase {
    Table,
    Id,
}
