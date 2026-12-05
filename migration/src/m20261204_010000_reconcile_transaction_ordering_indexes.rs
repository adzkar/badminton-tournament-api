use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Reconcile transaction ordering indexes with the deterministic ledger ordering.
///
/// The running-balance and transaction-list access paths order by transaction date,
/// insertion timestamp, and then transaction id. The indexes therefore include the
/// id tie-breaker instead of stopping at the non-unique insertion timestamp.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"DROP INDEX IF EXISTS idx_transaction_live_type_date"#,
                r#"DROP INDEX IF EXISTS idx_transaction_live_player_date"#,
                r#"DROP INDEX IF EXISTS idx_transaction_live_tournament_date"#,
                r#"
                CREATE INDEX idx_transaction_live_tournament_date
                    ON "transaction"(tournament_id, transacted_at, created_at, id)
                    WHERE deleted_at IS NULL
                "#,
                r#"
                CREATE INDEX idx_transaction_live_player_date
                    ON "transaction"(tournament_id, player_id, transacted_at, created_at, id)
                    WHERE deleted_at IS NULL
                "#,
                r#"
                CREATE INDEX idx_transaction_live_type_date
                    ON "transaction"(tournament_id, transaction_type, transacted_at, created_at, id)
                    WHERE deleted_at IS NULL
                "#,
            ],
        )
        .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"DROP INDEX IF EXISTS idx_transaction_live_type_date"#,
                r#"DROP INDEX IF EXISTS idx_transaction_live_player_date"#,
                r#"DROP INDEX IF EXISTS idx_transaction_live_tournament_date"#,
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
            ],
        )
        .await
    }
}
