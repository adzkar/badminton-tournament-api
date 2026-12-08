mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    player_pairs, players, r#match as match_entity, round,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, DbBackend, EntityTrait, Set, Statement,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone)]
struct GeneratedMatch {
    id: Uuid,
    next_match_slot: Option<String>,
}

struct BracketFixture {
    tournament_id: Uuid,
    phase_id: Uuid,
    token: String,
    pairs: Vec<player_pairs::Model>,
    matches_by_round: HashMap<String, Vec<GeneratedMatch>>,
    third_place_round_id: Uuid,
    third_place_match_id: Uuid,
}

impl BracketFixture {
    fn matches(&self, round_name: &str) -> &[GeneratedMatch] {
        self.matches_by_round
            .get(round_name)
            .unwrap_or_else(|| panic!("generated bracket missing {round_name} round"))
    }

    fn single_match(&self, round_name: &str) -> Uuid {
        let matches = self.matches(round_name);
        assert_eq!(1, matches.len(), "{round_name} must contain one match");
        matches[0].id
    }

    fn semifinal_by_slot(&self, slot: &str) -> Uuid {
        self.matches("Semifinal")
            .iter()
            .find(|match_| match_.next_match_slot.as_deref() == Some(slot))
            .unwrap_or_else(|| panic!("semifinal feeding {slot} missing"))
            .id
    }
}

async fn add_pair(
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

fn json_uuid(value: &Value) -> Uuid {
    Uuid::parse_str(value.as_str().expect("expected UUID string"))
        .expect("expected valid UUID string")
}

fn parse_generated_matches(body: &Value) -> HashMap<String, Vec<GeneratedMatch>> {
    body["rounds"]
        .as_array()
        .expect("generated rounds must be an array")
        .iter()
        .map(|round| {
            let name = round["name"]
                .as_str()
                .expect("round name must be a string")
                .to_string();
            let matches = round["matches"]
                .as_array()
                .expect("round matches must be an array")
                .iter()
                .map(|match_| GeneratedMatch {
                    id: json_uuid(&match_["id"]),
                    next_match_slot: match_["next_match_slot"].as_str().map(str::to_string),
                })
                .collect();
            (name, matches)
        })
        .collect()
}

async fn setup_generated_bracket(
    test: &TestDb,
    rounds: Value,
    pair_count: usize,
    include_third_place_match: bool,
) -> BracketFixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let knockout_phase = fixtures.knockout_phase(fixture.tournament.id, 0).await;
    let admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);

    let mut pairs = vec![fixture.pair];
    while pairs.len() < pair_count {
        pairs.push(add_pair(&mut fixtures, fixture.tournament.id, fixture.community.id).await);
    }

    let bracket_uri = format!("/tournaments/{}/brackets/generate", fixture.tournament.id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &bracket_uri,
        Some(&token),
        Some(json!({
            "phase_id": knockout_phase.id,
            "rounds": rounds,
            "second_place_slots": 0,
            "include_third_place_match": include_third_place_match
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "bracket generation failed: {body}");

    let matches_by_round = parse_generated_matches(&body);
    let (third_place_round_id, third_place_match_id) = if include_third_place_match {
        let third_place_round = body["rounds"]
            .as_array()
            .expect("generated rounds must be an array")
            .iter()
            .find(|round| round["name"] == "3rd Place")
            .expect("generated bracket missing 3rd Place round");
        (
            json_uuid(&third_place_round["id"]),
            json_uuid(&third_place_round["matches"][0]["id"]),
        )
    } else {
        (Uuid::nil(), Uuid::nil())
    };

    BracketFixture {
        tournament_id: fixture.tournament.id,
        phase_id: knockout_phase.id,
        token,
        pairs,
        matches_by_round,
        third_place_round_id,
        third_place_match_id,
    }
}

async fn setup_semifinal_bracket(test: &TestDb) -> BracketFixture {
    setup_generated_bracket(
        test,
        json!([
            {"name": "Semifinal", "sequence": 1, "match_count": 2, "points_to_win": 21},
            {"name": "Final", "sequence": 2, "match_count": 1, "points_to_win": 21}
        ]),
        4,
        true,
    )
    .await
}

async fn seed_match(
    test: &TestDb,
    bracket: &BracketFixture,
    match_id: Uuid,
    pair_a_id: Uuid,
    pair_b_id: Uuid,
) {
    let uri = format!(
        "/tournaments/{}/matches/{}/seed",
        bracket.tournament_id, match_id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&bracket.token),
        Some(json!({
            "pair_a_id": pair_a_id,
            "pair_b_id": pair_b_id
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "match seeding failed: {body}");
}

async fn start_match(test: &TestDb, bracket: &BracketFixture, match_id: Uuid) {
    let uri = format!(
        "/tournaments/{}/matches/{}/start",
        bracket.tournament_id, match_id
    );
    let (status, body) = call_app(&test.app, Method::POST, &uri, Some(&bracket.token), None).await;
    assert_eq!(StatusCode::OK, status, "match start failed: {body}");
}

async fn complete_match(
    test: &TestDb,
    bracket: &BracketFixture,
    match_id: Uuid,
    winner_id: Uuid,
) -> (StatusCode, Value) {
    let uri = format!(
        "/tournaments/{}/matches/{}/complete",
        bracket.tournament_id, match_id
    );
    call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&bracket.token),
        Some(json!({
            "winner_id": winner_id,
            "winner_score": 21,
            "loser_score": 18,
            "shuttles_used": null
        })),
    )
    .await
}

async fn complete_match_success(
    test: &TestDb,
    bracket: &BracketFixture,
    match_id: Uuid,
    winner_id: Uuid,
) {
    let (status, body) = complete_match(test, bracket, match_id, winner_id).await;
    assert_eq!(StatusCode::OK, status, "match completion failed: {body}");
}

async fn walkover_match(
    test: &TestDb,
    bracket: &BracketFixture,
    match_id: Uuid,
    winner_id: Uuid,
) -> (StatusCode, Value) {
    let uri = format!(
        "/tournaments/{}/matches/{}/walkover",
        bracket.tournament_id, match_id
    );
    call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&bracket.token),
        Some(json!({
            "winner_id": winner_id,
            "walkover_reason": "Opponent did not appear"
        })),
    )
    .await
}

