mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    player_pairs, players, r#match as match_entity,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, EntityTrait, Set};
use serde_json::{json, Value};
use uuid::Uuid;

struct DenormalizedFixture {
    tournament_id: Uuid,
    round_id: Uuid,
    community_id: Uuid,
    token: String,
    pair_a: player_pairs::Model,
    pair_b: player_pairs::Model,
    replacement: player_pairs::Model,
    composition_player1_id: Uuid,
    composition_player2_id: Uuid,
    empty_match_id: Uuid,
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

async fn denormalized_fixture(test: &TestDb) -> DenormalizedFixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let pair_a = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let pair_b = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let replacement = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let composition_player1 = fixtures.player(tournament.id, community.id).await;
    let composition_player2 = fixtures.player(tournament.id, community.id).await;
    let empty_match = fixtures.match_(tournament.id, round.id, None, None).await;

    DenormalizedFixture {
        tournament_id: tournament.id,
        round_id: round.id,
        community_id: community.id,
        token,
        pair_a,
        pair_b,
        replacement,
        composition_player1_id: composition_player1.id,
        composition_player2_id: composition_player2.id,
        empty_match_id: empty_match.id,
    }
}

fn response_uuid(body: &Value, key: &str) -> Option<Uuid> {
    body["data"][key]
        .as_str()
        .map(|value| Uuid::parse_str(value).expect("response UUID should be valid"))
}

fn assert_pair_snapshot(body: &Value, slot: &str, pair: &player_pairs::Model, community_id: Uuid) {
    let player1_key = format!("player_{slot}_id");
    let player2_key = format!("player_{slot}2_id");
    let community_key = format!("community_{slot}_id");
    assert_eq!(
        Some(pair.player1_id),
        response_uuid(body, &player1_key),
        "stale or missing {player1_key}: {body}"
    );
    assert_eq!(
        Some(pair.player2_id),
        response_uuid(body, &player2_key),
        "stale or missing {player2_key}: {body}"
    );
    assert_eq!(
        Some(community_id),
        response_uuid(body, &community_key),
        "stale or missing {community_key}: {body}"
    );
}

fn assert_empty_slot_snapshot(body: &Value, slot: &str) {
    for key in [
        format!("player_{slot}_id"),
        format!("player_{slot}2_id"),
        format!("community_{slot}_id"),
    ] {
        assert!(
            body["data"][&key].is_null(),
            "expected {key} to be null: {body}"
        );
    }
}

fn assert_model_pair_snapshot(
    match_model: &match_entity::Model,
    slot: &str,
    pair: &player_pairs::Model,
    community_id: Uuid,
) {
    let (player1_id, player2_id, snapshot_community_id) = match slot {
        "a" => (
            match_model.player_a_id,
            match_model.player_a2_id,
            match_model.community_a_id,
        ),
        "b" => (
            match_model.player_b_id,
            match_model.player_b2_id,
            match_model.community_b_id,
        ),
        _ => panic!("unknown match slot {slot}"),
    };
    assert_eq!(Some(pair.player1_id), player1_id);
    assert_eq!(Some(pair.player2_id), player2_id);
    assert_eq!(Some(community_id), snapshot_community_id);
}

fn seed_uri(fixture: &DenormalizedFixture) -> String {
    format!(
        "/tournaments/{}/matches/{}/seed",
        fixture.tournament_id, fixture.empty_match_id
    )
}

async fn seed_pair(test: &TestDb, fixture: &DenormalizedFixture, body: Value) -> Value {
    let (status, response) = call_app(
        &test.app,
        Method::POST,
        &seed_uri(fixture),
        Some(&fixture.token),
        Some(body),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "match seed failed: {response}");
    response
}

