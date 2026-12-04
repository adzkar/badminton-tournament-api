use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Enforce unconditional one-row-per-pair membership and standing uniqueness.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"
                DO $$
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM (
                            SELECT group_id, pair_id
                            FROM group_members
                            GROUP BY group_id, pair_id
                            HAVING count(*) > 1
                        ) duplicates
                    ) THEN
                        RAISE EXCEPTION 'group member preflight failed: duplicate (group_id, pair_id) rows exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM (
                            SELECT group_id, pair_id
                            FROM group_standing
                            GROUP BY group_id, pair_id
                            HAVING count(*) > 1
                        ) duplicates
                    ) THEN
                        RAISE EXCEPTION 'group standing preflight failed: duplicate (group_id, pair_id) rows exist';
                    END IF;
                END $$;
                "#,
                r#"
                CREATE UNIQUE INDEX uq_group_members_group_pair
                    ON group_members(group_id, pair_id)
                "#,
                r#"
                CREATE UNIQUE INDEX uq_group_standing_group_pair
                    ON group_standing(group_id, pair_id)
                "#,
            ],
        )
        .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"DROP INDEX IF EXISTS uq_group_standing_group_pair"#,
                r#"DROP INDEX IF EXISTS uq_group_members_group_pair"#,
            ],
        )
        .await
    }
}
