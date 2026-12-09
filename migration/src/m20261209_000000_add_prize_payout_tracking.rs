use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Track prize payouts (ADR-0014).
///
/// `prize_rank` records who marked it as paid or voided it, and when.
/// `transaction.prize_rank_id` links the ledger rows a payout created to their
/// prize rank in the same tournament, so a void can soft-delete exactly those
/// rows and the restore path can refuse to restore them one by one.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"
                ALTER TABLE prize_rank
                    ADD COLUMN paid_at TIMESTAMPTZ NULL,
                    ADD COLUMN paid_by UUID NULL,
                    ADD COLUMN voided_at TIMESTAMPTZ NULL,
                    ADD COLUMN voided_by UUID NULL,
                    ADD CONSTRAINT fk_prize_rank_paid_by
                        FOREIGN KEY (paid_by) REFERENCES users(id) ON DELETE RESTRICT,
                    ADD CONSTRAINT fk_prize_rank_voided_by
                        FOREIGN KEY (voided_by) REFERENCES users(id) ON DELETE RESTRICT,
                    ADD CONSTRAINT ck_prize_rank_paid_pair
                        CHECK ((paid_at IS NULL) = (paid_by IS NULL)),
                    ADD CONSTRAINT ck_prize_rank_voided_pair
                        CHECK ((voided_at IS NULL) = (voided_by IS NULL))
                "#,
                r#"
                CREATE UNIQUE INDEX uq_prize_rank_tournament_id
                    ON prize_rank(tournament_id, id)
                "#,
                r#"
                ALTER TABLE "transaction"
                    ADD COLUMN prize_rank_id UUID NULL,
                    ADD CONSTRAINT fk_transaction_prize_rank_same_tournament
                        FOREIGN KEY (tournament_id, prize_rank_id)
                        REFERENCES prize_rank(tournament_id, id)
                "#,
                r#"
                CREATE INDEX idx_transaction_prize_rank
                    ON "transaction"(prize_rank_id)
                    WHERE prize_rank_id IS NOT NULL
                "#,
            ],
        )
        .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"DROP INDEX IF EXISTS idx_transaction_prize_rank"#,
                r#"ALTER TABLE "transaction" DROP CONSTRAINT IF EXISTS fk_transaction_prize_rank_same_tournament"#,
                r#"ALTER TABLE "transaction" DROP COLUMN IF EXISTS prize_rank_id"#,
                r#"DROP INDEX IF EXISTS uq_prize_rank_tournament_id"#,
                r#"
                ALTER TABLE prize_rank
                    DROP CONSTRAINT IF EXISTS ck_prize_rank_voided_pair,
                    DROP CONSTRAINT IF EXISTS ck_prize_rank_paid_pair,
                    DROP CONSTRAINT IF EXISTS fk_prize_rank_voided_by,
                    DROP CONSTRAINT IF EXISTS fk_prize_rank_paid_by,
                    DROP COLUMN IF EXISTS voided_by,
                    DROP COLUMN IF EXISTS voided_at,
                    DROP COLUMN IF EXISTS paid_by,
                    DROP COLUMN IF EXISTS paid_at
                "#,
            ],
        )
        .await
    }
}
