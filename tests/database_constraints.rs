mod common;

use std::sync::Arc;

use badminton_tournament_api::domain::repositories::player_pair_repository::PlayerPairRepository;
use badminton_tournament_api::infrastructure::database::entities::{
    group_members, group_standing, phase, player_pairs, prize_rank, round, users,
};
use badminton_tournament_api::infrastructure::database::sea_player_pair_repository::SeaPlayerPairRepository;
use chrono::Utc;
use common::builders::{FixtureBuilder, TEST_PASSWORD};
use common::test_db::TestDb;
use migration::{Migrator, MigratorTrait};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbBackend, EntityTrait,
    IntoActiveModel, PaginatorTrait, QueryFilter, Set, Statement,
};
use uuid::Uuid;

const QUERY_DRIVEN_INDEXES: [&str; 5] = [
    "idx_transaction_live_tournament_date",
    "idx_transaction_live_player_date",
    "idx_transaction_live_type_date",
    "idx_group_members_pair_group",
    "idx_players_community_id",
];

fn now() -> sea_orm::prelude::DateTimeWithTimeZone {
    Utc::now().into()
}

async fn index_names(db: &DatabaseConnection) -> Vec<String> {
    let index_rows = db
        .query_all(Statement::from_string(
            DbBackend::Postgres,
            "SELECT indexname FROM pg_indexes WHERE schemaname = current_schema()",
        ))
        .await
        .expect("failed to inspect indexes");
    index_rows
        .iter()
        .map(|row| {
            row.try_get("", "indexname")
                .expect("failed to decode index")
        })
        .collect()
}

async fn index_definition(db: &DatabaseConnection, index_name: &str) -> String {
    let row = db
        .query_one(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT indexdef FROM pg_indexes \
             WHERE schemaname = current_schema() AND indexname = $1",
            vec![index_name.into()],
        ))
        .await
        .expect("failed to inspect index definition")
        .unwrap_or_else(|| panic!("missing index {index_name}"));
    row.try_get("", "indexdef")
        .expect("failed to decode index definition")
}

async fn assert_transaction_index_columns(
    db: &DatabaseConnection,
    expected_columns: [(&str, &str); 3],
) {
    for (index_name, column_list) in expected_columns {
        let definition = index_definition(db, index_name).await;
        assert!(
            definition.contains(column_list),
            "index {index_name} does not have expected columns {column_list}: {definition}"
        );
    }
}

async fn insert_group_member(
    db: &DatabaseConnection,
    group_id: Uuid,
    pair_id: Uuid,
) -> Result<group_members::Model, sea_orm::DbErr> {
    group_members::ActiveModel {
        id: Set(Uuid::new_v4()),
        group_id: Set(group_id),
        pair_id: Set(pair_id),
    }
    .insert(db)
    .await
}

async fn insert_group_standing(
    db: &DatabaseConnection,
    group_id: Uuid,
    pair_id: Uuid,
) -> Result<group_standing::Model, sea_orm::DbErr> {
    group_standing::ActiveModel {
        id: Set(Uuid::new_v4()),
        group_id: Set(group_id),
        pair_id: Set(pair_id),
        matches_played: Set(0),
        wins: Set(0),
        losses: Set(0),
        pf: Set(0),
        pa: Set(0),
        pd: Set(0),
        position: Set(None),
        tiebreak_method: Set(None),
        updated_at: Set(now()),
    }
    .insert(db)
    .await
}

fn pair_model(
    tournament_id: Uuid,
    player1_id: Uuid,
    player2_id: Uuid,
    deleted: bool,
) -> player_pairs::ActiveModel {
    player_pairs::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        player1_id: Set(player1_id),
        player2_id: Set(player2_id),
        status: Set("active".to_string()),
        notes: Set(None),
        created_at: Set(now()),
        updated_at: Set(now()),
        deleted_at: Set(deleted.then(now)),
    }
}

fn prize_rank_model(
    tournament_id: Uuid,
    pair_id: Uuid,
    rank: i32,
    gross_amount: i32,
    shuttle_deduction: i32,
    net_amount: i32,
) -> prize_rank::ActiveModel {
    prize_rank::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        rank: Set(rank),
        pair_id: Set(pair_id),
        gross_amount: Set(gross_amount),
        shuttle_deduction: Set(shuttle_deduction),
        net_amount: Set(net_amount),
        created_at: Set(now()),
        updated_at: Set(now()),
        deleted_at: Set(None),
        paid_at: Set(None),
        paid_by: Set(None),
        voided_at: Set(None),
        voided_by: Set(None),
    }
}

