mod common;

use std::sync::Arc;

use badminton_tournament_api::domain::models::match_model::MatchStatus;
use badminton_tournament_api::domain::repositories::group_standing_repository::{
    GroupStandingRepository, MatchStandingResult,
};
use badminton_tournament_api::infrastructure::database::entities::r#match as match_entity;
use badminton_tournament_api::infrastructure::database::match_concurrency::{
    lock_match_for_update, transition_match_status,
};
use badminton_tournament_api::infrastructure::database::sea_group_standing_repository::SeaGroupStandingRepository;
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{EntityTrait, TransactionTrait};
use tokio::sync::Barrier;

#[tokio::test]
async fn conditional_match_status_transition_applies_exactly_once_under_concurrency() {
    let test = TestDb::new().await;
    let match_id = {
        let mut fixtures = FixtureBuilder::new(&test.db);
        let tournament = fixtures.tournament(None).await;
        let phase = fixtures.phase(tournament.id).await;
        let round = fixtures.round(phase.id).await;
        fixtures
            .match_(tournament.id, round.id, None, None)
            .await
            .id
    };

    let barrier = Arc::new(Barrier::new(2));
    let db_a = test.db.clone();
    let barrier_a = barrier.clone();
    let task_a = tokio::spawn(async move {
        barrier_a.wait().await;
        let txn = db_a
            .begin()
            .await
            .expect("failed to begin first transaction");
        lock_match_for_update(&txn, match_id)
            .await
            .expect("failed to lock match in first transaction");
        let changed = transition_match_status(
            &txn,
            match_id,
            &[MatchStatus::Pending],
            MatchStatus::Ongoing,
        )
        .await
        .expect("first conditional transition failed");
        if changed {
            txn.commit().await.expect("failed to commit first winner");
        } else {
            txn.rollback()
                .await
                .expect("failed to roll back first loser");
        }
        changed
    });

    let db_b = test.db.clone();
    let barrier_b = barrier.clone();
    let task_b = tokio::spawn(async move {
        barrier_b.wait().await;
        let txn = db_b
            .begin()
            .await
            .expect("failed to begin second transaction");
        lock_match_for_update(&txn, match_id)
            .await
            .expect("failed to lock match in second transaction");
        let changed = transition_match_status(
            &txn,
            match_id,
            &[MatchStatus::Pending],
            MatchStatus::Ongoing,
        )
        .await
        .expect("second conditional transition failed");
        if changed {
            txn.commit().await.expect("failed to commit second winner");
        } else {
            txn.rollback()
                .await
                .expect("failed to roll back second loser");
        }
        changed
    });

    let first_changed = task_a.await.expect("first transition task panicked");
    let second_changed = task_b.await.expect("second transition task panicked");
    assert_ne!(
        first_changed, second_changed,
        "exactly one concurrent transition must win"
    );

    let final_match = match_entity::Entity::find_by_id(match_id)
        .one(&test.db)
        .await
        .expect("failed to reload match")
        .expect("match missing after concurrent transition");
    assert_eq!(final_match.status, MatchStatus::Ongoing.as_str());

    test.cleanup().await;
}

#[tokio::test]
async fn inverse_group_standing_results_are_serialized_without_deadlock() {
    let test = TestDb::new().await;
    let (group_id, pair_a_id, pair_b_id) = {
        let mut fixtures = FixtureBuilder::new(&test.db);
        let tournament = fixtures.tournament(None).await;
        let community = fixtures.community(tournament.id).await;
        let player1 = fixtures.player(tournament.id, community.id).await;
        let player2 = fixtures.player(tournament.id, community.id).await;
        let player3 = fixtures.player(tournament.id, community.id).await;
        let player4 = fixtures.player(tournament.id, community.id).await;
        let pair_a = fixtures
            .player_pair(tournament.id, player1.id, player2.id)
            .await;
        let pair_b = fixtures
            .player_pair(tournament.id, player3.id, player4.id)
            .await;
        let group = fixtures.group(tournament.id).await;
        fixtures.group_member(group.id, pair_a.id).await;
        fixtures.group_member(group.id, pair_b.id).await;
        (group.id, pair_a.id, pair_b.id)
    };

    let first_result = MatchStandingResult {
        group_id,
        winner_pair_id: pair_a_id,
        loser_pair_id: pair_b_id,
        winner_score: 21,
        loser_score: 10,
    };
    let inverse_result = MatchStandingResult {
        group_id,
        winner_pair_id: pair_b_id,
        loser_pair_id: pair_a_id,
        winner_score: 21,
        loser_score: 10,
    };

    let repo_a = SeaGroupStandingRepository::new(Arc::new(test.db.clone()));
    let repo_b = SeaGroupStandingRepository::new(Arc::new(test.db.clone()));
    let first_task = tokio::spawn(async move { repo_a.apply_match_result(first_result).await });
    let inverse_task = tokio::spawn(async move { repo_b.apply_match_result(inverse_result).await });

    first_task
        .await
        .expect("first standings task panicked")
        .expect("first standings update failed");
    inverse_task
        .await
        .expect("inverse standings task panicked")
        .expect("inverse standings update failed");

    let repo = SeaGroupStandingRepository::new(Arc::new(test.db.clone()));
    let standings = repo
        .list_by_group(group_id, false)
        .await
        .expect("failed to load final standings");
    assert_eq!(standings.len(), 2);
    for pair_id in [pair_a_id, pair_b_id] {
        let standing = standings
            .iter()
            .find(|standing| standing.pair_id == pair_id)
            .expect("standing missing after concurrent updates");
        assert_eq!(standing.matches_played, 2);
        assert_eq!(standing.wins, 1);
        assert_eq!(standing.losses, 1);
        assert_eq!(standing.pf, 31);
        assert_eq!(standing.pa, 31);
        assert_eq!(standing.pd, 0);
    }

    test.cleanup().await;
}
