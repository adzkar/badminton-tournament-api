use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let table = Table::create()
            .table(Tournaments::Table)
            .col(
                ColumnDef::new(Tournaments::Id)
                    .uuid()
                    .not_null()
                    .primary_key(),
            )
            .col(ColumnDef::new(Tournaments::Name).string().not_null())
            .col(ColumnDef::new(Tournaments::StartedAt).date())
            .col(ColumnDef::new(Tournaments::EndedAt).date())
            .col(
                ColumnDef::new(Tournaments::RegistrationFee)
                    .integer()
                    .not_null()
                    .default(0),
            )
            .col(
                ColumnDef::new(Tournaments::ShuttleDeposit)
                    .integer()
                    .not_null()
                    .default(0),
            )
            .col(
                ColumnDef::new(Tournaments::ShuttlePrice)
                    .integer()
                    .not_null()
                    .default(0),
            )
            .col(
                ColumnDef::new(Tournaments::Status)
                    .string()
                    .not_null()
                    .default("draft"),
            )
            .col(ColumnDef::new(Tournaments::CreatedBy).uuid())
            .col(
                ColumnDef::new(Tournaments::CreatedAt)
                    .timestamp_with_time_zone()
                    .not_null()
                    .default(Expr::current_timestamp()),
            )
            .col(
                ColumnDef::new(Tournaments::UpdatedAt)
                    .timestamp_with_time_zone()
                    .not_null()
                    .default(Expr::current_timestamp()),
            )
            .col(ColumnDef::new(Tournaments::DeletedAt).timestamp_with_time_zone())
            .foreign_key(
                ForeignKey::create()
                    .name("fk_tournament_created_by")
                    .from(Tournaments::Table, Tournaments::CreatedBy)
                    .to(Users::Table, Users::Id),
            )
            .to_owned();

        manager.create_table(table).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Tournaments::Table).cascade().to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Tournaments {
    Table,
    Id,
    Name,
    StartedAt,
    EndedAt,
    RegistrationFee,
    ShuttleDeposit,
    ShuttlePrice,
    Status,
    CreatedBy,
    CreatedAt,
    UpdatedAt,
    DeletedAt,
}

#[derive(DeriveIden)]
enum Users {
    Table,
    Id,
}