async fn walkover_match_success(
    test: &TestDb,
    bracket: &BracketFixture,
    match_id: Uuid,
    winner_id: Uuid,
) {
    let (status, body) = walkover_match(test, bracket, match_id, winner_id).await;
    assert_eq!(StatusCode::OK, status, "match walkover failed: {body}");
}

async fn seed_start_and_complete(
    test: &TestDb,
    bracket: &BracketFixture,
    match_id: Uuid,
    pair_a_id: Uuid,
    pair_b_id: Uuid,
    winner_id: Uuid,
) {
    seed_match(test, bracket, match_id, pair_a_id, pair_b_id).await;
    start_match(test, bracket, match_id).await;
    complete_match_success(test, bracket, match_id, winner_id).await;
}

async fn reset_match_success(test: &TestDb, bracket: &BracketFixture, match_id: Uuid) {
    let uri = format!(
        "/tournaments/{}/matches/{}/reset",
        bracket.tournament_id, match_id
    );
    let (status, body) = call_app(&test.app, Method::POST, &uri, Some(&bracket.token), None).await;
    assert_eq!(StatusCode::OK, status, "match reset failed: {body}");
}

async fn correct_match(
    test: &TestDb,
    bracket: &BracketFixture,
    match_id: Uuid,
    winner_id: Uuid,
) -> (StatusCode, Value) {
    let uri = format!(
        "/tournaments/{}/matches/{}/correct-score",
        bracket.tournament_id, match_id
    );
    call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&bracket.token),
        Some(json!({
            "winner_id": winner_id,
            "winner_score": 21,
            "loser_score": 19,
            "shuttles_used": null
        })),
    )
    .await
}

async fn reload_match(db: &DatabaseConnection, id: Uuid) -> match_entity::Model {
    match_entity::Entity::find_by_id(id)
        .one(db)
        .await
        .expect("failed to reload match")
        .expect("match missing")
}

