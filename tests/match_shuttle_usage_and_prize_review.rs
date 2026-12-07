mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{player_pairs, r#match};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::EntityTrait;
use serde_json::{json, Value};
use uuid::Uuid;

struct Fixture {
    tournament_id: Uuid,
    token: String,
    match_id: Uuid,
    winner: player_pairs::Model,
}

/// A terminal (final) match seeded through the API so participant snapshots exist.
async fn seeded_final(test: &TestDb) -> Fixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let tournament = fixtures
        .tournament_with_finances(Some(superadmin.id), 0, 0, 1_000)
        .await;
    let community = fixtures.community(tournament.id).await;
    let mut pairs = Vec::new();
    for _ in 0..2 {
        let player1 = fixtures.player(tournament.id, community.id).await;
        let player2 = fixtures.player(tournament.id, community.id).await;
        pairs.push(
            fixtures
                .player_pair(tournament.id, player1.id, player2.id)
                .await,
        );
    }
    let phase = fixtures.knockout_phase(tournament.id, 0).await;
    let round = fixtures.round(phase.id).await;
    let match_ = fixtures.match_(tournament.id, round.id, None, None).await;
    let fixture = Fixture {
        tournament_id: tournament.id,
        token: bearer_token(superadmin.id, &superadmin.email, &["superadmin"]),
        match_id: match_.id,
        winner: pairs[0].clone(),
    };
    post_ok(
        test,
        &fixture,
        "seed",
        Some(json!({"pair_a_id": pairs[0].id, "pair_b_id": pairs[1].id})),
    )
    .await;
    fixture
}

async fn send(
    test: &TestDb,
    fixture: &Fixture,
    method: Method,
    suffix: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let uri = format!(
        "/tournaments/{}/matches/{}{suffix}",
        fixture.tournament_id, fixture.match_id
    );
    call_app(&test.app, method, &uri, Some(&fixture.token), body).await
}

async fn post_ok(test: &TestDb, fixture: &Fixture, action: &str, body: Option<Value>) -> Value {
    let (status, response) = send(test, fixture, Method::POST, &format!("/{action}"), body).await;
    assert_eq!(StatusCode::OK, status, "{action} failed: {response}");
    response
}

async fn stored_match(test: &TestDb, fixture: &Fixture) -> r#match::Model {
    r#match::Entity::find_by_id(fixture.match_id)
        .one(&test.db)
        .await
        .expect("failed to load match")
        .expect("match missing")
}

fn walkover_body(fixture: &Fixture) -> Value {
    json!({"winner_id": fixture.winner.id, "walkover_reason": "Injury"})
}

fn result_body(fixture: &Fixture, shuttles_used: i16) -> Value {
    json!({
        "winner_id": fixture.winner.id,
        "winner_score": 21,
        "loser_score": 10,
        "shuttles_used": shuttles_used
    })
}

#[tokio::test]
async fn walkover_stores_supplied_shuttles_and_billing_counts_them() {
    let test = TestDb::new().await;
    let fixture = seeded_final(&test).await;
    let mut body = walkover_body(&fixture);
    body["shuttles_used"] = json!(3);

    let response = post_ok(&test, &fixture, "walkover", Some(body)).await;

    assert_eq!(json!(3), response["data"]["shuttles_used"]);
    assert_eq!(Some(3), stored_match(&test, &fixture).await.shuttles_used);
    let uri = format!(
        "/tournaments/{}/billing/players/{}/summary",
        fixture.tournament_id, fixture.winner.player1_id
    );
    let (status, billing) =
        call_app(&test.app, Method::GET, &uri, Some(&fixture.token), None).await;
    assert_eq!(StatusCode::OK, status, "billing failed: {billing}");
    assert_eq!(
        json!(3),
        billing["data"]["shuttle_cock_usage"]["shuttles_used"],
        "{billing}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn walkover_without_shuttles_keeps_the_stored_value() {
    let test = TestDb::new().await;
    let fixture = seeded_final(&test).await;
    let (status, body) = send(
        &test,
        &fixture,
        Method::PATCH,
        "",
        Some(json!({"shuttles_used": 4})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "update failed: {body}");

    let response = post_ok(&test, &fixture, "walkover", Some(walkover_body(&fixture))).await;

    assert_eq!(json!(4), response["data"]["shuttles_used"]);
    assert_eq!(Some(4), stored_match(&test, &fixture).await.shuttles_used);

    test.cleanup().await;
}

#[tokio::test]
async fn negative_shuttles_are_rejected_on_walkover_complete_and_correction() {
    let test = TestDb::new().await;
    let fixture = seeded_final(&test).await;
    let expect_rejected = |(status, body): (StatusCode, Value)| {
        assert_eq!(StatusCode::BAD_REQUEST, status, "{body}");
        assert!(
            body.to_string()
                .contains("shuttles_used cannot be negative"),
            "{body}"
        );
    };

    let mut walkover = walkover_body(&fixture);
    walkover["shuttles_used"] = json!(-1);
    expect_rejected(send(&test, &fixture, Method::POST, "/walkover", Some(walkover)).await);

    post_ok(&test, &fixture, "start", None).await;
    let negative = result_body(&fixture, -1);
    expect_rejected(
        send(
            &test,
            &fixture,
            Method::POST,
            "/complete",
            Some(negative.clone()),
        )
        .await,
    );
    assert_eq!("ongoing", stored_match(&test, &fixture).await.status);

    post_ok(&test, &fixture, "complete", Some(result_body(&fixture, 2))).await;
    expect_rejected(
        send(
            &test,
            &fixture,
            Method::POST,
            "/correct-score",
            Some(negative),
        )
        .await,
    );
    assert_eq!(Some(2), stored_match(&test, &fixture).await.shuttles_used);

    test.cleanup().await;
}

#[tokio::test]
async fn correcting_a_terminal_final_reports_manual_prize_review() {
    let test = TestDb::new().await;
    let fixture = seeded_final(&test).await;
    post_ok(&test, &fixture, "start", None).await;
    post_ok(&test, &fixture, "complete", Some(result_body(&fixture, 2))).await;

    let response = post_ok(
        &test,
        &fixture,
        "correct-score",
        Some(result_body(&fixture, 5)),
    )
    .await;

    assert_eq!(
        json!(true),
        response["data"]["manual_prize_review_required"]
    );
    assert_eq!(json!(fixture.match_id), response["data"]["id"]);
    assert_eq!(json!(5), response["data"]["shuttles_used"]);

    test.cleanup().await;
}
