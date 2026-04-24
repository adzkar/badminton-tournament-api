use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Create the user_roles table with all constraints using raw SQL
        let sql = r#"
            CREATE TABLE user_roles (
                user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                role_id SMALLINT NOT NULL REFERENCES roles(id),
                PRIMARY KEY (user_id, role_id)
            )
        "#;

        manager.get_connection().execute_unprepared(sql).await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(UserRoles::Table).cascade().to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum UserRoles {
    Table,
    #[allow(dead_code)]
    UserId,
    #[allow(dead_code)]
    RoleId,
}

#[derive(DeriveIden)]
#[allow(dead_code)]
enum Users {
    Table,
    Id,
}

#[derive(DeriveIden)]
#[allow(dead_code)]
enum Roles {
    Table,
    Id,
}