async fn assert_assignment_snapshot(
    db: &DatabaseConnection,
    match_model: &match_entity::Model,
    pair: &player_pairs::Model,
    slot: &str,
) {
    let player1 = players::Entity::find_by_id(pair.player1_id)
        .one(db)
        .await
        .expect("failed to reload pair player")
        .expect("pair player missing");
    let (player1_id, player2_id, community_id) = match slot {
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
    assert_eq!(Some(pair.player1_id), player1_id, "stale player1 snapshot");
    assert_eq!(Some(pair.player2_id), player2_id, "stale player2 snapshot");
    assert_eq!(
        Some(player1.community_id),
        community_id,
        "stale community snapshot"
    );
}

fn assert_empty_assignment_snapshot(match_model: &match_entity::Model, slot: &str) {
    let (player1_id, player2_id, community_id) = match slot {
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
    assert_eq!(None, player1_id, "player1 snapshot was not cleared");
    assert_eq!(None, player2_id, "player2 snapshot was not cleared");
    assert_eq!(None, community_id, "community snapshot was not cleared");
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

async fn overwrite_pair_a_slot(db: &DatabaseConnection, match_id: Uuid, pair_id: Uuid) {
    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(match_id),
        pair_a_id: Set(Some(pair_id)),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to overwrite pair_a slot");
}

async fn soft_delete_round(db: &DatabaseConnection, round_id: Uuid) {
    round::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(round_id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to soft-delete round");
}

async fn insert_extra_terminal_candidate(test: &TestDb, bracket: &BracketFixture) -> Uuid {
    let extra_round = round::ActiveModel {
        id: Set(Uuid::new_v4()),
        phase_id: Set(bracket.phase_id),
        name: Set("Extra terminal".to_string()),
        sequence: Set(99),
        deleted_at: Set(None),
        created_at: Set(Utc::now().into()),
        updated_at: Set(Utc::now().into()),
    }
    .insert(&test.db)
    .await
    .expect("failed to insert extra terminal round");
    let mut fixtures = FixtureBuilder::new(&test.db);
    fixtures
        .match_(bracket.tournament_id, extra_round.id, None, None)
        .await;
    extra_round.id
}

async fn correct_into_duplicate_topology_failure(
    test: &TestDb,
    bracket: &BracketFixture,
) -> (Uuid, Uuid) {
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    seed_start_and_complete(
        test,
        bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;
    let extra_round_id = insert_extra_terminal_candidate(test, bracket).await;

    let (status, body) = correct_match(test, bracket, semifinal_a, bracket.pairs[1].id).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "ambiguous third-place topology did not fail loudly: {body}"
    );
    (semifinal_a, extra_round_id)
}

#[tokio::test]
async fn semifinal_losers_use_deterministic_slots_regardless_of_completion_order() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    let semifinal_b = bracket.semifinal_by_slot("pair_b");

    // Complete the pair_b-feeding semifinal first. First-empty-slot routing would
    // incorrectly put its loser into pair_a even though that slot belongs to the other semifinal.
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_b,
        bracket.pairs[2].id,
        bracket.pairs[3].id,
        bracket.pairs[2].id,
    )
    .await;
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[3].id), third_place.pair_b_id);
    assert_assignment_snapshot(&test.db, &third_place, &bracket.pairs[1], "a").await;
    assert_assignment_snapshot(&test.db, &third_place, &bracket.pairs[3], "b").await;

    let final_match = reload_match(&test.db, bracket.single_match("Final")).await;
    assert_eq!(Some(bracket.pairs[0].id), final_match.pair_a_id);
    assert_eq!(Some(bracket.pairs[2].id), final_match.pair_b_id);
    assert_assignment_snapshot(&test.db, &final_match, &bracket.pairs[0], "a").await;
    assert_assignment_snapshot(&test.db, &final_match, &bracket.pairs[2], "b").await;

    test.cleanup().await;
}

