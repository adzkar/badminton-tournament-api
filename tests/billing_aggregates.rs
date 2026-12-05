mod common;

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::http::{Method, StatusCode};
use axum::Router;
use badminton_tournament_api::infrastructure::database::entities::{
    communities, players, tournaments,
};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use serde_json::Value;

struct CommunityFixture {
    tournament: tournaments::Model,
    community: communities::Model,
    token: String,
    registration_type: i16,
    created_by: uuid::Uuid,
}

struct BillingQueryCounts {
    outstanding: usize,
    receipts: usize,
    summary: usize,
}

fn json_i64(value: &Value, path: &[&str]) -> i64 {
    let mut current = value;
    for segment in path {
        current = &current[*segment];
    }
    current
        .as_i64()
        .or_else(|| current.as_u64().and_then(|value| i64::try_from(value).ok()))
        .unwrap_or_else(|| panic!("expected numeric value at {}", path.join(".")))
}

async fn get_ok(app: &Router, token: &str, uri: &str) -> Value {
    let (status, body) = call_app(app, Method::GET, uri, Some(token), None).await;
    assert_eq!(StatusCode::OK, status, "GET {uri} failed: {body}");
    body
}

async fn measured_get(
    app: &Router,
    token: &str,
    query_counter: &Arc<AtomicUsize>,
    uri: &str,
) -> (Value, usize) {
    query_counter.store(0, Ordering::SeqCst);
    let body = get_ok(app, token, uri).await;
    let count = query_counter.load(Ordering::SeqCst);
    (body, count)
}

async fn community_fixture(test: &TestDb) -> CommunityFixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let tournament = fixtures
        .tournament_with_finances(Some(superadmin.id), 1_000, 200, 10)
        .await;
    let community = fixtures.community(tournament.id).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    CommunityFixture {
        tournament,
        community,
        token,
        registration_type,
        created_by: superadmin.id,
    }
}

async fn add_player_with_registration(
    fixtures: &mut FixtureBuilder<'_>,
    fixture: &CommunityFixture,
    amount: i32,
) -> players::Model {
    let player = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    fixtures
        .transaction_with_amount(
            fixture.tournament.id,
            player.id,
            fixture.registration_type,
            amount,
            fixture.created_by,
        )
        .await;
    player
}

fn outstanding_uri(fixture: &CommunityFixture, page: u64, page_size: u64) -> String {
    format!(
        "/tournaments/{}/billing/communities/{}/outstanding?page={page}&page_size={page_size}",
        fixture.tournament.id, fixture.community.id
    )
}

fn receipts_uri(fixture: &CommunityFixture, page: u64, page_size: u64) -> String {
    format!(
        "/tournaments/{}/billing/communities/{}/receipts?page={page}&page_size={page_size}",
        fixture.tournament.id, fixture.community.id
    )
}

fn summary_uri(fixture: &CommunityFixture) -> String {
    format!(
        "/tournaments/{}/billing/communities/{}/summary",
        fixture.tournament.id, fixture.community.id
    )
}

async fn measure_community_billing_queries(
    app: &Router,
    fixture: &CommunityFixture,
    query_counter: &Arc<AtomicUsize>,
) -> BillingQueryCounts {
    let (_, outstanding) = measured_get(
        app,
        &fixture.token,
        query_counter,
        &outstanding_uri(fixture, 1, 100),
    )
    .await;
    let (_, receipts) = measured_get(
        app,
        &fixture.token,
        query_counter,
        &receipts_uri(fixture, 1, 100),
    )
    .await;
    let (_, summary) =
        measured_get(app, &fixture.token, query_counter, &summary_uri(fixture)).await;

    BillingQueryCounts {
        outstanding,
        receipts,
        summary,
    }
}

