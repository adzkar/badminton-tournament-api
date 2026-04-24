use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let table = Table::create()
            .table(Roles::Table)
            .col(
                ColumnDef::new(Roles::Id)
                    .small_integer()
                    .not_null()
                    .primary_key(),
            )
            .col(ColumnDef::new(Roles::Name).string().not_null().unique_key())
            .to_owned();

        manager.create_table(table).await?;

        // Insert seed data
        manager.get_connection().execute_unprepared(
            "INSERT INTO roles (id, name) VALUES (1, 'superadmin'), (2, 'admin'), (3, 'viewer')"
        ).await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Roles::Table).cascade().to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Roles {
    Table,
    Id,
    Name,
}
