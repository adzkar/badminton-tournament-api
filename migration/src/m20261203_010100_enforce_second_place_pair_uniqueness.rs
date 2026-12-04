use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Prevent the same pair from holding multiple second-place ranking rows in one tournament.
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
                            SELECT tournament_id, pair_id
                            FROM second_place_ranking
                            GROUP BY tournament_id, pair_id
                            HAVING count(*) > 1
                        ) duplicates
                    ) THEN
                        RAISE EXCEPTION 'second-place ranking preflight failed: duplicate (tournament_id, pair_id) rows exist';
                    END IF;
                END $$;
                "#,
                r#"
                CREATE UNIQUE INDEX uq_second_place_ranking_tournament_pair
                    ON second_place_ranking(tournament_id, pair_id)
                "#,
            ],
        )
        .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[r#"DROP INDEX IF EXISTS uq_second_place_ranking_tournament_pair"#],
        )
        .await
    }
}
