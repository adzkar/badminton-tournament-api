mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    group_standing, phase, player_pairs, r#match as match_entity, round,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use serde_json::{json, Value};
use uuid::Uuid;

struct KnockoutFixture {
    tournament_id: Uuid,
    token: String,
    semifinal_a_id: Uuid,
    semifinal_b_id: Uuid,
    final_id: Uuid,
    third_place_id: Uuid,
    pairs: Vec<player_pairs::Model>,
}

fn response_error(body: &Value) -> String {
    body["error"]["message"]
        .as_str()
        .unwrap_or_else(|| body["message"].as_str().unwrap_or_default())
        .to_string()
}

async fn reload_match(db: &DatabaseConnection, id: Uuid) -> match_entity::Model {
    match_entity::Entity::find_by_id(id)
        .one(db)
        .await
        .expect("failed to reload match")
        .expect("match missing")
}

async fn insert_pair(
    fixtures: &mut FixtureBuilder<'_>,
    tournament_id: Uuid,
    community_id: Uuid,
) -> player_pairs::Model {
    let player1 = fixtures.player(tournament_id, community_id).await;
    let player2 = fixtures.player(tournament_id, community_id).await;
    fixtures
        .player_pair(tournament_id, player1.id, player2.id)
        .await
}

async fn wire_match(
    db: &DatabaseConnection,
    source_match_id: Uuid,
    target_match_id: Uuid,
    slot: &str,
) {
    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(source_match_id),
        next_match_id: Set(Some(target_match_id)),
        next_match_slot: Set(Some(slot.to_string())),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to wire match");
}

async fn set_match_status(db: &DatabaseConnection, match_id: Uuid, status: &str) {
    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(match_id),
        status: Set(status.to_string()),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to update match status");
}

async fn soft_delete_round(db: &DatabaseConnection, round_id: Uuid) {
    round::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(round_id),
        deleted_at: Set(Some(Utc::now().into())),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to soft-delete round");
}

async fn soft_delete_phase(db: &DatabaseConnection, phase_id: Uuid) {
    phase::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(phase_id),
        deleted_at: Set(Some(Utc::now().into())),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to soft-delete phase");
}

async fn seed_pair_a(db: &DatabaseConnection, match_id: Uuid, pair_id: Uuid) {
    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(match_id),
        pair_a_id: Set(Some(pair_id)),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to seed final pair");
}

async fn knockout_fixture(test: &TestDb) -> KnockoutFixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let phase = fixtures.knockout_phase(tournament.id, 0).await;
    let final_round = fixtures.round(phase.id).await;
    let semifinal_round = fixtures.round(phase.id).await;
    let third_place_round = fixtures.round(phase.id).await;
    let final_match = fixtures
        .match_(tournament.id, final_round.id, None, None)
        .await;
    let third_place_match = fixtures
        .match_(tournament.id, third_place_round.id, None, None)
        .await;

    let mut pairs = Vec::new();
    for _ in 0..5 {
        pairs.push(insert_pair(&mut fixtures, tournament.id, community.id).await);
    }

    let semifinal_a = fixtures
        .match_(
            tournament.id,
            semifinal_round.id,
            Some(pairs[0].id),
            Some(pairs[1].id),
        )
        .await;
    let semifinal_b = fixtures
        .match_(
            tournament.id,
            semifinal_round.id,
            Some(pairs[2].id),
            Some(pairs[3].id),
        )
        .await;
    wire_match(&test.db, semifinal_a.id, final_match.id, "pair_a").await;
    wire_match(&test.db, semifinal_b.id, final_match.id, "pair_b").await;

    KnockoutFixture {
        tournament_id: tournament.id,
        token,
        semifinal_a_id: semifinal_a.id,
        semifinal_b_id: semifinal_b.id,
        final_id: final_match.id,
        third_place_id: third_place_match.id,
        pairs,
    }
}

async fn start_match(test: &TestDb, fixture: &KnockoutFixture, match_id: Uuid) {
    let uri = format!(
        "/tournaments/{}/matches/{}/start",
        fixture.tournament_id, match_id
    );
    let (status, body) = call_app(&test.app, Method::POST, &uri, Some(&fixture.token), None).await;
    assert_eq!(StatusCode::OK, status, "match start failed: {body}");
}

