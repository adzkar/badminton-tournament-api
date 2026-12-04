use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

/// Enforce tournament-scoped referential integrity across transactional and bracket data.
///
/// Each preflight relationship is checked separately so existing-data remediation is explicit.
/// Round, group-member, and group-standing tournament alignment remains application-validated,
/// but mismatches are still rejected here before the composite foreign keys are introduced.
#[derive(DeriveMigrationName)]
pub struct Migration;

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
                        FROM "transaction" t
                        LEFT JOIN players p ON p.id = t.player_id
                        WHERE p.id IS NULL
                           OR p.tournament_id <> t.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: transaction player reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM prize_rank pr
                        LEFT JOIN player_pairs pp ON pp.id = pr.pair_id
                        WHERE pp.id IS NULL
                           OR pp.tournament_id <> pr.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: prize rank pair reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM player_pairs pp
                        LEFT JOIN players p1 ON p1.id = pp.player1_id
                        WHERE p1.id IS NULL
                           OR p1.tournament_id <> pp.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: player pair player1 reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM player_pairs pp
                        LEFT JOIN players p2 ON p2.id = pp.player2_id
                        WHERE p2.id IS NULL
                           OR p2.tournament_id <> pp.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: player pair player2 reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM players p
                        LEFT JOIN communities c ON c.id = p.community_id
                        WHERE c.id IS NULL
                           OR c.tournament_id <> p.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: player community reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM second_place_ranking spr
                        LEFT JOIN player_pairs pp ON pp.id = spr.pair_id
                        WHERE pp.id IS NULL
                           OR pp.tournament_id <> spr.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: second-place pair reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM second_place_ranking spr
                        LEFT JOIN "groups" g ON g.id = spr.group_id
                        WHERE g.id IS NULL
                           OR g.tournament_id <> spr.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: second-place group reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM player_registration pr
                        LEFT JOIN players p ON p.id = pr.player_id
                        WHERE p.id IS NULL
                           OR p.tournament_id <> pr.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: player registration player reference is missing or crosses tournaments';
                    END IF;
                END $$;
                "#,
                r#"
                DO $$
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM "match" m
                        LEFT JOIN player_pairs pp ON pp.id = m.pair_a_id
                        WHERE m.pair_a_id IS NOT NULL
                          AND (pp.id IS NULL OR pp.tournament_id <> m.tournament_id)
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: match pair_a reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM "match" m
                        LEFT JOIN player_pairs pp ON pp.id = m.pair_b_id
                        WHERE m.pair_b_id IS NOT NULL
                          AND (pp.id IS NULL OR pp.tournament_id <> m.tournament_id)
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: match pair_b reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM "match" m
                        LEFT JOIN player_pairs pp ON pp.id = m.winner_id
                        WHERE m.winner_id IS NOT NULL
                          AND (pp.id IS NULL OR pp.tournament_id <> m.tournament_id)
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: match winner reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM "match" m
                        LEFT JOIN player_pairs pp ON pp.id = m.loser_id
                        WHERE m.loser_id IS NOT NULL
                          AND (pp.id IS NULL OR pp.tournament_id <> m.tournament_id)
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: match loser reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM "match" m
                        LEFT JOIN courts c ON c.id = m.court_id
                        WHERE m.court_id IS NOT NULL
                          AND (c.id IS NULL OR c.tournament_id <> m.tournament_id)
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: match court reference is missing or crosses tournaments';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM "match" m
                        LEFT JOIN "match" next_m ON next_m.id = m.next_match_id
                        WHERE m.next_match_id IS NOT NULL
                          AND (next_m.id IS NULL OR next_m.tournament_id <> m.tournament_id)
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: match next-match reference is missing or crosses tournaments';
                    END IF;
                END $$;
                "#,
                r#"
                DO $$
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM "match" m
                        JOIN "round" r ON r.id = m.round_id
                        JOIN phase ph ON ph.id = r.phase_id
                        WHERE ph.tournament_id <> m.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: match round phase tournament mismatch exists';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM group_members gm
                        JOIN "groups" g ON g.id = gm.group_id
                        JOIN player_pairs pp ON pp.id = gm.pair_id
                        WHERE g.tournament_id <> pp.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: group member pair/group tournament mismatch exists';
                    END IF;

                    IF EXISTS (
                        SELECT 1
                        FROM group_standing gs
                        JOIN "groups" g ON g.id = gs.group_id
                        JOIN player_pairs pp ON pp.id = gs.pair_id
                        WHERE g.tournament_id <> pp.tournament_id
                    ) THEN
                        RAISE EXCEPTION 'cross-tournament preflight failed: group standing pair/group tournament mismatch exists';
                    END IF;
                END $$;
                "#,
                r#"
                ALTER TABLE "transaction"
                    ADD CONSTRAINT fk_transaction_player_same_tournament
                    FOREIGN KEY (tournament_id, player_id)
                    REFERENCES players(tournament_id, id)
                    NOT VALID
                "#,
                r#"ALTER TABLE "transaction" VALIDATE CONSTRAINT fk_transaction_player_same_tournament"#,
                r#"
                ALTER TABLE prize_rank
                    ADD CONSTRAINT fk_prize_rank_pair_same_tournament
                    FOREIGN KEY (tournament_id, pair_id)
                    REFERENCES player_pairs(tournament_id, id)
                    NOT VALID
                "#,
                r#"ALTER TABLE prize_rank VALIDATE CONSTRAINT fk_prize_rank_pair_same_tournament"#,
                r#"
                ALTER TABLE player_pairs
                    ADD CONSTRAINT fk_player_pairs_player1_same_tournament
                    FOREIGN KEY (tournament_id, player1_id)
                    REFERENCES players(tournament_id, id)
                    NOT VALID
                "#,
                r#"ALTER TABLE player_pairs VALIDATE CONSTRAINT fk_player_pairs_player1_same_tournament"#,
                r#"
                ALTER TABLE player_pairs
                    ADD CONSTRAINT fk_player_pairs_player2_same_tournament
                    FOREIGN KEY (tournament_id, player2_id)
                    REFERENCES players(tournament_id, id)
                    NOT VALID
                "#,
                r#"ALTER TABLE player_pairs VALIDATE CONSTRAINT fk_player_pairs_player2_same_tournament"#,
                r#"
                ALTER TABLE players
                    ADD CONSTRAINT fk_players_community_same_tournament
                    FOREIGN KEY (tournament_id, community_id)
                    REFERENCES communities(tournament_id, id)
                    NOT VALID
                "#,
                r#"ALTER TABLE players VALIDATE CONSTRAINT fk_players_community_same_tournament"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT fk_match_pair_a_same_tournament
                    FOREIGN KEY (tournament_id, pair_a_id)
                    REFERENCES player_pairs(tournament_id, id)
                    ON DELETE SET NULL (pair_a_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT fk_match_pair_a_same_tournament"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT fk_match_pair_b_same_tournament
                    FOREIGN KEY (tournament_id, pair_b_id)
                    REFERENCES player_pairs(tournament_id, id)
                    ON DELETE SET NULL (pair_b_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT fk_match_pair_b_same_tournament"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT fk_match_winner_same_tournament
                    FOREIGN KEY (tournament_id, winner_id)
                    REFERENCES player_pairs(tournament_id, id)
                    ON DELETE SET NULL (winner_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT fk_match_winner_same_tournament"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT fk_match_loser_same_tournament
                    FOREIGN KEY (tournament_id, loser_id)
                    REFERENCES player_pairs(tournament_id, id)
                    ON DELETE SET NULL (loser_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT fk_match_loser_same_tournament"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT fk_match_court_same_tournament
                    FOREIGN KEY (tournament_id, court_id)
                    REFERENCES courts(tournament_id, id)
                    ON DELETE SET NULL (court_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT fk_match_court_same_tournament"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT fk_match_next_match_same_tournament
                    FOREIGN KEY (tournament_id, next_match_id)
                    REFERENCES "match"(tournament_id, id)
                    ON DELETE SET NULL (next_match_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT fk_match_next_match_same_tournament"#,
                r#"
                ALTER TABLE second_place_ranking
                    ADD CONSTRAINT fk_second_place_pair_same_tournament
                    FOREIGN KEY (tournament_id, pair_id)
                    REFERENCES player_pairs(tournament_id, id)
                    NOT VALID
                "#,
                r#"ALTER TABLE second_place_ranking VALIDATE CONSTRAINT fk_second_place_pair_same_tournament"#,
                r#"
                ALTER TABLE second_place_ranking
                    ADD CONSTRAINT fk_second_place_group_same_tournament
                    FOREIGN KEY (tournament_id, group_id)
                    REFERENCES "groups"(tournament_id, id)
                    NOT VALID
                "#,
                r#"ALTER TABLE second_place_ranking VALIDATE CONSTRAINT fk_second_place_group_same_tournament"#,
                r#"
                ALTER TABLE player_registration
                    ADD CONSTRAINT fk_player_registration_player_same_tournament
                    FOREIGN KEY (tournament_id, player_id)
                    REFERENCES players(tournament_id, id)
                    NOT VALID
                "#,
                r#"ALTER TABLE player_registration VALIDATE CONSTRAINT fk_player_registration_player_same_tournament"#,
            ],
        )
        .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"ALTER TABLE player_registration DROP CONSTRAINT IF EXISTS fk_player_registration_player_same_tournament"#,
                r#"ALTER TABLE second_place_ranking DROP CONSTRAINT IF EXISTS fk_second_place_group_same_tournament"#,
                r#"ALTER TABLE second_place_ranking DROP CONSTRAINT IF EXISTS fk_second_place_pair_same_tournament"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS fk_match_next_match_same_tournament"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS fk_match_court_same_tournament"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS fk_match_loser_same_tournament"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS fk_match_winner_same_tournament"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS fk_match_pair_b_same_tournament"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS fk_match_pair_a_same_tournament"#,
                r#"ALTER TABLE players DROP CONSTRAINT IF EXISTS fk_players_community_same_tournament"#,
                r#"ALTER TABLE player_pairs DROP CONSTRAINT IF EXISTS fk_player_pairs_player2_same_tournament"#,
                r#"ALTER TABLE player_pairs DROP CONSTRAINT IF EXISTS fk_player_pairs_player1_same_tournament"#,
                r#"ALTER TABLE prize_rank DROP CONSTRAINT IF EXISTS fk_prize_rank_pair_same_tournament"#,
                r#"ALTER TABLE "transaction" DROP CONSTRAINT IF EXISTS fk_transaction_player_same_tournament"#,
            ],
        )
        .await
    }
}
