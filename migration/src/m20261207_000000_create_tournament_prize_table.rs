use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Create per-tournament, per-rank prize configuration (ADR-0011, ADR-0012).
///
/// Each live row configures the gross prize amount for one rank and how many
/// pairs may hold that rank (for example two pairs for a joint third place).
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"
                CREATE TABLE tournament_prize (
                    id UUID NOT NULL PRIMARY KEY,
                    tournament_id UUID NOT NULL,
                    rank INTEGER NOT NULL,
                    amount INTEGER NOT NULL,
                    max_pairs INTEGER NOT NULL DEFAULT 1,
                    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
                    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
                    deleted_at TIMESTAMPTZ NULL,
                    CONSTRAINT fk_tournament_prize_tournament
                        FOREIGN KEY (tournament_id)
                        REFERENCES tournaments(id)
                        ON DELETE CASCADE,
                    CONSTRAINT ck_tournament_prize_rank_positive CHECK (rank >= 1),
                    CONSTRAINT ck_tournament_prize_amount_nonnegative CHECK (amount >= 0),
                    CONSTRAINT ck_tournament_prize_max_pairs_positive CHECK (max_pairs >= 1)
                )
                "#,
                r#"
                CREATE UNIQUE INDEX uq_tournament_prize_live_tournament_rank
                    ON tournament_prize(tournament_id, rank)
                    WHERE deleted_at IS NULL
                "#,
                r#"
                CREATE INDEX idx_prize_rank_live_tournament_rank
                    ON prize_rank(tournament_id, rank)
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
                r#"DROP INDEX IF EXISTS idx_prize_rank_live_tournament_rank"#,
                r#"DROP TABLE IF EXISTS tournament_prize"#,
            ],
        )
        .await
    }
}