#[tokio::test]
async fn legacy_created_third_place_shell_is_populated_and_activated_by_routing() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    set_match_status(&test.db, bracket.third_place_match_id, "created").await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    let semifinal_b = bracket.semifinal_by_slot("pair_b");

    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!("created", third_place.status);
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_b,
        bracket.pairs[2].id,
        bracket.pairs[3].id,
        bracket.pairs[2].id,
    )
    .await;
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!("pending", third_place.status);
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[3].id), third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn concurrent_semifinal_completions_activate_legacy_created_shell() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    set_match_status(&test.db, bracket.third_place_match_id, "created").await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    let semifinal_b = bracket.semifinal_by_slot("pair_b");
    seed_match(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
    )
    .await;
    seed_match(
        &test,
        &bracket,
        semifinal_b,
        bracket.pairs[2].id,
        bracket.pairs[3].id,
    )
    .await;
    start_match(&test, &bracket, semifinal_a).await;
    start_match(&test, &bracket, semifinal_b).await;

    let ((status_a, body_a), (status_b, body_b)) = tokio::join!(
        complete_match(&test, &bracket, semifinal_a, bracket.pairs[0].id),
        complete_match(&test, &bracket, semifinal_b, bracket.pairs[2].id),
    );
    assert_eq!(
        StatusCode::OK,
        status_a,
        "first concurrent completion failed: {body_a}"
    );
    assert_eq!(
        StatusCode::OK,
        status_b,
        "second concurrent completion failed: {body_b}"
    );

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!("pending", third_place.status);
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[3].id), third_place.pair_b_id);
    start_match(&test, &bracket, bracket.third_place_match_id).await;

    test.cleanup().await;
}

