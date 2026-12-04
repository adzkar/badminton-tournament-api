use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Add non-unique indexes for documented hot query paths.
///
/// These are ordinary indexes because the PostgreSQL migrator executes inside a
/// transaction and therefore cannot use `CREATE INDEX CONCURRENTLY`.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"
                CREATE INDEX idx_transaction_live_tournament_date
                    ON "transaction"(tournament_id, transacted_at, created_at)
                    WHERE deleted_at IS NULL
                "#,
                r#"
                CREATE INDEX idx_transaction_live_player_date
                    ON "transaction"(tournament_id, player_id, transacted_at, created_at)
                    WHERE deleted_at IS NULL
                "#,
                r#"
                CREATE INDEX idx_transaction_live_type_date
                    ON "transaction"(tournament_id, transaction_type, transacted_at, created_at)
                    WHERE deleted_at IS NULL
                "#,
                r#"
                CREATE INDEX idx_group_members_pair_group
                    ON group_members(pair_id, group_id)
                "#,
                r#"
                CREATE INDEX idx_players_community_id
                    ON players(community_id, id)
                "#,
            ],
        )
        .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"DROP INDEX IF EXISTS idx_players_community_id"#,
                r#"DROP INDEX IF EXISTS idx_group_members_pair_group"#,
                r#"DROP INDEX IF EXISTS idx_transaction_live_type_date"#,
                r#"DROP INDEX IF EXISTS idx_transaction_live_player_date"#,
                r#"DROP INDEX IF EXISTS idx_transaction_live_tournament_date"#,
            ],
        )
        .await
    }
}