#[tokio::test]
async fn constraint_inventory_indexes_and_checks_exist() {
    let test = TestDb::new().await;

    let indexes = index_names(&test.db).await;
    for expected in [
        "uq_group_members_group_pair",
        "uq_group_standing_group_pair",
        "uq_second_place_ranking_tournament_pair",
        "uq_player_pairs_live_canonical",
        "uq_prize_rank_live_tournament_pair",
        "uq_tournament_prize_live_tournament_rank",
        "idx_prize_rank_live_tournament_rank",
        "uq_phase_live_tournament_sequence",
        "uq_round_live_phase_sequence",
        "uq_users_live_email",
        "uq_players_tournament_id",
        "uq_player_pairs_tournament_id",
        "uq_communities_tournament_id",
        "uq_groups_tournament_id",
        "uq_courts_tournament_id",
        "uq_match_tournament_id",
        "idx_transaction_live_tournament_date",
        "idx_transaction_live_player_date",
        "idx_transaction_live_type_date",
        "idx_group_members_pair_group",
        "idx_players_community_id",
    ] {
        assert!(
            indexes.iter().any(|index| index == expected),
            "missing index {expected}; found {indexes:?}"
        );
    }

    let constraint_rows = test
        .db
        .query_all(Statement::from_string(
            DbBackend::Postgres,
            "SELECT con.conname \
             FROM pg_constraint con \
             JOIN pg_class cls ON cls.oid = con.conrelid \
             JOIN pg_namespace nsp ON nsp.oid = cls.relnamespace \
             WHERE nsp.nspname = current_schema()",
        ))
        .await
        .expect("failed to inspect constraints");
    let constraints: Vec<String> = constraint_rows
        .iter()
        .map(|row| {
            row.try_get("", "conname")
                .expect("failed to decode constraint")
        })
        .collect();
    for expected in [
        "ck_player_pairs_distinct_players",
        "ck_player_pairs_canonical_order",
        "ck_player_pairs_status_valid",
        "ck_prize_rank_rank_positive",
        "ck_prize_rank_amounts_nonnegative",
        "ck_prize_rank_net_amount",
        "ck_tournament_prize_rank_positive",
        "ck_tournament_prize_amount_nonnegative",
        "ck_tournament_prize_max_pairs_positive",
        "ck_match_numeric_values",
        "ck_match_distinct_winner_loser",
        "ck_match_distinct_pair_slots",
        "ck_match_next_slot_valid",
        "ck_match_next_slot_pair",
        "ck_tournaments_financial_nonnegative",
        "ck_tournaments_status_valid",
        "ck_tournaments_date_order",
        "ck_phase_type_valid",
        "ck_phase_sequence_positive",
        "ck_round_sequence_positive",
        "ck_group_standing_tiebreak_valid",
        "ck_second_place_ranking_advancement_valid",
        "ck_player_registration_registered_by_valid",
        "fk_transaction_player_same_tournament",
        "fk_prize_rank_pair_same_tournament",
        "fk_player_pairs_player1_same_tournament",
        "fk_player_pairs_player2_same_tournament",
        "fk_players_community_same_tournament",
        "fk_match_pair_a_same_tournament",
        "fk_match_pair_b_same_tournament",
        "fk_match_winner_same_tournament",
        "fk_match_loser_same_tournament",
        "fk_match_court_same_tournament",
        "fk_match_next_match_same_tournament",
        "fk_second_place_pair_same_tournament",
        "fk_second_place_group_same_tournament",
        "fk_player_registration_player_same_tournament",
    ] {
        assert!(
            constraints.iter().any(|name| name == expected),
            "missing constraint {expected}; found {constraints:?}"
        );
    }

    test.cleanup().await;
}