#[tokio::test]
async fn create_response_includes_assignment_snapshots() {
    let test = TestDb::new().await;
    let fixture = denormalized_fixture(&test).await;
    let uri = format!("/tournaments/{}/matches", fixture.tournament_id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&fixture.token),
        Some(json!({
            "round_id": fixture.round_id,
            "pair_a_id": fixture.pair_a.id,
            "pair_b_id": fixture.pair_b.id
        })),
    )
    .await;

    assert_eq!(StatusCode::OK, status, "match create failed: {body}");
    assert_pair_snapshot(&body, "a", &fixture.pair_a, fixture.community_id);
    assert_pair_snapshot(&body, "b", &fixture.pair_b, fixture.community_id);

    test.cleanup().await;
}

#[tokio::test]
async fn seed_and_reseed_responses_include_assignment_snapshots() {
    let test = TestDb::new().await;
    let fixture = denormalized_fixture(&test).await;

    let response = seed_pair(&test, &fixture, json!({"pair_a_id": fixture.pair_a.id})).await;
    assert_pair_snapshot(&response, "a", &fixture.pair_a, fixture.community_id);
    assert_empty_slot_snapshot(&response, "b");

    let response = seed_pair(
        &test,
        &fixture,
        json!({"pair_a_id": fixture.replacement.id}),
    )
    .await;
    assert_pair_snapshot(&response, "a", &fixture.replacement, fixture.community_id);
    assert_empty_slot_snapshot(&response, "b");

    let response = seed_pair(&test, &fixture, json!({"pair_b_id": fixture.pair_b.id})).await;
    assert_pair_snapshot(&response, "a", &fixture.replacement, fixture.community_id);
    assert_pair_snapshot(&response, "b", &fixture.pair_b, fixture.community_id);

    test.cleanup().await;
}

#[tokio::test]
async fn concurrent_seed_writes_converge_snapshots_to_final_slots() {
    let test = TestDb::new().await;
    let fixture = denormalized_fixture(&test).await;
    let uri = seed_uri(&fixture);

    let seed_a = call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&fixture.token),
        Some(json!({"pair_a_id": fixture.pair_a.id})),
    );
    let seed_b = call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&fixture.token),
        Some(json!({"pair_b_id": fixture.pair_b.id})),
    );
    let ((status_a, response_a), (status_b, response_b)) = tokio::join!(seed_a, seed_b);

    assert_eq!(StatusCode::OK, status_a, "pair_a seed failed: {response_a}");
    assert_eq!(StatusCode::OK, status_b, "pair_b seed failed: {response_b}");

    let persisted = match_entity::Entity::find_by_id(fixture.empty_match_id)
        .one(&test.db)
        .await
        .expect("failed to reload concurrently seeded match")
        .expect("concurrently seeded match missing");
    assert_eq!(Some(fixture.pair_a.id), persisted.pair_a_id);
    assert_eq!(Some(fixture.pair_b.id), persisted.pair_b_id);
    assert_model_pair_snapshot(&persisted, "a", &fixture.pair_a, fixture.community_id);
    assert_model_pair_snapshot(&persisted, "b", &fixture.pair_b, fixture.community_id);

    test.cleanup().await;
}

