use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Apply DG-06 live-row uniqueness semantics to user emails and phase/round sequences.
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
                            SELECT tournament_id, sequence
                            FROM phase
                            WHERE deleted_at IS NULL
                            GROUP BY tournament_id, sequence
                            HAVING count(*) > 1
                        ) duplicates
                    ) THEN
                        RAISE EXCEPTION 'phase preflight failed: duplicate live (tournament_id, sequence) rows exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM (
                            SELECT phase_id, sequence
                            FROM round
                            WHERE deleted_at IS NULL
                            GROUP BY phase_id, sequence
                            HAVING count(*) > 1
                        ) duplicates
                    ) THEN
                        RAISE EXCEPTION 'round preflight failed: duplicate live (phase_id, sequence) rows exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM (
                            SELECT email
                            FROM users
                            WHERE deleted_at IS NULL
                            GROUP BY email
                            HAVING count(*) > 1
                        ) duplicates
                    ) THEN
                        RAISE EXCEPTION 'user preflight failed: duplicate live email rows exist';
                    END IF;
                END $$;
                "#,
                r#"
                CREATE UNIQUE INDEX uq_phase_live_tournament_sequence
                    ON phase(tournament_id, sequence)
                    WHERE deleted_at IS NULL
                "#,
                r#"
                CREATE UNIQUE INDEX uq_round_live_phase_sequence
                    ON round(phase_id, sequence)
                    WHERE deleted_at IS NULL
                "#,
                r#"ALTER TABLE users DROP CONSTRAINT IF EXISTS users_email_key"#,
                r#"
                CREATE UNIQUE INDEX uq_users_live_email
                    ON users(email)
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
                r#"DROP INDEX IF EXISTS uq_users_live_email"#,
                r#"ALTER TABLE users ADD CONSTRAINT users_email_key UNIQUE (email)"#,
                r#"DROP INDEX IF EXISTS uq_round_live_phase_sequence"#,
                r#"DROP INDEX IF EXISTS uq_phase_live_tournament_sequence"#,
            ],
        )
        .await
    }
}
