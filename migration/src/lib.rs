pub use sea_orm_migration::prelude::*;

mod constraint_utils;
mod m20260424_031215_create_roles_table;
mod m20260424_031314_create_users_table;
mod m20260424_031334_create_user_roles_table;
mod m20260425_095819_create_tournaments_table;
mod m20260425_115216_add_test_users;
mod m20260425_153930_create_communities_table;
mod m20260425_171045_create_players_table;
mod m20260425_200000_create_tournament_admins_table;
mod m20260426_022336_create_player_pairs_table;
mod m20260426_035135_create_courts_table;
mod m20260426_070052_create_player_registrations_table;
mod m20260426_095034_create_groups_table;
mod m20260426_095058_create_group_members_table;
mod m20260426_152852_create_transaction_types_table;
mod m20260426_160536_create_phases_table;
mod m20260427_094743_create_rounds_table;
mod m20260428_120000_add_second_place_slots_to_phases;
mod m20260428_120100_create_matches_table;
mod m20260428_120200_create_group_standings_table;
mod m20260428_120300_create_second_place_rankings_table;
mod m20260430_000000_add_scores_to_matches;
mod m20260504_155700_create_transactions_table;
mod m20260506_140903_create_prize_ranks_table;
mod m20260511_061200_add_players_tournament_name_index;
mod m20260512_000000_remove_known_test_users;
mod m20261203_000100_enforce_transaction_integrity;
mod m20261203_010000_enforce_group_membership_uniqueness;
mod m20261203_010100_enforce_second_place_pair_uniqueness;
mod m20261203_010200_enforce_player_pair_constraints;
mod m20261203_010300_enforce_prize_rank_constraints;
mod m20261203_010400_enforce_match_basic_constraints;
mod m20261203_010500_enforce_tournament_and_enum_constraints;
mod m20261203_010600_reconcile_soft_delete_uniqueness;
mod m20261203_020000_add_tournament_scoped_unique_indexes;
mod m20261203_020100_enforce_cross_tournament_integrity;
mod m20261204_000000_add_query_driven_indexes;
mod m20261204_010000_reconcile_transaction_ordering_indexes;
mod m20261207_000000_create_tournament_prize_table;
mod m20261209_000000_add_prize_payout_tracking;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20260424_031215_create_roles_table::Migration),
            Box::new(m20260424_031314_create_users_table::Migration),
            Box::new(m20260424_031334_create_user_roles_table::Migration),
            Box::new(m20260425_095819_create_tournaments_table::Migration),
            Box::new(m20260425_115216_add_test_users::Migration),
            Box::new(m20260425_153930_create_communities_table::Migration),
            Box::new(m20260425_171045_create_players_table::Migration),
            Box::new(m20260425_200000_create_tournament_admins_table::Migration),
            Box::new(m20260426_022336_create_player_pairs_table::Migration),
            Box::new(m20260426_035135_create_courts_table::Migration),
            Box::new(m20260426_070052_create_player_registrations_table::Migration),
            Box::new(m20260426_095034_create_groups_table::Migration),
            Box::new(m20260426_095058_create_group_members_table::Migration),
            Box::new(m20260426_152852_create_transaction_types_table::Migration),
            Box::new(m20260426_160536_create_phases_table::Migration),
            Box::new(m20260427_094743_create_rounds_table::Migration),
            Box::new(m20260428_120000_add_second_place_slots_to_phases::Migration),
            Box::new(m20260428_120100_create_matches_table::Migration),
            Box::new(m20260428_120200_create_group_standings_table::Migration),
            Box::new(m20260428_120300_create_second_place_rankings_table::Migration),
            Box::new(m20260430_000000_add_scores_to_matches::Migration),
            Box::new(m20260504_155700_create_transactions_table::Migration),
            Box::new(m20260506_140903_create_prize_ranks_table::Migration),
            Box::new(m20260511_061200_add_players_tournament_name_index::Migration),
            Box::new(m20260512_000000_remove_known_test_users::Migration),
            Box::new(m20261203_000100_enforce_transaction_integrity::Migration),
            Box::new(m20261203_010000_enforce_group_membership_uniqueness::Migration),
            Box::new(m20261203_010100_enforce_second_place_pair_uniqueness::Migration),
            Box::new(m20261203_010200_enforce_player_pair_constraints::Migration),
            Box::new(m20261203_010300_enforce_prize_rank_constraints::Migration),
            Box::new(m20261203_010400_enforce_match_basic_constraints::Migration),
            Box::new(m20261203_010500_enforce_tournament_and_enum_constraints::Migration),
            Box::new(m20261203_010600_reconcile_soft_delete_uniqueness::Migration),
            Box::new(m20261203_020000_add_tournament_scoped_unique_indexes::Migration),
            Box::new(m20261203_020100_enforce_cross_tournament_integrity::Migration),
            Box::new(m20261204_000000_add_query_driven_indexes::Migration),
            Box::new(m20261204_010000_reconcile_transaction_ordering_indexes::Migration),
            Box::new(m20261207_000000_create_tournament_prize_table::Migration),
            Box::new(m20261209_000000_add_prize_payout_tracking::Migration),
        ]
    }
}
