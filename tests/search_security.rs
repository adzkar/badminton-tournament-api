mod common;

use axum::http::{Method, StatusCode};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use serde_json::Value;
use url::form_urlencoded::Serializer;
use uuid::Uuid;

fn search_query(search: &str) -> String {
    let mut serializer = Serializer::new(String::new());
    serializer.append_pair("search", search);
    serializer.finish()
}

async fn get_list(app: &axum::Router, token: &str, uri: String) -> Value {
    let (status, body) = call_app(app, Method::GET, &uri, Some(token), None).await;
    assert_eq!(StatusCode::OK, status, "GET {uri} failed: {body}");
    body
}

fn total(body: &Value) -> i64 {
    body["data"]["total"].as_i64().expect("missing total")
}

#[tokio::test]
async fn search_input_is_literal_case_insensitive_and_safely_bound() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let tournament = fixtures
        .tournament_named("Wildcard %_\\ Open", Some(superadmin.id))
        .await;
    let other_tournament = fixtures.tournament_named("Ordinary Open", None).await;
    let community = fixtures.community(tournament.id).await;
    let alpha = fixtures
        .player_named(tournament.id, community.id, "Alice Alpha")
        .await;
    let literal = fixtures
        .player_named(tournament.id, community.id, r"100%_\ Legend")
        .await;
    fixtures
        .player_named(tournament.id, community.id, "Bob Other")
        .await;
    let pair = fixtures
        .player_pair(tournament.id, alpha.id, literal.id)
        .await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    let players_uri = |search: &str| {
        format!(
            "/tournaments/{}/players?{}",
            tournament.id,
            search_query(search)
        )
    };

    let ordinary = get_list(&test.app, &token, players_uri("alice")).await;
    assert_eq!(1, total(&ordinary), "ordinary substring search failed");
    assert_eq!(alpha.id.to_string(), ordinary["data"]["items"][0]["id"]);

    for wildcard in ["%", "_", "\\"] {
        let body = get_list(&test.app, &token, players_uri(wildcard)).await;
        assert_eq!(
            1,
            total(&body),
            "wildcard {wildcard:?} was not treated literally"
        );
        assert_eq!(literal.id.to_string(), body["data"]["items"][0]["id"]);
    }

    for payload in ["' OR '1'='1", "'; DROP TABLE players; --"] {
        let body = get_list(&test.app, &token, players_uri(payload)).await;
        assert_eq!(
            0,
            total(&body),
            "malicious payload did not behave as a literal search"
        );
    }

    let ordinary = get_list(&test.app, &token, players_uri("alice")).await;
    assert_eq!(
        1,
        total(&ordinary),
        "players table was not usable after payload"
    );

    let pairs_uri = |search: &str| {
        format!(
            "/tournaments/{}/player-pairs?{}",
            tournament.id,
            search_query(search)
        )
    };
    let pair_body = get_list(&test.app, &token, pairs_uri("alice")).await;
    assert_eq!(1, total(&pair_body), "ordinary pair search failed");
    assert_eq!(pair.id.to_string(), pair_body["data"]["items"][0]["id"]);

    let wildcard_pair_body = get_list(&test.app, &token, pairs_uri("%")).await;
    assert_eq!(
        1,
        total(&wildcard_pair_body),
        "pair search did not treat percent literally"
    );

    let malicious_pair_body = get_list(&test.app, &token, pairs_uri("' OR '1'='1")).await;
    assert_eq!(
        0,
        total(&malicious_pair_body),
        "pair search payload did not behave literally"
    );

    let community_uri = format!(
        "/tournaments/{}/player-pairs?community_id={}",
        tournament.id, community.id
    );
    let community_body = get_list(&test.app, &token, community_uri).await;
    assert_eq!(
        1,
        total(&community_body),
        "community pair subquery filter failed"
    );

    let wildcard_tournaments = get_list(
        &test.app,
        &token,
        format!("/tournaments?{}", search_query("%")),
    )
    .await;
    assert_eq!(1, total(&wildcard_tournaments));
    assert_eq!(
        tournament.id.to_string(),
        wildcard_tournaments["data"]["items"][0]["id"]
    );
    assert_ne!(
        other_tournament.id.to_string(),
        wildcard_tournaments["data"]["items"][0]["id"]
    );

    let malicious_tournaments = get_list(
        &test.app,
        &token,
        format!("/tournaments?{}", search_query("' OR '1'='1")),
    )
    .await;
    assert_eq!(0, total(&malicious_tournaments));

    let users_body = get_list(
        &test.app,
        &token,
        format!("/users?{}", search_query("USER")),
    )
    .await;
    assert!(
        total(&users_body) >= 1,
        "user search was not case-insensitive: {users_body}"
    );
    let wildcard_users = get_list(&test.app, &token, format!("/users?{}", search_query("%"))).await;
    assert_eq!(
        0,
        total(&wildcard_users),
        "user search did not treat percent literally"
    );

    let wildcard_roles = get_list(&test.app, &token, format!("/roles?{}", search_query("%"))).await;
    assert_eq!(
        0,
        total(&wildcard_roles),
        "role search did not treat percent literally"
    );

    let wildcard_transaction_types = get_list(
        &test.app,
        &token,
        format!("/transaction-types?{}", search_query("%")),
    )
    .await;
    assert_eq!(
        0,
        total(&wildcard_transaction_types),
        "transaction-type search did not treat percent literally"
    );

    // Verify the typed community filter rejects a UUID for a community with no pairs.
    let empty_community = fixtures.community(tournament.id).await;
    let empty_community_uri = format!(
        "/tournaments/{}/player-pairs?community_id={}",
        tournament.id, empty_community.id
    );
    let empty_community_body = get_list(&test.app, &token, empty_community_uri).await;
    assert_eq!(0, total(&empty_community_body));

    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let court = fixtures.court(tournament.id).await;
    let assigned_admin = fixtures.admin_for_tournament(tournament.id).await;
    let assigned_admin_token = bearer_token(assigned_admin.id, &assigned_admin.email, &["admin"]);

    let round_body = get_list(
        &test.app,
        &assigned_admin_token,
        format!("/phases/{}/rounds?{}", phase.id, search_query("Round")),
    )
    .await;
    assert_eq!(
        1,
        total(&round_body),
        "joined round search should not produce an ambiguous column"
    );
    assert_eq!(round.id.to_string(), round_body["data"]["items"][0]["id"]);

    let court_body = get_list(
        &test.app,
        &assigned_admin_token,
        format!(
            "/tournaments/{}/courts?{}",
            tournament.id,
            search_query("Court")
        ),
    )
    .await;
    assert_eq!(
        1,
        total(&court_body),
        "joined court search should not produce an ambiguous column"
    );
    assert_eq!(court.id.to_string(), court_body["data"]["items"][0]["id"]);

    assert_ne!(Uuid::nil(), pair.id);
    test.cleanup().await;
}