#[tokio::test]
async fn query_index_migration_rolls_back_and_reapplies() {
    let test = TestDb::new().await;
    let original_transaction_indexes = [
        (
            "idx_transaction_live_tournament_date",
            "(tournament_id, transacted_at, created_at)",
        ),
        (
            "idx_transaction_live_player_date",
            "(tournament_id, player_id, transacted_at, created_at)",
        ),
        (
            "idx_transaction_live_type_date",
            "(tournament_id, transaction_type, transacted_at, created_at)",
        ),
    ];
    let reconciled_transaction_indexes = [
        (
            "idx_transaction_live_tournament_date",
            "(tournament_id, transacted_at, created_at, id)",
        ),
        (
            "idx_transaction_live_player_date",
            "(tournament_id, player_id, transacted_at, created_at, id)",
        ),
        (
            "idx_transaction_live_type_date",
            "(tournament_id, transaction_type, transacted_at, created_at, id)",
        ),
    ];

    let initial_indexes = index_names(&test.db).await;
    for expected in QUERY_DRIVEN_INDEXES {
        assert!(
            initial_indexes.iter().any(|index| index == expected),
            "missing initial index {expected}; found {initial_indexes:?}"
        );
    }
    assert_transaction_index_columns(&test.db, reconciled_transaction_indexes).await;

    let migration_files = Migrator::get_migration_with_status(&test.db)
        .await
        .expect("failed to inspect migration status");
    let migration_names: Vec<&str> = migration_files.iter().map(|m| m.name()).collect();
    assert_eq!(
        migration_names.last().copied(),
        Some("m20261209_000000_add_prize_payout_tracking"),
        "this rollback test must be updated when the prize-payout migration is no longer the head"
    );
    assert_eq!(
        migration_names.iter().rev().nth(1).copied(),
        Some("m20261207_000000_create_tournament_prize_table"),
        "the tournament-prize migration must directly precede the prize-payout migration"
    );
    assert_eq!(
        migration_names.iter().rev().nth(2).copied(),
        Some("m20261204_010000_reconcile_transaction_ordering_indexes"),
        "the transaction-ordering migration must directly precede the tournament-prize migration"
    );

    Migrator::down(&test.db, Some(1))
        .await
        .expect("failed to roll back prize-payout migration");
    assert!(
        !index_names(&test.db)
            .await
            .iter()
            .any(|index| index == "idx_transaction_prize_rank"),
        "prize-payout index still exists after rollback"
    );

    Migrator::down(&test.db, Some(1))
        .await
        .expect("failed to roll back tournament-prize migration");
    assert!(
        !index_names(&test.db)
            .await
            .iter()
            .any(|index| index == "uq_tournament_prize_live_tournament_rank"),
        "tournament-prize index still exists after rollback"
    );

    Migrator::down(&test.db, Some(1))
        .await
        .expect("failed to roll back transaction-ordering index migration");
    assert_transaction_index_columns(&test.db, original_transaction_indexes).await;

    Migrator::down(&test.db, Some(1))
        .await
        .expect("failed to roll back query index migration");
    let rolled_back_indexes = index_names(&test.db).await;
    for expected in QUERY_DRIVEN_INDEXES {
        assert!(
            !rolled_back_indexes.iter().any(|index| index == expected),
            "index {expected} still exists after rollback"
        );
    }

    Migrator::up(&test.db, Some(1))
        .await
        .expect("failed to reapply query index migration");
    assert_transaction_index_columns(&test.db, original_transaction_indexes).await;

    Migrator::up(&test.db, Some(1))
        .await
        .expect("failed to reapply transaction-ordering index migration");
    let reapplied_indexes = index_names(&test.db).await;
    for expected in QUERY_DRIVEN_INDEXES {
        assert!(
            reapplied_indexes.iter().any(|index| index == expected),
            "missing reapplied index {expected}; found {reapplied_indexes:?}"
        );
    }
    assert_transaction_index_columns(&test.db, reconciled_transaction_indexes).await;

    Migrator::up(&test.db, Some(1))
        .await
        .expect("failed to reapply tournament-prize migration");
    assert!(
        index_names(&test.db)
            .await
            .iter()
            .any(|index| index == "uq_tournament_prize_live_tournament_rank"),
        "tournament-prize index missing after reapply"
    );

    Migrator::up(&test.db, Some(1))
        .await
        .expect("failed to reapply prize-payout migration");
    assert!(
        index_names(&test.db)
            .await
            .iter()
            .any(|index| index == "idx_transaction_prize_rank"),
        "prize-payout index missing after reapply"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn concurrent_group_member_and_standing_inserts_cannot_duplicate() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = fixtures.tournament_with_pair(None).await;
    let group = fixtures.group(fixture.tournament.id).await;

    let (first_member, second_member) = tokio::join!(
        insert_group_member(&test.db, group.id, fixture.pair.id),
        insert_group_member(&test.db, group.id, fixture.pair.id)
    );
    let member_successes = [first_member, second_member]
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(1, member_successes);
    assert_eq!(
        1,
        group_members::Entity::find()
            .filter(group_members::Column::GroupId.eq(group.id))
            .filter(group_members::Column::PairId.eq(fixture.pair.id))
            .count(&test.db)
            .await
            .expect("failed to count group members")
    );

    let (first_standing, second_standing) = tokio::join!(
        insert_group_standing(&test.db, group.id, fixture.pair.id),
        insert_group_standing(&test.db, group.id, fixture.pair.id)
    );
    let standing_successes = [first_standing, second_standing]
        .iter()
        .filter(|result| result.is_ok())
        .count();
    assert_eq!(1, standing_successes);

    test.cleanup().await;
}

#[tokio::test]
async fn player_pair_constraints_reject_self_reversed_and_live_duplicates() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = fixtures.tournament_with_pair(None).await;
    assert!(fixture.pair.player1_id < fixture.pair.player2_id);

    let self_pair = pair_model(
        fixture.tournament.id,
        fixture.player1.id,
        fixture.player1.id,
        false,
    )
    .insert(&test.db)
    .await;
    assert!(self_pair.is_err(), "database accepted a self-pair");

    let reversed_duplicate = pair_model(
        fixture.tournament.id,
        fixture.pair.player2_id,
        fixture.pair.player1_id,
        false,
    )
    .insert(&test.db)
    .await;
    assert!(
        reversed_duplicate.is_err(),
        "database accepted a reversed duplicate pair"
    );

    let exact_duplicate = pair_model(
        fixture.tournament.id,
        fixture.pair.player1_id,
        fixture.pair.player2_id,
        false,
    )
    .insert(&test.db)
    .await;
    assert!(
        exact_duplicate.is_err(),
        "database accepted a live canonical duplicate pair"
    );

    let deleted_duplicate = pair_model(
        fixture.tournament.id,
        fixture.pair.player1_id,
        fixture.pair.player2_id,
        true,
    )
    .insert(&test.db)
    .await;
    assert!(
        deleted_duplicate.is_ok(),
        "DG-06 partial uniqueness should ignore deleted rows: {deleted_duplicate:?}"
    );

    let status_player1 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let status_player2 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let (first, second) = if status_player1.id < status_player2.id {
        (status_player1.id, status_player2.id)
    } else {
        (status_player2.id, status_player1.id)
    };
    let mut invalid_status = pair_model(fixture.tournament.id, first, second, false);
    invalid_status.status = Set("suspended".to_string());
    let result = invalid_status.insert(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted an undocumented player-pair status"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn player_pair_repository_normalizes_reversed_input_before_writing() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let low_player = fixtures.player(tournament.id, community.id).await;
    let high_player = fixtures.player(tournament.id, community.id).await;
    let (first, second) = if low_player.id < high_player.id {
        (low_player.id, high_player.id)
    } else {
        (high_player.id, low_player.id)
    };

    let repository = SeaPlayerPairRepository::new(Arc::new(test.db.clone()));
    let pair = repository
        .create(
            tournament.id,
            second,
            first,
            badminton_tournament_api::api::dto::player_pair_dto::PlayerPairStatus::Active,
            None,
        )
        .await
        .expect("repository should normalize and insert reversed input");

    assert_eq!(first, pair.player1_id);
    assert_eq!(second, pair.player2_id);

    test.cleanup().await;
}

#[tokio::test]
async fn prize_rank_constraints_enforce_amounts_pair_uniqueness_and_shared_ranks() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = fixtures.tournament_with_pair(None).await;
    fixtures
        .prize_rank(fixture.tournament.id, fixture.pair.id)
        .await;

    let probe_player1 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let probe_player2 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let probe_pair = fixtures
        .player_pair(fixture.tournament.id, probe_player1.id, probe_player2.id)
        .await;

    for (rank, gross, deduction, net, label) in [
        (0, 100, 0, 100, "zero rank"),
        (-1, 100, 0, 100, "negative rank"),
        (2, -1, 0, -1, "negative gross amount"),
        (2, 100, -1, 101, "negative deduction"),
        (2, 100, 0, -1, "negative net amount"),
        (2, 100, 10, 95, "inconsistent net amount"),
    ] {
        let result = prize_rank_model(
            fixture.tournament.id,
            probe_pair.id,
            rank,
            gross,
            deduction,
            net,
        )
        .insert(&test.db)
        .await;
        assert!(result.is_err(), "database accepted {label}");
    }

    let duplicate_pair = prize_rank_model(fixture.tournament.id, fixture.pair.id, 2, 100, 0, 100)
        .insert(&test.db)
        .await;
    assert!(
        duplicate_pair.is_err(),
        "database accepted a duplicate live pair prize rank"
    );

    let joint_player1 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let joint_player2 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let joint_pair = fixtures
        .player_pair(fixture.tournament.id, joint_player1.id, joint_player2.id)
        .await;

    for pair_id in [probe_pair.id, joint_pair.id] {
        let joint_third = prize_rank_model(fixture.tournament.id, pair_id, 3, 100, 0, 100)
            .insert(&test.db)
            .await;
        assert!(
            joint_third.is_ok(),
            "database rejected documented joint-third rank sharing: {joint_third:?}"
        );
    }

    test.cleanup().await;
}