#[tokio::test]
async fn community_billing_summaries_are_complete_independent_of_pages_and_constant_query() {
    let (test, query_counter) = TestDb::new_with_query_counter().await;
    let fixture = community_fixture(&test).await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    for _ in 0..2 {
        add_player_with_registration(&mut fixtures, &fixture, 1_000).await;
    }

    get_ok(
        &test.app,
        &fixture.token,
        &outstanding_uri(&fixture, 1, 100),
    )
    .await;
    get_ok(&test.app, &fixture.token, &receipts_uri(&fixture, 1, 100)).await;
    get_ok(&test.app, &fixture.token, &summary_uri(&fixture)).await;

    let small_counts = measure_community_billing_queries(&test.app, &fixture, &query_counter).await;

    for _ in 0..99 {
        add_player_with_registration(&mut fixtures, &fixture, 1_000).await;
    }

    let large_counts = measure_community_billing_queries(&test.app, &fixture, &query_counter).await;
    assert_eq!(small_counts.outstanding, large_counts.outstanding);
    assert_eq!(small_counts.receipts, large_counts.receipts);
    assert_eq!(small_counts.summary, large_counts.summary);
    println!(
        "billing query counts with 101 players: outstanding={}, receipts={}, summary={}",
        large_counts.outstanding, large_counts.receipts, large_counts.summary
    );
    for (endpoint, count) in [
        ("outstanding", large_counts.outstanding),
        ("receipts", large_counts.receipts),
        ("summary", large_counts.summary),
    ] {
        assert!(
            count > 0,
            "{endpoint} query instrumentation did not observe any database statements"
        );
        assert!(
            count <= 20,
            "{endpoint} used {count} queries for 101 players; expected a constant batched query plan"
        );
    }

    let outstanding_page_one =
        get_ok(&test.app, &fixture.token, &outstanding_uri(&fixture, 1, 50)).await;
    let outstanding_page_two =
        get_ok(&test.app, &fixture.token, &outstanding_uri(&fixture, 2, 50)).await;
    let outstanding_page_three =
        get_ok(&test.app, &fixture.token, &outstanding_uri(&fixture, 3, 50)).await;
    let outstanding_smaller_page =
        get_ok(&test.app, &fixture.token, &outstanding_uri(&fixture, 1, 25)).await;
    assert_eq!(
        outstanding_page_one["data"]["summary"], outstanding_page_two["data"]["summary"],
        "outstanding summary must not depend on page number"
    );
    assert_eq!(
        outstanding_page_one["data"]["summary"], outstanding_smaller_page["data"]["summary"],
        "outstanding summary must not depend on page size"
    );
    assert_eq!(
        101,
        json_i64(&outstanding_page_one, &["data", "summary", "total_players"])
    );
    assert_eq!(
        101,
        json_i64(
            &outstanding_page_one,
            &["data", "summary", "players_with_outstanding"]
        )
    );
    assert_eq!(
        20_200,
        json_i64(
            &outstanding_page_one,
            &["data", "summary", "total_outstanding_amount"]
        )
    );
    assert_eq!(
        50,
        outstanding_page_one["data"]["players"]
            .as_array()
            .expect("players should be an array")
            .len()
    );
    assert_eq!(
        50,
        outstanding_page_two["data"]["players"]
            .as_array()
            .expect("players should be an array")
            .len()
    );
    assert_eq!(
        1,
        outstanding_page_three["data"]["players"]
            .as_array()
            .expect("players should be an array")
            .len()
    );
    assert_eq!(
        25,
        outstanding_smaller_page["data"]["players"]
            .as_array()
            .expect("players should be an array")
            .len()
    );
    let unique_page_player_ids: HashSet<&str> = outstanding_page_one["data"]["players"]
        .as_array()
        .expect("players should be an array")
        .iter()
        .chain(
            outstanding_page_two["data"]["players"]
                .as_array()
                .expect("players should be an array")
                .iter(),
        )
        .chain(
            outstanding_page_three["data"]["players"]
                .as_array()
                .expect("players should be an array")
                .iter(),
        )
        .filter_map(|player| player["player_id"].as_str())
        .collect();
    assert_eq!(
        101,
        unique_page_player_ids.len(),
        "paginated player rows must be deterministic and must not overlap or omit players"
    );

    let receipts_page_one = get_ok(&test.app, &fixture.token, &receipts_uri(&fixture, 1, 50)).await;
    let receipts_page_two = get_ok(&test.app, &fixture.token, &receipts_uri(&fixture, 2, 50)).await;
    assert_eq!(
        receipts_page_one["data"]["summary"], receipts_page_two["data"]["summary"],
        "receipts summary must not depend on page number"
    );
    assert_eq!(
        101,
        json_i64(&receipts_page_one, &["data", "summary", "total_players"])
    );
    assert_eq!(
        101,
        json_i64(
            &receipts_page_one,
            &["data", "summary", "players_with_payments"]
        )
    );
    assert_eq!(
        101_000,
        json_i64(
            &receipts_page_one,
            &["data", "summary", "total_paid_amount"]
        )
    );

    let summary = get_ok(&test.app, &fixture.token, &summary_uri(&fixture)).await;
    assert_eq!(
        101,
        json_i64(&summary, &["data", "summary", "total_players"])
    );
    assert_eq!(
        101,
        summary["data"]["players"]
            .as_array()
            .expect("summary players should be an array")
            .len(),
        "the unpaginated community summary must include players beyond the first 100"
    );
    assert_eq!(
        121_200,
        json_i64(
            &summary,
            &["data", "summary", "overall_balance", "total_required"]
        )
    );
    assert_eq!(
        101_000,
        json_i64(
            &summary,
            &["data", "summary", "overall_balance", "total_paid"]
        )
    );
    assert_eq!(
        20_200,
        json_i64(
            &summary,
            &["data", "summary", "overall_balance", "total_outstanding"]
        )
    );

    let normalized = get_ok(&test.app, &fixture.token, &outstanding_uri(&fixture, 0, 0)).await;
    assert_eq!(1, json_i64(&normalized, &["data", "pagination", "page"]));
    assert_eq!(
        1,
        json_i64(&normalized, &["data", "pagination", "page_size"])
    );
    assert_eq!(
        101,
        json_i64(&normalized, &["data", "pagination", "total_pages"])
    );
    assert_eq!(
        1,
        normalized["data"]["players"]
            .as_array()
            .expect("players should be an array")
            .len()
    );

    let beyond_last_page = get_ok(
        &test.app,
        &fixture.token,
        &outstanding_uri(&fixture, 99, 50),
    )
    .await;
    assert!(beyond_last_page["data"]["players"]
        .as_array()
        .expect("players should be an array")
        .is_empty());
    assert_eq!(
        outstanding_page_one["data"]["summary"], beyond_last_page["data"]["summary"],
        "even an empty page must report the same community-wide summary"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn player_with_more_than_100_transactions_is_calculated_from_complete_aggregates() {
    let test = TestDb::new().await;
    let fixture = community_fixture(&test).await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let player = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    for _ in 0..101 {
        fixtures
            .transaction_with_amount(
                fixture.tournament.id,
                player.id,
                fixture.registration_type,
                10,
                fixture.created_by,
            )
            .await;
    }

    let player_receipts_uri = format!(
        "/tournaments/{}/billing/players/{}/receipts",
        fixture.tournament.id, player.id
    );
    let body = get_ok(&test.app, &fixture.token, &player_receipts_uri).await;
    assert_eq!(1_010, json_i64(&body, &["data", "total_paid"]));
    assert_eq!(10, json_i64(&body, &["data", "total_credit"]));
    assert_eq!(
        101,
        body["data"]["receipts"]
            .as_array()
            .expect("receipts should be an array")
            .len()
    );

    let player_summary_uri = format!(
        "/tournaments/{}/billing/players/{}/summary",
        fixture.tournament.id, player.id
    );
    let body = get_ok(&test.app, &fixture.token, &player_summary_uri).await;
    assert_eq!(
        1_010,
        json_i64(&body, &["data", "registration_fee", "paid"])
    );
    assert_eq!(
        0,
        json_i64(&body, &["data", "registration_fee", "outstanding"])
    );
    assert_eq!(10, json_i64(&body, &["data", "registration_fee", "credit"]));

    let body = get_ok(&test.app, &fixture.token, &receipts_uri(&fixture, 1, 20)).await;
    let first_player = &body["data"]["players"][0];
    assert_eq!(1_010, json_i64(first_player, &["total_paid"]));
    assert_eq!(10, json_i64(first_player, &["total_credit"]));
    assert_eq!(
        101,
        first_player["receipts"]
            .as_array()
            .expect("player receipts should be an array")
            .len()
    );
    assert_eq!(
        1_010,
        json_i64(&body, &["data", "summary", "total_paid_amount"])
    );
    assert_eq!(
        10,
        json_i64(&body, &["data", "summary", "total_credit_amount"])
    );

    test.cleanup().await;
}
