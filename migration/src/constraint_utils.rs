use sea_orm_migration::prelude::*;

/// Execute raw migration statements sequentially so one failure stops the migration.
pub(super) async fn execute_statements(
    manager: &SchemaManager<'_>,
    statements: &[&str],
) -> Result<(), DbErr> {
    for statement in statements {
        manager
            .get_connection()
            .execute_unprepared(statement)
            .await?;
    }
    Ok(())
}