#[tokio::test]
async fn legacy_created_shell_with_both_slots_is_activated_when_loser_is_already_routed() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    set_match_status(&test.db, bracket.third_place_match_id, "created").await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    let semifinal_b = bracket.semifinal_by_slot("pair_b");
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;

    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(bracket.third_place_match_id),
        pair_b_id: Set(Some(bracket.pairs[3].id)),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(&test.db)
    .await
    .expect("failed to emulate an unactivated sibling-slot write");
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!("created", third_place.status);
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[3].id), third_place.pair_b_id);

    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_b,
        bracket.pairs[2].id,
        bracket.pairs[3].id,
        bracket.pairs[2].id,
    )
    .await;

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!("pending", third_place.status);
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[3].id), third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn reset_unroutes_a_loser_from_a_legacy_created_third_place_shell() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    set_match_status(&test.db, bracket.third_place_match_id, "created").await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");

    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!("created", third_place.status);
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);

    reset_match_success(&test, &bracket, semifinal_a).await;
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!("created", third_place.status);
    assert_eq!(None, third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn progressed_third_place_match_rolls_back_completion_without_overwriting_it() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    set_match_status(&test.db, bracket.third_place_match_id, "ongoing").await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    seed_match(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
    )
    .await;
    start_match(&test, &bracket, semifinal_a).await;

    let (status, body) = complete_match(&test, &bracket, semifinal_a, bracket.pairs[0].id).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "progressed third-place match did not conflict: {body}"
    );
    let message = body["message"].as_str().expect("message must be a string");
    assert!(
        message.contains("status=ongoing"),
        "conflict missing progressed-status diagnostics: {message}"
    );

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!("ongoing", third_place.status);
    assert_eq!(None, third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);
    let source = reload_match(&test.db, semifinal_a).await;
    assert_eq!("ongoing", source.status);
    assert_eq!(None, source.winner_id);
    assert_eq!(None, source.loser_id);
    let final_match = reload_match(&test.db, bracket.single_match("Final")).await;
    assert_eq!(None, final_match.pair_a_id);
    assert_eq!(None, final_match.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn walkover_semifinal_loser_uses_the_deterministic_slot() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    seed_match(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
    )
    .await;
    walkover_match_success(&test, &bracket, semifinal_a, bracket.pairs[0].id).await;

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn quarterfinal_and_final_losers_never_route_to_third_place() {
    let test = TestDb::new().await;
    let bracket = setup_generated_bracket(
        &test,
        json!([
            {"name": "Quarterfinal", "sequence": 1, "match_count": 4, "points_to_win": 21},
            {"name": "Semifinal", "sequence": 2, "match_count": 2, "points_to_win": 21},
            {"name": "Final", "sequence": 3, "match_count": 1, "points_to_win": 21}
        ]),
        8,
        true,
    )
    .await;

    let quarterfinals = bracket.matches("Quarterfinal").to_vec();
    for (index, quarterfinal) in quarterfinals.iter().enumerate() {
        let pair_a = bracket.pairs[index * 2].id;
        let pair_b = bracket.pairs[index * 2 + 1].id;
        seed_start_and_complete(&test, &bracket, quarterfinal.id, pair_a, pair_b, pair_a).await;

        if index == 0 {
            let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
            assert_eq!(None, third_place.pair_a_id);
            assert_eq!(None, third_place.pair_b_id);
        }
    }

    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    let semifinal_b = bracket.semifinal_by_slot("pair_b");
    start_match(&test, &bracket, semifinal_a).await;
    complete_match_success(&test, &bracket, semifinal_a, bracket.pairs[0].id).await;
    start_match(&test, &bracket, semifinal_b).await;
    complete_match_success(&test, &bracket, semifinal_b, bracket.pairs[4].id).await;

    let final_match = bracket.single_match("Final");
    start_match(&test, &bracket, final_match).await;
    complete_match_success(&test, &bracket, final_match, bracket.pairs[0].id).await;

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[2].id), third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[6].id), third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn correction_reroutes_semifinal_loser_without_touching_sibling_slot() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    let semifinal_b = bracket.semifinal_by_slot("pair_b");
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_b,
        bracket.pairs[2].id,
        bracket.pairs[3].id,
        bracket.pairs[2].id,
    )
    .await;

    let (status, body) = correct_match(&test, &bracket, semifinal_a, bracket.pairs[1].id).await;
    assert_eq!(StatusCode::OK, status, "score correction failed: {body}");

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[0].id), third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[3].id), third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn correction_refuses_to_clear_an_unrelated_third_place_occupant() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;
    overwrite_pair_a_slot(&test.db, bracket.third_place_match_id, bracket.pairs[2].id).await;

    let (status, body) = correct_match(&test, &bracket, semifinal_a, bracket.pairs[1].id).await;

    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "correction cleared an unrelated third-place occupant: {body}"
    );
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[2].id), third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn reset_unroutes_only_the_source_semifinal_loser_slot() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    let semifinal_b = bracket.semifinal_by_slot("pair_b");
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_b,
        bracket.pairs[2].id,
        bracket.pairs[3].id,
        bracket.pairs[2].id,
    )
    .await;

    reset_match_success(&test, &bracket, semifinal_a).await;

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(None, third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[3].id), third_place.pair_b_id);
    assert_empty_assignment_snapshot(&third_place, "a");
    assert_assignment_snapshot(&test.db, &third_place, &bracket.pairs[3], "b").await;

    test.cleanup().await;
}

async fn execute_sql(db: &DatabaseConnection, sql: String) {
    db.execute(Statement::from_string(DbBackend::Postgres, sql))
        .await
        .expect("failed to execute test SQL");
}

