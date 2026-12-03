use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"
                DELETE FROM user_roles
                WHERE user_id IN (
                    SELECT id FROM users
                    WHERE (email, password_hash) IN (
                        ('superadmin@test.com', '$2b$12$CEMjrnpXl3zFMf6sqaWrHu.Y.YqfL.XB4rjXkjUp3CkEOr/jYs1MS'),
                        ('admin@test.com', '$2b$12$yfVFSbaeIQp4vJSE4YPikOYxASnWn7fvqYBcFvM7VcnBZW5ifSBEe'),
                        ('viewer@test.com', '$2b$12$tDYezWl4b5sNvAFQZtHyd.904oZp8Em3swxGPyDRLGh8DS6k5lT2u')
                    )
                );

                UPDATE users
                SET
                    email = 'disabled-' || id::text || '@test.invalid',
                    password_hash = '$2b$12$mFGnaJUZXEwZdjik45Qmb.zdikoF1hJweT1KIvwVsNEFXx/87Xr0K',
                    deleted_at = COALESCE(deleted_at, NOW()),
                    updated_at = NOW()
                WHERE (email, password_hash) IN (
                    ('superadmin@test.com', '$2b$12$CEMjrnpXl3zFMf6sqaWrHu.Y.YqfL.XB4rjXkjUp3CkEOr/jYs1MS'),
                    ('admin@test.com', '$2b$12$yfVFSbaeIQp4vJSE4YPikOYxASnWn7fvqYBcFvM7VcnBZW5ifSBEe'),
                    ('viewer@test.com', '$2b$12$tDYezWl4b5sNvAFQZtHyd.904oZp8Em3swxGPyDRLGh8DS6k5lT2u')
                )
                "#,
            )
            .await?;

        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        // Data cleanup is intentionally irreversible: the removed rows used known credentials.
        Ok(())
    }
}