#[tokio::test]
async fn phase_and_round_sequence_constraints_reject_non_positive_values() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = fixtures.tournament_with_pair(None).await;

    let invalid_phase = phase::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(fixture.tournament.id),
        r#type: Set("group".to_string()),
        name: Set("Invalid Phase".to_string()),
        sequence: Set(0),
        deleted_at: Set(None),
        created_at: Set(now()),
        updated_at: Set(now()),
        second_place_slots: Set(None),
    }
    .insert(&test.db)
    .await;
    assert!(
        invalid_phase.is_err(),
        "database accepted a non-positive phase sequence"
    );

    let valid_phase = fixtures.phase(fixture.tournament.id).await;
    let invalid_round = round::ActiveModel {
        id: Set(Uuid::new_v4()),
        phase_id: Set(valid_phase.id),
        name: Set("Invalid Round".to_string()),
        sequence: Set(0),
        deleted_at: Set(None),
        created_at: Set(now()),
        updated_at: Set(now()),
    }
    .insert(&test.db)
    .await;
    assert!(
        invalid_round.is_err(),
        "database accepted a non-positive round sequence"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn match_numeric_and_bracket_wiring_constraints_are_enforced() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = fixtures.tournament_with_pair(None).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let match_row = fixtures
        .match_(fixture.tournament.id, round.id, Some(fixture.pair.id), None)
        .await;

    let mut negative_score = match_row.clone().into_active_model();
    negative_score.winner_score = Set(Some(-1));
    let result = negative_score.update(&test.db).await;
    assert!(result.is_err(), "database accepted a negative score");

    let mut non_positive_target = match_row.clone().into_active_model();
    non_positive_target.points_to_win = Set(Some(0));
    let result = non_positive_target.update(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted non-positive points_to_win"
    );

    let mut same_pair_slots = match_row.clone().into_active_model();
    same_pair_slots.pair_b_id = Set(match_row.pair_a_id);
    let result = same_pair_slots.update(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted identical pair_a_id and pair_b_id"
    );

    let mut missing_slot = match_row.clone().into_active_model();
    missing_slot.next_match_id = Set(Some(match_row.id));
    missing_slot.next_match_slot = Set(None);
    let result = missing_slot.update(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted next_match_id without next_match_slot"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn live_user_email_uniqueness_allows_reuse_after_soft_delete() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let user = fixtures.user("admin").await;

    let duplicate_live = users::ActiveModel {
        id: Set(Uuid::new_v4()),
        name: Set("Duplicate".to_string()),
        email: Set(user.email.clone()),
        password_hash: Set(bcrypt::hash(TEST_PASSWORD, bcrypt::DEFAULT_COST).expect("hash")),
        created_at: Set(now()),
        updated_at: Set(now()),
        deleted_at: Set(None),
    }
    .insert(&test.db)
    .await;
    assert!(
        duplicate_live.is_err(),
        "database accepted duplicate live user email"
    );

    let mut deleted_user = user.clone().into_active_model();
    deleted_user.deleted_at = Set(Some(now()));
    deleted_user
        .update(&test.db)
        .await
        .expect("failed to soft-delete user");

    let reused_after_delete = users::ActiveModel {
        id: Set(Uuid::new_v4()),
        name: Set("Reused".to_string()),
        email: Set(user.email.clone()),
        password_hash: Set(bcrypt::hash(TEST_PASSWORD, bcrypt::DEFAULT_COST).expect("hash")),
        created_at: Set(now()),
        updated_at: Set(now()),
        deleted_at: Set(None),
    }
    .insert(&test.db)
    .await;
    assert!(
        reused_after_delete.is_ok(),
        "DG-06 partial uniqueness should allow email reuse after soft delete"
    );

    test.cleanup().await;
}