#[tokio::test]
async fn failed_reset_row_write_rolls_back_the_third_place_unroute() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    let semifinal_b = bracket.semifinal_by_slot("pair_b");
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_b,
        bracket.pairs[2].id,
        bracket.pairs[3].id,
        bracket.pairs[2].id,
    )
    .await;
    let source_before = reload_match(&test.db, semifinal_a).await;
    let third_place_before = reload_match(&test.db, bracket.third_place_match_id).await;

    // Fail the source row write only once the unroute is visible to the writing
    // transaction, so the failure lands between the two writes.
    execute_sql(
        &test.db,
        format!(
            "CREATE OR REPLACE FUNCTION fail_reset_row_write() RETURNS trigger AS $$ BEGIN IF NEW.id = '{semifinal_a}' AND NEW.status = 'pending' AND EXISTS (SELECT 1 FROM \"match\" WHERE id = '{}' AND pair_a_id IS NULL) THEN RAISE EXCEPTION 'forced reset failure'; END IF; RETURN NEW; END; $$ LANGUAGE plpgsql",
            bracket.third_place_match_id
        ),
    )
    .await;
    execute_sql(
        &test.db,
        "CREATE TRIGGER fail_reset_row_write BEFORE UPDATE ON \"match\" FOR EACH ROW EXECUTE FUNCTION fail_reset_row_write()".to_string(),
    )
    .await;

    let uri = format!(
        "/tournaments/{}/matches/{}/reset",
        bracket.tournament_id, semifinal_a
    );
    let (status, body) = call_app(&test.app, Method::POST, &uri, Some(&bracket.token), None).await;
    assert_eq!(StatusCode::INTERNAL_SERVER_ERROR, status, "{body}");
    assert_eq!(source_before, reload_match(&test.db, semifinal_a).await);
    assert_eq!(
        third_place_before,
        reload_match(&test.db, bracket.third_place_match_id).await
    );

    execute_sql(
        &test.db,
        "DROP TRIGGER fail_reset_row_write ON \"match\"".to_string(),
    )
    .await;
    reset_match_success(&test, &bracket, semifinal_a).await;
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(None, third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[3].id), third_place.pair_b_id);
    assert_assignment_snapshot(&test.db, &third_place, &bracket.pairs[3], "b").await;

    test.cleanup().await;
}

#[tokio::test]
async fn soft_deleted_third_place_round_is_ignored_by_routing() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    soft_delete_round(&test.db, bracket.third_place_round_id).await;

    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(None, third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn duplicate_topology_candidates_do_not_block_completion() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;

    let extra_round_id = insert_extra_terminal_candidate(&test, &bracket).await;

    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    seed_match(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
    )
    .await;
    start_match(&test, &bracket, semifinal_a).await;
    let (status, body) = complete_match(&test, &bracket, semifinal_a, bracket.pairs[0].id).await;

    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "ambiguous third-place topology did not fail loudly: {body}"
    );

    let source = reload_match(&test.db, semifinal_a).await;
    assert_eq!("completed", source.status);
    assert_eq!(Some(bracket.pairs[0].id), source.winner_id);
    assert_eq!(Some(bracket.pairs[1].id), source.loser_id);
    assert_eq!(Some(21), source.winner_score);
    assert_eq!(Some(18), source.loser_score);
    let final_match = reload_match(&test.db, bracket.single_match("Final")).await;
    assert_eq!(Some(bracket.pairs[0].id), final_match.pair_a_id);
    assert_eq!(None, final_match.pair_b_id);
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(None, third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    soft_delete_round(&test.db, extra_round_id).await;
    let (status, body) = correct_match(&test, &bracket, semifinal_a, bracket.pairs[0].id).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "correction did not recover third-place routing: {body}"
    );
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn duplicate_topology_candidates_do_not_block_walkover() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    insert_extra_terminal_candidate(&test, &bracket).await;

    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    seed_match(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
    )
    .await;
    let (status, body) = walkover_match(&test, &bracket, semifinal_a, bracket.pairs[0].id).await;

    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "ambiguous third-place topology did not fail loudly: {body}"
    );
    let source = reload_match(&test.db, semifinal_a).await;
    assert_eq!("walkover", source.status);
    assert_eq!(Some(bracket.pairs[0].id), source.winner_id);
    assert_eq!(Some(bracket.pairs[1].id), source.loser_id);
    let final_match = reload_match(&test.db, bracket.single_match("Final")).await;
    assert_eq!(Some(bracket.pairs[0].id), final_match.pair_a_id);
    assert_eq!(None, final_match.pair_b_id);
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(None, third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn duplicate_topology_candidates_do_not_block_correction() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    let (semifinal_a, extra_round_id) =
        correct_into_duplicate_topology_failure(&test, &bracket).await;

    // Ambiguous topology rejects the whole correction transaction: the source
    // result, winner advancement, and third-place routing all remain at their
    // pre-correction state rather than committing partial reversal writes.
    let source = reload_match(&test.db, semifinal_a).await;
    assert_eq!(Some(bracket.pairs[0].id), source.winner_id);
    assert_eq!(Some(bracket.pairs[1].id), source.loser_id);
    assert_eq!(Some(21), source.winner_score);
    assert_eq!(Some(18), source.loser_score);
    let final_match = reload_match(&test.db, bracket.single_match("Final")).await;
    assert_eq!(Some(bracket.pairs[0].id), final_match.pair_a_id);
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[1].id), third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    soft_delete_round(&test.db, extra_round_id).await;
    let (status, body) = correct_match(&test, &bracket, semifinal_a, bracket.pairs[1].id).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "correction did not recover once third-place topology was repaired: {body}"
    );
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[0].id), third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn reset_repairs_stranded_semifinal_participant_after_topology_failure() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    let (semifinal_a, extra_round_id) =
        correct_into_duplicate_topology_failure(&test, &bracket).await;

    // The rolled-back correction leaves the recorded loser routed. Emulate a
    // legacy partial-write residue by seating the source's other participant in
    // the deterministic slot instead.
    overwrite_pair_a_slot(&test.db, bracket.third_place_match_id, bracket.pairs[0].id).await;
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[0].id), third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);

    soft_delete_round(&test.db, extra_round_id).await;
    reset_match_success(&test, &bracket, semifinal_a).await;

    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(None, third_place.pair_a_id);
    assert_eq!(None, third_place.pair_b_id);
    let source = reload_match(&test.db, semifinal_a).await;
    assert_eq!("pending", source.status);
    assert_eq!(None, source.winner_id);
    assert_eq!(None, source.loser_id);

    test.cleanup().await;
}

