use sea_orm_migration::prelude::*;

use crate::constraint_utils::execute_statements;

/// Add non-partial tournament-scoped surrogate-key unique indexes for composite FK targets.
///
/// The `id` columns are already globally unique primary keys, so uniqueness of each
/// `(tournament_id, id)` pair requires no data preflight.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"
                CREATE UNIQUE INDEX uq_players_tournament_id
                    ON players(tournament_id, id)
                "#,
                r#"
                CREATE UNIQUE INDEX uq_player_pairs_tournament_id
                    ON player_pairs(tournament_id, id)
                "#,
                r#"
                CREATE UNIQUE INDEX uq_communities_tournament_id
                    ON communities(tournament_id, id)
                "#,
                r#"
                CREATE UNIQUE INDEX uq_groups_tournament_id
                    ON "groups"(tournament_id, id)
                "#,
                r#"
                CREATE UNIQUE INDEX uq_courts_tournament_id
                    ON courts(tournament_id, id)
                "#,
                r#"
                CREATE UNIQUE INDEX uq_match_tournament_id
                    ON "match"(tournament_id, id)
                "#,
            ],
        )
        .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        execute_statements(
            manager,
            &[
                r#"DROP INDEX IF EXISTS uq_match_tournament_id"#,
                r#"DROP INDEX IF EXISTS uq_courts_tournament_id"#,
                r#"DROP INDEX IF EXISTS uq_groups_tournament_id"#,
                r#"DROP INDEX IF EXISTS uq_communities_tournament_id"#,
                r#"DROP INDEX IF EXISTS uq_player_pairs_tournament_id"#,
                r#"DROP INDEX IF EXISTS uq_players_tournament_id"#,
            ],
        )
        .await
    }
}
