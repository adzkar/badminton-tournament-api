use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Insert test users with bcrypt password hashes
        // Passwords: superadmin123, admin123, viewer123
        manager.get_connection().execute_unprepared(
            r#"
            INSERT INTO users (id, name, email, password_hash, created_at, updated_at) VALUES
                ('550e8400-e29b-41d4-a716-446655440001', 'Super Admin', 'superadmin@test.com', '$2b$12$CEMjrnpXl3zFMf6sqaWrHu.Y.YqfL.XB4rjXkjUp3CkEOr/jYs1MS', NOW(), NOW()),
                ('550e8400-e29b-41d4-a716-446655440002', 'Admin User', 'admin@test.com', '$2b$12$yfVFSbaeIQp4vJSE4YPikOYxASnWn7fvqYBcFvM7VcnBZW5ifSBEe', NOW(), NOW()),
                ('550e8400-e29b-41d4-a716-446655440003', 'Viewer User', 'viewer@test.com', '$2b$12$tDYezWl4b5sNvAFQZtHyd.904oZp8Em3swxGPyDRLGh8DS6k5lT2u', NOW(), NOW())
            "#
        ).await?;

        // Assign roles to test users
        manager
            .get_connection()
            .execute_unprepared(
                r#"
            INSERT INTO user_roles (user_id, role_id) VALUES
                ('550e8400-e29b-41d4-a716-446655440001', 1), -- superadmin@test.com -> superadmin
                ('550e8400-e29b-41d4-a716-446655440002', 2), -- admin@test.com -> admin
                ('550e8400-e29b-41d4-a716-446655440003', 3)  -- viewer@test.com -> viewer
            "#,
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Remove test user roles
        manager
            .get_connection()
            .execute_unprepared(
                r#"
            DELETE FROM user_roles WHERE user_id IN (
                '550e8400-e29b-41d4-a716-446655440001',
                '550e8400-e29b-41d4-a716-446655440002',
                '550e8400-e29b-41d4-a716-446655440003'
            )
            "#,
            )
            .await?;

        // Remove test users
        manager
            .get_connection()
            .execute_unprepared(
                r#"
            DELETE FROM users WHERE id IN (
                '550e8400-e29b-41d4-a716-446655440001',
                '550e8400-e29b-41d4-a716-446655440002',
                '550e8400-e29b-41d4-a716-446655440003'
            )
            "#,
            )
            .await?;

        Ok(())
    }
}
