mod common;

use std::sync::Arc;

use badminton_tournament_api::domain::repositories::match_repository::MatchRepository;
use badminton_tournament_api::error::AppError;
use badminton_tournament_api::infrastructure::database::entities::r#match as match_entity;
use badminton_tournament_api::infrastructure::database::sea_match_repository::SeaMatchRepository;
use chrono::Utc;
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, EntityTrait, Set};
use tokio::sync::Barrier;
use uuid::Uuid;

// These tests call the repository directly: that is the state a start reaches when the
// service's unlocked `pending` read has gone stale.

async fn seeded_match(test: &TestDb) -> match_entity::Model {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let mut pair_ids = Vec::new();
    for _ in 0..2 {
        let player1 = fixtures.player(tournament.id, community.id).await;
        let player2 = fixtures.player(tournament.id, community.id).await;
        let pair = fixtures
            .player_pair(tournament.id, player1.id, player2.id)
            .await;
        pair_ids.push(pair.id);
    }
    fixtures
        .match_(
            tournament.id,
            round.id,
            Some(pair_ids[0]),
            Some(pair_ids[1]),
        )
        .await
}

async fn reload(test: &TestDb, id: Uuid) -> match_entity::Model {
    match_entity::Entity::find_by_id(id)
        .one(&test.db)
        .await
        .expect("failed to reload match")
        .expect("match missing")
}

fn repository(test: &TestDb) -> SeaMatchRepository {
    SeaMatchRepository::new(Arc::new(test.db.clone()))
}

fn assert_rejected(error: AppError, expected: &str) {
    match error {
        AppError::BadRequest(message) => assert_eq!(message, expected),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[tokio::test]
async fn concurrent_starts_apply_exactly_once() {
    let test = TestDb::new().await;
    let match_id = seeded_match(&test).await.id;

    let barrier = Arc::new(Barrier::new(2));
    let tasks = [(); 2].map(|_| {
        let repo = repository(&test);
        let barrier = barrier.clone();
        tokio::spawn(async move {
            barrier.wait().await;
            repo.start(match_id).await
        })
    });

    let mut winners = Vec::new();
    let mut losers = Vec::new();
    for task in tasks {
        match task.await.expect("start task panicked") {
            Ok(started) => winners.push(started),
            Err(error) => losers.push(error),
        }
    }
    assert_eq!(winners.len(), 1, "exactly one start must win");
    assert_rejected(losers.remove(0), "Can only start pending matches");

    let stored = reload(&test, match_id).await;
    assert_eq!(stored.status, "ongoing");
    assert_eq!(
        stored.started_at.map(|at| at.timestamp_micros()),
        winners[0].started_at.map(|at| at.timestamp_micros())
    );

    test.cleanup().await;
}

#[tokio::test]
async fn late_start_does_not_overwrite_started_at() {
    let test = TestDb::new().await;
    let match_id = seeded_match(&test).await.id;
    let repo = repository(&test);

    repo.start(match_id).await.expect("first start failed");
    let before = reload(&test, match_id).await;

    let error = repo
        .start(match_id)
        .await
        .expect_err("second start must be rejected");
    assert_rejected(error, "Can only start pending matches");
    assert_eq!(reload(&test, match_id).await, before);

    test.cleanup().await;
}

#[tokio::test]
async fn late_start_does_not_regress_a_finished_match() {
    let test = TestDb::new().await;

    for status in ["completed", "walkover"] {
        let match_id = seeded_match(&test).await.id;
        match_entity::ActiveModel {
            id: sea_orm::ActiveValue::Unchanged(match_id),
            status: Set(status.to_string()),
            completed_at: Set(Some(Utc::now().into())),
            ..Default::default()
        }
        .update(&test.db)
        .await
        .expect("failed to finish match");
        let before = reload(&test, match_id).await;

        let error = repository(&test)
            .start(match_id)
            .await
            .expect_err("start of a finished match must be rejected");
        assert_rejected(error, "Can only start pending matches");
        assert_eq!(reload(&test, match_id).await, before);
    }

    test.cleanup().await;
}

#[tokio::test]
async fn start_rejects_a_slot_cleared_after_the_service_read_without_partial_write() {
    let test = TestDb::new().await;
    let match_id = seeded_match(&test).await.id;
    let repo = repository(&test);
    repo.unseed_slot(match_id, 'b')
        .await
        .expect("failed to unseed slot");
    let before = reload(&test, match_id).await;

    let error = repo
        .start(match_id)
        .await
        .expect_err("start of a partially seeded match must be rejected");
    assert_rejected(error, "Match not fully seeded");
    assert_eq!(reload(&test, match_id).await, before);

    test.cleanup().await;
}