async fn complete_match(
    test: &TestDb,
    fixture: &KnockoutFixture,
    match_id: Uuid,
    winner_id: Uuid,
) -> (StatusCode, Value) {
    let uri = format!(
        "/tournaments/{}/matches/{}/complete",
        fixture.tournament_id, match_id
    );
    call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&fixture.token),
        Some(json!({
            "winner_id": winner_id,
            "winner_score": 21,
            "loser_score": 12,
            "shuttles_used": 1
        })),
    )
    .await
}

async fn group_match_fixture(
    test: &TestDb,
    knockout: bool,
) -> (KnockoutFixture, Uuid, Uuid, Uuid, Uuid) {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let phase = if knockout {
        fixtures.knockout_phase(tournament.id, 0).await
    } else {
        fixtures.phase(tournament.id).await
    };
    let round = fixtures.round(phase.id).await;
    let group = fixtures.group(tournament.id).await;
    let winner_pair = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let loser_pair = insert_pair(&mut fixtures, tournament.id, community.id).await;
    fixtures.group_member(group.id, winner_pair.id).await;
    fixtures.group_member(group.id, loser_pair.id).await;
    let match_ = fixtures
        .match_(
            tournament.id,
            round.id,
            Some(winner_pair.id),
            Some(loser_pair.id),
        )
        .await;

    (
        KnockoutFixture {
            tournament_id: tournament.id,
            token,
            semifinal_a_id: match_.id,
            semifinal_b_id: match_.id,
            final_id: match_.id,
            third_place_id: match_.id,
            pairs: vec![winner_pair.clone(), loser_pair.clone()],
        },
        match_.id,
        group.id,
        winner_pair.id,
        loser_pair.id,
    )
}

async fn standing_row(
    db: &DatabaseConnection,
    group_id: Uuid,
    pair_id: Uuid,
) -> Option<group_standing::Model> {
    group_standing::Entity::find()
        .filter(group_standing::Column::GroupId.eq(group_id))
        .filter(group_standing::Column::PairId.eq(pair_id))
        .one(db)
        .await
        .expect("failed to load group standing")
}

#[tokio::test]
async fn concurrent_sibling_completions_fill_both_final_slots_exactly_once() {
    let test = TestDb::new().await;
    let fixture = knockout_fixture(&test).await;
    start_match(&test, &fixture, fixture.semifinal_a_id).await;
    start_match(&test, &fixture, fixture.semifinal_b_id).await;

    let ((status_a, body_a), (status_b, body_b)) = tokio::join!(
        complete_match(&test, &fixture, fixture.semifinal_a_id, fixture.pairs[0].id),
        complete_match(&test, &fixture, fixture.semifinal_b_id, fixture.pairs[2].id),
    );
    assert_eq!(
        StatusCode::OK,
        status_a,
        "first completion failed: {body_a}"
    );
    assert_eq!(
        StatusCode::OK,
        status_b,
        "second completion failed: {body_b}"
    );

    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(Some(fixture.pairs[0].id), final_match.pair_a_id);
    assert_eq!(Some(fixture.pairs[2].id), final_match.pair_b_id);
    assert_eq!("pending", final_match.status);
    let third_place = reload_match(&test.db, fixture.third_place_id).await;
    assert_eq!(Some(fixture.pairs[1].id), third_place.pair_a_id);
    assert_eq!(Some(fixture.pairs[3].id), third_place.pair_b_id);
    assert_eq!("pending", third_place.status);

    test.cleanup().await;
}

