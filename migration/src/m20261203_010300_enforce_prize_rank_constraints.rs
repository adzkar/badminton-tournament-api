use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Enforce prize-rank live uniqueness, non-negative amounts, and net-amount arithmetic.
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
                            SELECT tournament_id, rank
                            FROM prize_rank
                            WHERE deleted_at IS NULL
                            GROUP BY tournament_id, rank
                            HAVING count(*) > 1
                        ) duplicates
                    ) THEN
                        RAISE EXCEPTION 'prize rank preflight failed: duplicate live (tournament_id, rank) rows exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM (
                            SELECT tournament_id, pair_id
                            FROM prize_rank
                            WHERE deleted_at IS NULL
                            GROUP BY tournament_id, pair_id
                            HAVING count(*) > 1
                        ) duplicates
                    ) THEN
                        RAISE EXCEPTION 'prize rank preflight failed: duplicate live (tournament_id, pair_id) rows exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM prize_rank
                        WHERE gross_amount < 0
                           OR shuttle_deduction < 0
                           OR net_amount < 0
                           OR net_amount <> gross_amount - shuttle_deduction
                    ) THEN
                        RAISE EXCEPTION 'prize rank preflight failed: negative or inconsistent amounts exist';
                    END IF;
                END $$;
                "#,
                r#"
                ALTER TABLE prize_rank
                    ADD CONSTRAINT ck_prize_rank_amounts_nonnegative
                    CHECK (gross_amount >= 0 AND shuttle_deduction >= 0 AND net_amount >= 0)
                    NOT VALID
                "#,
                r#"ALTER TABLE prize_rank VALIDATE CONSTRAINT ck_prize_rank_amounts_nonnegative"#,
                r#"
                ALTER TABLE prize_rank
                    ADD CONSTRAINT ck_prize_rank_net_amount
                    CHECK (net_amount = gross_amount - shuttle_deduction)
                    NOT VALID
                "#,
                r#"ALTER TABLE prize_rank VALIDATE CONSTRAINT ck_prize_rank_net_amount"#,
                r#"
                CREATE UNIQUE INDEX uq_prize_rank_live_tournament_rank
                    ON prize_rank(tournament_id, rank)
                    WHERE deleted_at IS NULL
                "#,
                r#"
                CREATE UNIQUE INDEX uq_prize_rank_live_tournament_pair
                    ON prize_rank(tournament_id, pair_id)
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
                r#"DROP INDEX IF EXISTS uq_prize_rank_live_tournament_pair"#,
                r#"DROP INDEX IF EXISTS uq_prize_rank_live_tournament_rank"#,
                r#"ALTER TABLE prize_rank DROP CONSTRAINT IF EXISTS ck_prize_rank_net_amount"#,
                r#"ALTER TABLE prize_rank DROP CONSTRAINT IF EXISTS ck_prize_rank_amounts_nonnegative"#,
            ],
        )
        .await
    }
}
