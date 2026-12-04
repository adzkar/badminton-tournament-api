use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Enforce tournament numeric/date invariants, positive phase/round sequences, and documented enum values outside match lifecycle.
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
                        SELECT 1 FROM tournaments
                        WHERE registration_fee < 0
                           OR shuttle_deposit < 0
                           OR shuttle_price < 0
                           OR status NOT IN ('draft', 'active', 'completed')
                           OR (ended_at IS NOT NULL AND started_at IS NOT NULL AND ended_at < started_at)
                    ) THEN
                        RAISE EXCEPTION 'tournament preflight failed: negative values, invalid status, or inverted dates exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM phase
                        WHERE type NOT IN ('group', 'playoff', 'knockout')
                    ) THEN
                        RAISE EXCEPTION 'phase preflight failed: invalid type values exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM phase WHERE sequence < 1
                    ) THEN
                        RAISE EXCEPTION 'phase preflight failed: non-positive sequence values exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM round WHERE sequence < 1
                    ) THEN
                        RAISE EXCEPTION 'round preflight failed: non-positive sequence values exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM player_pairs
                        WHERE status NOT IN ('active', 'disqualified')
                    ) THEN
                        RAISE EXCEPTION 'player pair preflight failed: invalid status values exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM group_standing
                        WHERE tiebreak_method IS NOT NULL
                          AND tiebreak_method NOT IN ('normal', 'arbitrary')
                    ) THEN
                        RAISE EXCEPTION 'group standing preflight failed: invalid tiebreak_method values exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM second_place_ranking
                        WHERE advancement IS NOT NULL
                          AND advancement NOT IN ('direct_knockout', 'playoff', 'eliminated')
                    ) THEN
                        RAISE EXCEPTION 'second-place ranking preflight failed: invalid advancement values exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM player_registration
                        WHERE registered_by NOT IN ('self', 'admin', 'superadmin')
                    ) THEN
                        RAISE EXCEPTION 'player registration preflight failed: invalid registered_by values exist';
                    END IF;
                END $$;
                "#,
                r#"
                ALTER TABLE tournaments
                    ADD CONSTRAINT ck_tournaments_financial_nonnegative
                    CHECK (registration_fee >= 0 AND shuttle_deposit >= 0 AND shuttle_price >= 0)
                    NOT VALID
                "#,
                r#"ALTER TABLE tournaments VALIDATE CONSTRAINT ck_tournaments_financial_nonnegative"#,
                r#"
                ALTER TABLE tournaments
                    ADD CONSTRAINT ck_tournaments_status_valid
                    CHECK (status IN ('draft', 'active', 'completed'))
                    NOT VALID
                "#,
                r#"ALTER TABLE tournaments VALIDATE CONSTRAINT ck_tournaments_status_valid"#,
                r#"
                ALTER TABLE tournaments
                    ADD CONSTRAINT ck_tournaments_date_order
                    CHECK (ended_at IS NULL OR started_at IS NULL OR ended_at >= started_at)
                    NOT VALID
                "#,
                r#"ALTER TABLE tournaments VALIDATE CONSTRAINT ck_tournaments_date_order"#,
                r#"
                ALTER TABLE phase
                    ADD CONSTRAINT ck_phase_type_valid
                    CHECK (type IN ('group', 'playoff', 'knockout'))
                    NOT VALID
                "#,
                r#"ALTER TABLE phase VALIDATE CONSTRAINT ck_phase_type_valid"#,
                r#"
                ALTER TABLE phase
                    ADD CONSTRAINT ck_phase_sequence_positive
                    CHECK (sequence >= 1)
                    NOT VALID
                "#,
                r#"ALTER TABLE phase VALIDATE CONSTRAINT ck_phase_sequence_positive"#,
                r#"
                ALTER TABLE round
                    ADD CONSTRAINT ck_round_sequence_positive
                    CHECK (sequence >= 1)
                    NOT VALID
                "#,
                r#"ALTER TABLE round VALIDATE CONSTRAINT ck_round_sequence_positive"#,
                r#"
                ALTER TABLE player_pairs
                    ADD CONSTRAINT ck_player_pairs_status_valid
                    CHECK (status IN ('active', 'disqualified'))
                    NOT VALID
                "#,
                r#"ALTER TABLE player_pairs VALIDATE CONSTRAINT ck_player_pairs_status_valid"#,
                r#"
                ALTER TABLE group_standing
                    ADD CONSTRAINT ck_group_standing_tiebreak_valid
                    CHECK (tiebreak_method IS NULL OR tiebreak_method IN ('normal', 'arbitrary'))
                    NOT VALID
                "#,
                r#"ALTER TABLE group_standing VALIDATE CONSTRAINT ck_group_standing_tiebreak_valid"#,
                r#"
                ALTER TABLE second_place_ranking
                    ADD CONSTRAINT ck_second_place_ranking_advancement_valid
                    CHECK (advancement IS NULL OR advancement IN ('direct_knockout', 'playoff', 'eliminated'))
                    NOT VALID
                "#,
                r#"ALTER TABLE second_place_ranking VALIDATE CONSTRAINT ck_second_place_ranking_advancement_valid"#,
                r#"
                ALTER TABLE player_registration
                    ADD CONSTRAINT ck_player_registration_registered_by_valid
                    CHECK (registered_by IN ('self', 'admin', 'superadmin'))
                    NOT VALID
                "#,
                r#"ALTER TABLE player_registration VALIDATE CONSTRAINT ck_player_registration_registered_by_valid"#,
            ],
        )
        .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"ALTER TABLE player_registration DROP CONSTRAINT IF EXISTS ck_player_registration_registered_by_valid"#,
                r#"ALTER TABLE second_place_ranking DROP CONSTRAINT IF EXISTS ck_second_place_ranking_advancement_valid"#,
                r#"ALTER TABLE group_standing DROP CONSTRAINT IF EXISTS ck_group_standing_tiebreak_valid"#,
                r#"ALTER TABLE player_pairs DROP CONSTRAINT IF EXISTS ck_player_pairs_status_valid"#,
                r#"ALTER TABLE round DROP CONSTRAINT IF EXISTS ck_round_sequence_positive"#,
                r#"ALTER TABLE phase DROP CONSTRAINT IF EXISTS ck_phase_sequence_positive"#,
                r#"ALTER TABLE phase DROP CONSTRAINT IF EXISTS ck_phase_type_valid"#,
                r#"ALTER TABLE tournaments DROP CONSTRAINT IF EXISTS ck_tournaments_date_order"#,
                r#"ALTER TABLE tournaments DROP CONSTRAINT IF EXISTS ck_tournaments_status_valid"#,
                r#"ALTER TABLE tournaments DROP CONSTRAINT IF EXISTS ck_tournaments_financial_nonnegative"#,
            ],
        )
        .await
    }
}
