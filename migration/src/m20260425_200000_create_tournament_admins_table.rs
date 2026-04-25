use sea_orm_migration::prelude::*;

#[derive(DeriveIden)]
enum TournamentAdmins {
    Table,
    TournamentId,
    UserId,
    GrantedAt,
}

#[derive(DeriveIden)]
enum Tournaments {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Users {
    Table,
    Id,
}

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let table = Table::create()
            .table(TournamentAdmins::Table)
            .col(
                ColumnDef::new(TournamentAdmins::TournamentId)
                    .uuid()
                    .not_null(),
            )
            .col(ColumnDef::new(TournamentAdmins::UserId).uuid().not_null())
            .col(
                ColumnDef::new(TournamentAdmins::GrantedAt)
                    .timestamp_with_time_zone()
                    .not_null()
                    .default(Expr::current_timestamp()),
            )
            .primary_key(
                Index::create()
                    .name("pk_tournament_admins")
                    .col(TournamentAdmins::TournamentId)
                    .col(TournamentAdmins::UserId)
                    .primary(),
            )
            .foreign_key(
                ForeignKey::create()
                    .name("fk_tournament_admins_tournament")
                    .from(TournamentAdmins::Table, TournamentAdmins::TournamentId)
                    .to(Tournaments::Table, Tournaments::Id)
                    .on_delete(ForeignKeyAction::Cascade),
            )
            .foreign_key(
                ForeignKey::create()
                    .name("fk_tournament_admins_user")
                    .from(TournamentAdmins::Table, TournamentAdmins::UserId)
                    .to(Users::Table, Users::Id)
                    .on_delete(ForeignKeyAction::Cascade),
            )
            .to_owned();

        manager.create_table(table).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(TournamentAdmins::Table)
                    .cascade()
                    .to_owned(),
            )
            .await
    }
}