#[tokio::test]
async fn occupied_third_place_slot_conflict_rolls_back_completion() {
    let test = TestDb::new().await;
    let bracket = setup_semifinal_bracket(&test).await;
    seed_match(
        &test,
        &bracket,
        bracket.third_place_match_id,
        bracket.pairs[2].id,
        bracket.pairs[3].id,
    )
    .await;

    let semifinal_a = bracket.semifinal_by_slot("pair_a");
    seed_match(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
    )
    .await;
    start_match(&test, &bracket, semifinal_a).await;
    let (status, body) = complete_match(&test, &bracket, semifinal_a, bracket.pairs[0].id).await;

    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "occupied deterministic third-place slot did not conflict: {body}"
    );
    let message = body["message"].as_str().expect("message must be a string");
    let final_match_id = bracket.single_match("Final");
    let final_match_id_text = final_match_id.to_string();
    let third_place_round_id_text = bracket.third_place_round_id.to_string();
    assert!(
        message.contains(final_match_id_text.as_str()),
        "conflict missing final-match diagnostics: {message}"
    );
    assert!(
        message.contains(third_place_round_id_text.as_str()),
        "conflict missing third-place-round diagnostics: {message}"
    );

    let source = reload_match(&test.db, semifinal_a).await;
    assert_eq!("ongoing", source.status);
    assert_eq!(None, source.winner_id);
    assert_eq!(None, source.loser_id);
    let final_match = reload_match(&test.db, final_match_id).await;
    assert_eq!(None, final_match.pair_a_id);
    assert_eq!(None, final_match.pair_b_id);
    let third_place = reload_match(&test.db, bracket.third_place_match_id).await;
    assert_eq!(Some(bracket.pairs[2].id), third_place.pair_a_id);
    assert_eq!(Some(bracket.pairs[3].id), third_place.pair_b_id);

    test.cleanup().await;
}

#[tokio::test]
async fn semifinal_completion_without_third_place_configuration_is_a_no_op() {
    let test = TestDb::new().await;
    let bracket = setup_generated_bracket(
        &test,
        json!([
            {"name": "Semifinal", "sequence": 1, "match_count": 2, "points_to_win": 21},
            {"name": "Final", "sequence": 2, "match_count": 1, "points_to_win": 21}
        ]),
        4,
        false,
    )
    .await;
    let semifinal_a = bracket.semifinal_by_slot("pair_a");

    seed_start_and_complete(
        &test,
        &bracket,
        semifinal_a,
        bracket.pairs[0].id,
        bracket.pairs[1].id,
        bracket.pairs[0].id,
    )
    .await;

    let completed = reload_match(&test.db, semifinal_a).await;
    assert_eq!("completed", completed.status);

    test.cleanup().await;
}