#[tokio::test]
async fn unseed_response_clears_only_the_removed_assignment_snapshot() {
    let test = TestDb::new().await;
    let fixture = denormalized_fixture(&test).await;
    seed_pair(
        &test,
        &fixture,
        json!({
            "pair_a_id": fixture.pair_a.id,
            "pair_b_id": fixture.pair_b.id
        }),
    )
    .await;

    let uri = format!(
        "/tournaments/{}/matches/{}/seed/a",
        fixture.tournament_id, fixture.empty_match_id
    );
    let (status, body) =
        call_app(&test.app, Method::DELETE, &uri, Some(&fixture.token), None).await;

    assert_eq!(StatusCode::OK, status, "match unseed failed: {body}");
    assert_empty_slot_snapshot(&body, "a");
    assert_pair_snapshot(&body, "b", &fixture.pair_b, fixture.community_id);

    let persisted = match_entity::Entity::find_by_id(fixture.empty_match_id)
        .one(&test.db)
        .await
        .expect("failed to reload unseeded match")
        .expect("unseeded match missing");
    assert_eq!(None, persisted.player_a_id);
    assert_eq!(None, persisted.player_a2_id);
    assert_eq!(None, persisted.community_a_id);
    assert_eq!(Some(fixture.pair_b.player1_id), persisted.player_b_id);
    assert_eq!(Some(fixture.pair_b.player2_id), persisted.player_b2_id);
    assert_eq!(Some(fixture.community_id), persisted.community_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn assignment_snapshots_survive_later_pair_and_player_soft_deletes() {
    let test = TestDb::new().await;
    let fixture = denormalized_fixture(&test).await;
    seed_pair(
        &test,
        &fixture,
        json!({
            "pair_a_id": fixture.pair_a.id,
            "pair_b_id": fixture.pair_b.id
        }),
    )
    .await;

    let now = Utc::now().into();
    player_pairs::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(fixture.pair_a.id),
        deleted_at: Set(Some(now)),
        updated_at: Set(now),
        ..Default::default()
    }
    .update(&test.db)
    .await
    .expect("failed to soft-delete pair");
    players::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(fixture.pair_a.player1_id),
        deleted_at: Set(Some(now)),
        updated_at: Set(now),
        ..Default::default()
    }
    .update(&test.db)
    .await
    .expect("failed to soft-delete player");

    let response = seed_pair(
        &test,
        &fixture,
        json!({"pair_b_id": fixture.replacement.id}),
    )
    .await;
    assert_pair_snapshot(&response, "a", &fixture.pair_a, fixture.community_id);
    assert_pair_snapshot(&response, "b", &fixture.replacement, fixture.community_id);

    let persisted = match_entity::Entity::find_by_id(fixture.empty_match_id)
        .one(&test.db)
        .await
        .expect("failed to reload reseeded match")
        .expect("reseeded match missing");
    assert_eq!(Some(fixture.pair_a.player1_id), persisted.player_a_id);
    assert_eq!(Some(fixture.pair_a.player2_id), persisted.player_a2_id);
    assert_eq!(Some(fixture.community_id), persisted.community_a_id);

    test.cleanup().await;
}

#[tokio::test]
async fn pair_composition_changes_do_not_rewrite_snapshots_without_a_participant_write() {
    let test = TestDb::new().await;
    let fixture = denormalized_fixture(&test).await;
    seed_pair(
        &test,
        &fixture,
        json!({
            "pair_a_id": fixture.pair_a.id,
            "pair_b_id": fixture.pair_b.id
        }),
    )
    .await;

    let mut composition_ids = [
        fixture.composition_player1_id,
        fixture.composition_player2_id,
    ];
    composition_ids.sort();
    player_pairs::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(fixture.pair_a.id),
        player1_id: Set(composition_ids[0]),
        player2_id: Set(composition_ids[1]),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(&test.db)
    .await
    .expect("failed to change pair composition");

    let persisted = match_entity::Entity::find_by_id(fixture.empty_match_id)
        .one(&test.db)
        .await
        .expect("failed to reload match after pair edit")
        .expect("match missing after pair edit");
    assert_eq!(Some(fixture.pair_a.player1_id), persisted.player_a_id);
    assert_eq!(Some(fixture.pair_a.player2_id), persisted.player_a2_id);

    let response = seed_pair(
        &test,
        &fixture,
        json!({"pair_b_id": fixture.replacement.id}),
    )
    .await;
    assert_eq!(
        Some(composition_ids[0]),
        response_uuid(&response, "player_a_id"),
        "participant write did not refresh the row-local snapshot: {response}"
    );
    assert_eq!(
        Some(composition_ids[1]),
        response_uuid(&response, "player_a2_id"),
        "participant write did not refresh the row-local snapshot: {response}"
    );

    test.cleanup().await;
}
