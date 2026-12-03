use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Enforce non-DG-15 match invariants without encoding match lifecycle semantics.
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
                        SELECT 1 FROM "match"
                        WHERE (winner_score IS NOT NULL AND winner_score < 0)
                           OR (loser_score IS NOT NULL AND loser_score < 0)
                           OR (shuttles_used IS NOT NULL AND shuttles_used < 0)
                           OR (points_to_win IS NOT NULL AND points_to_win <= 0)
                    ) THEN
                        RAISE EXCEPTION 'match preflight failed: negative or non-positive numeric values exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM "match"
                        WHERE (winner_id IS NOT NULL AND loser_id IS NOT NULL AND winner_id = loser_id)
                           OR (pair_a_id IS NOT NULL AND pair_b_id IS NOT NULL AND pair_a_id = pair_b_id)
                    ) THEN
                        RAISE EXCEPTION 'match preflight failed: indistinct pair references exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM "match"
                        WHERE (next_match_slot IS NOT NULL AND next_match_slot NOT IN ('pair_a', 'pair_b'))
                           OR ((next_match_id IS NULL) <> (next_match_slot IS NULL))
                    ) THEN
                        RAISE EXCEPTION 'match preflight failed: invalid next-match slot wiring exists';
                    END IF;
                END $$;
                "#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT ck_match_numeric_values
                    CHECK (
                        (winner_score IS NULL OR winner_score >= 0) AND
                        (loser_score IS NULL OR loser_score >= 0) AND
                        (shuttles_used IS NULL OR shuttles_used >= 0) AND
                        (points_to_win IS NULL OR points_to_win > 0)
                    )
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT ck_match_numeric_values"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT ck_match_distinct_winner_loser
                    CHECK (winner_id IS NULL OR loser_id IS NULL OR winner_id <> loser_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT ck_match_distinct_winner_loser"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT ck_match_distinct_pair_slots
                    CHECK (pair_a_id IS NULL OR pair_b_id IS NULL OR pair_a_id <> pair_b_id)
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT ck_match_distinct_pair_slots"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT ck_match_next_slot_valid
                    CHECK (next_match_slot IS NULL OR next_match_slot IN ('pair_a', 'pair_b'))
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT ck_match_next_slot_valid"#,
                r#"
                ALTER TABLE "match"
                    ADD CONSTRAINT ck_match_next_slot_pair
                    CHECK ((next_match_id IS NULL) = (next_match_slot IS NULL))
                    NOT VALID
                "#,
                r#"ALTER TABLE "match" VALIDATE CONSTRAINT ck_match_next_slot_pair"#,
            ],
        )
        .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS ck_match_next_slot_pair"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS ck_match_next_slot_valid"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS ck_match_distinct_pair_slots"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS ck_match_distinct_winner_loser"#,
                r#"ALTER TABLE "match" DROP CONSTRAINT IF EXISTS ck_match_numeric_values"#,
            ],
        )
        .await
    }
}