#[tokio::test]
async fn duplicate_concurrent_completion_is_applied_exactly_once() {
    let test = TestDb::new().await;
    let fixture = knockout_fixture(&test).await;
    start_match(&test, &fixture, fixture.semifinal_a_id).await;

    let ((first_status, first_body), (second_status, second_body)) = tokio::join!(
        complete_match(&test, &fixture, fixture.semifinal_a_id, fixture.pairs[0].id),
        complete_match(&test, &fixture, fixture.semifinal_a_id, fixture.pairs[0].id),
    );
    let outcomes = [(first_status, first_body), (second_status, second_body)];
    let successes = outcomes
        .iter()
        .filter(|(status, _)| *status == StatusCode::OK)
        .count();
    assert_eq!(1, successes, "duplicate completion outcomes: {outcomes:?}");
    let (_, conflict_body) = outcomes
        .iter()
        .find(|(status, _)| *status != StatusCode::OK)
        .expect("duplicate completion unexpectedly succeeded twice");
    assert!(
        response_error(conflict_body).contains("transition")
            || response_error(conflict_body).contains("complete ongoing"),
        "unexpected duplicate completion error: {conflict_body}"
    );

    let source = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!("completed", source.status);
    assert_eq!(Some(fixture.pairs[0].id), source.winner_id);
    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(Some(fixture.pairs[0].id), final_match.pair_a_id);
    assert_eq!(None, final_match.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn occupied_downstream_slot_rejects_without_partial_source_write() {
    let test = TestDb::new().await;
    let fixture = knockout_fixture(&test).await;
    seed_pair_a(&test.db, fixture.final_id, fixture.pairs[4].id).await;
    start_match(&test, &fixture, fixture.semifinal_a_id).await;

    let (status, body) =
        complete_match(&test, &fixture, fixture.semifinal_a_id, fixture.pairs[0].id).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "occupied slot unexpectedly succeeded: {body}"
    );

    let source = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!("ongoing", source.status);
    assert_eq!(None, source.winner_id);
    assert_eq!(None, source.winner_score);
    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(Some(fixture.pairs[4].id), final_match.pair_a_id);
    assert_eq!(None, final_match.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn occupied_third_place_slot_rolls_back_completion_and_winner_advancement() {
    let test = TestDb::new().await;
    let fixture = knockout_fixture(&test).await;
    seed_pair_a(&test.db, fixture.third_place_id, fixture.pairs[4].id).await;
    start_match(&test, &fixture, fixture.semifinal_a_id).await;

    let (status, body) =
        complete_match(&test, &fixture, fixture.semifinal_a_id, fixture.pairs[0].id).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "occupied third-place slot unexpectedly succeeded: {body}"
    );

    let source = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!("ongoing", source.status);
    assert_eq!(None, source.winner_id);
    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(None, final_match.pair_a_id);
    assert_eq!(None, final_match.pair_b_id);
    let third_place = reload_match(&test.db, fixture.third_place_id).await;
    assert_eq!(Some(fixture.pairs[4].id), third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn nonpending_downstream_match_rejects_without_partial_source_write() {
    let test = TestDb::new().await;
    let fixture = knockout_fixture(&test).await;
    set_match_status(&test.db, fixture.final_id, "ongoing").await;
    start_match(&test, &fixture, fixture.semifinal_a_id).await;

    let (status, body) =
        complete_match(&test, &fixture, fixture.semifinal_a_id, fixture.pairs[0].id).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "non-pending downstream unexpectedly succeeded: {body}"
    );

    let source = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!("ongoing", source.status);
    assert_eq!(None, source.winner_id);
    assert_eq!(None, source.completed_at);
    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(None, final_match.pair_a_id);
    assert_eq!("ongoing", final_match.status);

    test.cleanup().await;
}

#[tokio::test]
async fn created_downstream_match_rejects_without_partial_source_write() {
    let test = TestDb::new().await;
    let fixture = knockout_fixture(&test).await;
    set_match_status(&test.db, fixture.final_id, "created").await;
    start_match(&test, &fixture, fixture.semifinal_a_id).await;

    let (status, body) =
        complete_match(&test, &fixture, fixture.semifinal_a_id, fixture.pairs[0].id).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "created downstream unexpectedly succeeded: {body}"
    );

    let source = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!("ongoing", source.status);
    assert_eq!(None, source.winner_id);
    assert_eq!(None, source.completed_at);
    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(None, final_match.pair_a_id);
    assert_eq!("created", final_match.status);

    test.cleanup().await;
}

#[tokio::test]
async fn group_phase_completion_updates_standings_atomically() {
    let test = TestDb::new().await;
    let (fixture, match_id, group_id, winner_pair_id, loser_pair_id) =
        group_match_fixture(&test, false).await;
    start_match(&test, &fixture, match_id).await;
    let (status, body) = complete_match(&test, &fixture, match_id, winner_pair_id).await;
    assert_eq!(StatusCode::OK, status, "group completion failed: {body}");

    let winner = standing_row(&test.db, group_id, winner_pair_id)
        .await
        .expect("winner standing missing");
    let loser = standing_row(&test.db, group_id, loser_pair_id)
        .await
        .expect("loser standing missing");
    assert_eq!(
        (1, 1, 0, 21, 12, 9),
        (
            winner.matches_played,
            winner.wins,
            winner.losses,
            winner.pf,
            winner.pa,
            winner.pd
        )
    );
    assert_eq!(
        (1, 0, 1, 12, 21, -9),
        (
            loser.matches_played,
            loser.wins,
            loser.losses,
            loser.pf,
            loser.pa,
            loser.pd
        )
    );
    assert_eq!(Some(1), winner.position);
    assert_eq!(Some(2), loser.position);

    test.cleanup().await;
}

#[tokio::test]
async fn completion_in_soft_deleted_round_succeeds_without_standings() {
    let test = TestDb::new().await;
    let (fixture, match_id, group_id, winner_pair_id, loser_pair_id) =
        group_match_fixture(&test, false).await;
    start_match(&test, &fixture, match_id).await;
    let round_id = reload_match(&test.db, match_id).await.round_id;
    soft_delete_round(&test.db, round_id).await;

    let (status, body) = complete_match(&test, &fixture, match_id, winner_pair_id).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "completion in a soft-deleted round failed: {body}"
    );

    let source = reload_match(&test.db, match_id).await;
    assert_eq!("completed", source.status);
    assert!(
        standing_row(&test.db, group_id, winner_pair_id)
            .await
            .is_none(),
        "soft-deleted round completion created a winner standing"
    );
    assert!(
        standing_row(&test.db, group_id, loser_pair_id)
            .await
            .is_none(),
        "soft-deleted round completion created a loser standing"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn walkover_in_soft_deleted_phase_succeeds_without_standings() {
    let test = TestDb::new().await;
    let (fixture, match_id, group_id, winner_pair_id, loser_pair_id) =
        group_match_fixture(&test, false).await;
    let round_id = reload_match(&test.db, match_id).await.round_id;
    let round_model = round::Entity::find_by_id(round_id)
        .one(&test.db)
        .await
        .expect("failed to load round")
        .expect("round missing");
    soft_delete_phase(&test.db, round_model.phase_id).await;

    let uri = format!(
        "/tournaments/{}/matches/{}/walkover",
        fixture.tournament_id, match_id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&fixture.token),
        Some(json!({
            "winner_id": winner_pair_id,
            "walkover_reason": "Opponent did not appear"
        })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "walkover in a soft-deleted phase failed: {body}"
    );

    let source = reload_match(&test.db, match_id).await;
    assert_eq!("walkover", source.status);
    assert!(
        standing_row(&test.db, group_id, winner_pair_id)
            .await
            .is_none(),
        "soft-deleted phase walkover created a winner standing"
    );
    assert!(
        standing_row(&test.db, group_id, loser_pair_id)
            .await
            .is_none(),
        "soft-deleted phase walkover created a loser standing"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn group_phase_walkover_updates_standings_atomically() {
    let test = TestDb::new().await;
    let (fixture, match_id, group_id, winner_pair_id, loser_pair_id) =
        group_match_fixture(&test, false).await;
    let uri = format!(
        "/tournaments/{}/matches/{}/walkover",
        fixture.tournament_id, match_id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&fixture.token),
        Some(json!({
            "winner_id": winner_pair_id,
            "walkover_reason": "Opponent did not appear"
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "group walkover failed: {body}");

    let winner = standing_row(&test.db, group_id, winner_pair_id)
        .await
        .expect("winner standing missing");
    let loser = standing_row(&test.db, group_id, loser_pair_id)
        .await
        .expect("loser standing missing");
    assert_eq!(
        (1, 1, 21, 0),
        (winner.matches_played, winner.wins, winner.pf, winner.pa)
    );
    assert_eq!(
        (1, 1, 0, 21),
        (loser.matches_played, loser.losses, loser.pf, loser.pa)
    );

    test.cleanup().await;
}

#[tokio::test]
async fn duplicate_group_completion_updates_standings_exactly_once() {
    let test = TestDb::new().await;
    let (fixture, match_id, group_id, winner_pair_id, loser_pair_id) =
        group_match_fixture(&test, false).await;
    start_match(&test, &fixture, match_id).await;

    let ((first_status, first_body), (second_status, second_body)) = tokio::join!(
        complete_match(&test, &fixture, match_id, winner_pair_id),
        complete_match(&test, &fixture, match_id, winner_pair_id),
    );
    let outcomes = [(first_status, first_body), (second_status, second_body)];
    let successes = outcomes
        .iter()
        .filter(|(status, _)| *status == StatusCode::OK)
        .count();
    assert_eq!(
        1, successes,
        "duplicate group completion outcomes: {outcomes:?}"
    );

    let winner = standing_row(&test.db, group_id, winner_pair_id)
        .await
        .expect("winner standing missing");
    let loser = standing_row(&test.db, group_id, loser_pair_id)
        .await
        .expect("loser standing missing");
    assert_eq!(1, winner.matches_played);
    assert_eq!(1, winner.wins);
    assert_eq!(1, loser.matches_played);
    assert_eq!(1, loser.losses);

    test.cleanup().await;
}

#[tokio::test]
async fn knockout_phase_completion_does_not_update_group_standings() {
    let test = TestDb::new().await;
    let (fixture, match_id, group_id, winner_pair_id, loser_pair_id) =
        group_match_fixture(&test, true).await;
    start_match(&test, &fixture, match_id).await;
    let (status, body) = complete_match(&test, &fixture, match_id, winner_pair_id).await;
    assert_eq!(StatusCode::OK, status, "knockout completion failed: {body}");

    assert!(
        standing_row(&test.db, group_id, winner_pair_id)
            .await
            .is_none(),
        "knockout completion created a winner standing"
    );
    assert!(
        standing_row(&test.db, group_id, loser_pair_id)
            .await
            .is_none(),
        "knockout completion created a loser standing"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn standings_integrity_error_propagates_and_rolls_back_group_completion() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let other_tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let mismatched_group = fixtures.group(other_tournament.id).await;
    let winner_pair = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let loser_pair = insert_pair(&mut fixtures, tournament.id, community.id).await;
    fixtures
        .group_member(mismatched_group.id, winner_pair.id)
        .await;
    fixtures
        .group_member(mismatched_group.id, loser_pair.id)
        .await;
    let match_ = fixtures
        .match_(
            tournament.id,
            round.id,
            Some(winner_pair.id),
            Some(loser_pair.id),
        )
        .await;
    let fixture = KnockoutFixture {
        tournament_id: tournament.id,
        token,
        semifinal_a_id: match_.id,
        semifinal_b_id: match_.id,
        final_id: match_.id,
        third_place_id: match_.id,
        pairs: vec![winner_pair.clone(), loser_pair],
    };
    start_match(&test, &fixture, match_.id).await;

    let (status, body) = complete_match(&test, &fixture, match_.id, winner_pair.id).await;
    assert_eq!(StatusCode::BAD_REQUEST, status);
    assert!(
        response_error(&body).contains("do not belong"),
        "unexpected standings integrity error: {body}"
    );
    let source = reload_match(&test.db, match_.id).await;
    assert_eq!("ongoing", source.status);
    assert_eq!(None, source.winner_id);
    assert!(
        standing_row(&test.db, mismatched_group.id, winner_pair.id)
            .await
            .is_none(),
        "failed completion left a partial standing row"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn walkover_from_pending_advances_winner_atomically() {
    let test = TestDb::new().await;
    let fixture = knockout_fixture(&test).await;
    let uri = format!(
        "/tournaments/{}/matches/{}/walkover",
        fixture.tournament_id, fixture.semifinal_a_id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&fixture.token),
        Some(json!({
            "winner_id": fixture.pairs[0].id,
            "walkover_reason": "Opponent did not appear"
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "walkover failed: {body}");

    let source = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!("walkover", source.status);
    assert_eq!(Some(fixture.pairs[0].id), source.winner_id);
    assert_eq!(Some(0), source.shuttles_used);
    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(Some(fixture.pairs[0].id), final_match.pair_a_id);
    assert_eq!(None, final_match.pair_b_id);

    test.cleanup().await;
}
