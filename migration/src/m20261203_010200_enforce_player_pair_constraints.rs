use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Canonicalize player-pair member ordering and enforce live canonical uniqueness.
///
/// Reversed rows are normalized by swapping the two UUID columns. Pair-member order has no
/// competitive meaning in the domain, so this is a semantics-preserving but not byte-reversible
/// data correction; duplicate live canonical combinations still require explicit remediation.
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
                        SELECT 1 FROM player_pairs WHERE player1_id = player2_id
                    ) THEN
                        RAISE EXCEPTION 'player pair preflight failed: self-paired rows exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM (
                            SELECT tournament_id, canonical_player1, canonical_player2
                            FROM (
                                SELECT tournament_id,
                                       CASE WHEN player1_id < player2_id THEN player1_id ELSE player2_id END AS canonical_player1,
                                       CASE WHEN player1_id < player2_id THEN player2_id ELSE player1_id END AS canonical_player2
                                FROM player_pairs
                                WHERE deleted_at IS NULL
                            ) canonical_pairs
                            GROUP BY tournament_id, canonical_player1, canonical_player2
                            HAVING count(*) > 1
                        ) duplicates
                    ) THEN
                        RAISE EXCEPTION 'player pair preflight failed: duplicate live canonical pairs exist';
                    END IF;
                END $$;
                "#,
                r#"
                UPDATE player_pairs
                SET player1_id = player2_id,
                    player2_id = player1_id
                WHERE player1_id > player2_id
                "#,
                r#"
                ALTER TABLE player_pairs
                    ADD CONSTRAINT ck_player_pairs_distinct_players
                    CHECK (player1_id <> player2_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE player_pairs VALIDATE CONSTRAINT ck_player_pairs_distinct_players"#,
                r#"
                ALTER TABLE player_pairs
                    ADD CONSTRAINT ck_player_pairs_canonical_order
                    CHECK (player1_id < player2_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE player_pairs VALIDATE CONSTRAINT ck_player_pairs_canonical_order"#,
                r#"
                CREATE UNIQUE INDEX uq_player_pairs_live_canonical
                    ON player_pairs(tournament_id, player1_id, player2_id)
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
                r#"DROP INDEX IF EXISTS uq_player_pairs_live_canonical"#,
                r#"ALTER TABLE player_pairs DROP CONSTRAINT IF EXISTS ck_player_pairs_canonical_order"#,
                r#"ALTER TABLE player_pairs DROP CONSTRAINT IF EXISTS ck_player_pairs_distinct_players"#,
            ],
        )
        .await
    }
}
