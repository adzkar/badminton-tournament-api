mod common;

use axum::http::{Method, StatusCode};
use axum::Router;
use badminton_tournament_api::infrastructure::database::entities::{
    communities, players, tournaments,
};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use serde_json::Value;

struct PaymentFixture {
    tournament: tournaments::Model,
    community: communities::Model,
    player: players::Model,
    token: String,
    registration_type: i16,
    shuttle_deposit_type: i16,
    other_type: i16,
    created_by: uuid::Uuid,
}

fn json_i64(value: &Value, path: &[&str]) -> i64 {
    let mut current = value;
    for segment in path {
        current = &current[*segment];
    }
    current
        .as_i64()
        .unwrap_or_else(|| panic!("expected numeric value at {}", path.join(".")))
}

async fn get_ok(app: &Router, token: &str, uri: &str) -> Value {
    let (status, body) = call_app(app, Method::GET, uri, Some(token), None).await;
    assert_eq!(StatusCode::OK, status, "GET {uri} failed: {body}");
    body
}

async fn payment_fixture(
    test: &TestDb,
    registration_fee: i32,
    shuttle_deposit: i32,
) -> PaymentFixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let tournament = fixtures
        .tournament_with_finances(
            Some(superadmin.id),
            registration_fee,
            shuttle_deposit,
            1_000,
        )
        .await;
    let community = fixtures.community(tournament.id).await;
    let player = fixtures.player(tournament.id, community.id).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let shuttle_deposit_type = fixtures.transaction_type_id("shuttle_deposit").await;
    let other_type = fixtures.transaction_type_id("other").await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    PaymentFixture {
        tournament,
        community,
        player,
        token,
        registration_type,
        shuttle_deposit_type,
        other_type,
        created_by: superadmin.id,
    }
}

async fn pay(test: &TestDb, fixture: &PaymentFixture, transaction_type: i16, amount: i32) {
    let mut fixtures = FixtureBuilder::new(&test.db);
    fixtures
        .transaction_with_amount(
            fixture.tournament.id,
            fixture.player.id,
            transaction_type,
            amount,
            fixture.created_by,
        )
        .await;
}

fn player_outstanding_uri(fixture: &PaymentFixture) -> String {
    format!(
        "/tournaments/{}/billing/players/{}/outstanding",
        fixture.tournament.id, fixture.player.id
    )
}

fn player_receipts_uri(fixture: &PaymentFixture) -> String {
    format!(
        "/tournaments/{}/billing/players/{}/receipts",
        fixture.tournament.id, fixture.player.id
    )
}

fn player_summary_uri(fixture: &PaymentFixture) -> String {
    format!(
        "/tournaments/{}/billing/players/{}/summary",
        fixture.tournament.id, fixture.player.id
    )
}

fn community_outstanding_uri(fixture: &PaymentFixture) -> String {
    format!(
        "/tournaments/{}/billing/communities/{}/outstanding",
        fixture.tournament.id, fixture.community.id
    )
}

fn community_receipts_uri(fixture: &PaymentFixture) -> String {
    format!(
        "/tournaments/{}/billing/communities/{}/receipts",
        fixture.tournament.id, fixture.community.id
    )
}

fn community_summary_uri(fixture: &PaymentFixture) -> String {
    format!(
        "/tournaments/{}/billing/communities/{}/summary",
        fixture.tournament.id, fixture.community.id
    )
}

#[tokio::test]
async fn partial_payments_are_summed_without_negative_outstanding_or_synthetic_due_dates() {
    let test = TestDb::new().await;
    let fixture = payment_fixture(&test, 100_000, 50_000).await;
    for (transaction_type, amount) in [
        (fixture.registration_type, 30_000),
        (fixture.registration_type, 20_000),
        (fixture.shuttle_deposit_type, 50_000),
    ] {
        pay(&test, &fixture, transaction_type, amount).await;
    }

    let body = get_ok(&test.app, &fixture.token, &player_outstanding_uri(&fixture)).await;
    assert_eq!(50_000, json_i64(&body, &["data", "total_outstanding"]));
    assert_eq!(0, json_i64(&body, &["data", "total_credit"]));
    let items = body["data"]["outstanding_items"]
        .as_array()
        .expect("outstanding items should be an array");
    assert_eq!(1, items.len(), "{items:?}");
    assert_eq!("registration_fee", items[0]["type"]);
    assert_eq!(50_000, json_i64(&items[0], &["amount"]));
    assert!(
        items[0]
            .as_object()
            .expect("outstanding item should be an object")
            .contains_key("due_date"),
        "due_date should be explicit rather than omitted: {items:?}"
    );
    assert!(items[0]["due_date"].is_null(), "{items:?}");

    let body = get_ok(&test.app, &fixture.token, &player_summary_uri(&fixture)).await;
    assert_eq!(
        50_000,
        json_i64(&body, &["data", "registration_fee", "paid"])
    );
    assert_eq!(
        50_000,
        json_i64(&body, &["data", "registration_fee", "outstanding"])
    );
    assert_eq!(0, json_i64(&body, &["data", "registration_fee", "credit"]));
    assert_eq!(
        150_000,
        json_i64(&body, &["data", "overall_balance", "total_required"])
    );
    assert_eq!(
        100_000,
        json_i64(&body, &["data", "overall_balance", "total_paid"])
    );
    assert_eq!(
        50_000,
        json_i64(&body, &["data", "overall_balance", "total_outstanding"])
    );
    assert_eq!(
        0,
        json_i64(&body, &["data", "overall_balance", "total_credit"])
    );
    assert_eq!(
        "partially_paid",
        body["data"]["overall_balance"]["status"]
            .as_str()
            .expect("overall status should be a string")
    );

    let body = get_ok(&test.app, &fixture.token, &player_receipts_uri(&fixture)).await;
    assert_eq!(100_000, json_i64(&body, &["data", "total_paid"]));
    assert_eq!(0, json_i64(&body, &["data", "total_credit"]));
    assert_eq!(
        3,
        body["data"]["receipts"]
            .as_array()
            .expect("receipts should be an array")
            .len()
    );

    let body = get_ok(
        &test.app,
        &fixture.token,
        &community_outstanding_uri(&fixture),
    )
    .await;
    let first_player = &body["data"]["players"][0];
    assert_eq!(50_000, json_i64(first_player, &["total_outstanding"]));
    assert_eq!(0, json_i64(first_player, &["total_credit"]));

    let body = get_ok(&test.app, &fixture.token, &community_receipts_uri(&fixture)).await;
    assert_eq!(
        1,
        json_i64(&body, &["data", "summary", "players_with_payments"])
    );
    assert_eq!(
        100_000,
        json_i64(&body, &["data", "summary", "total_paid_amount"])
    );
    assert!(body["data"]["summary"]["players_with_outstanding"].is_null());
    assert!(body["data"]["summary"]["total_outstanding_amount"].is_null());

    test.cleanup().await;
}

#[tokio::test]
async fn overpayments_stay_in_their_buckets_and_positive_other_is_shuttle_overflow() {
    let test = TestDb::new().await;
    let fixture = payment_fixture(&test, 100_000, 50_000).await;
    for (transaction_type, amount) in [
        (fixture.registration_type, 120_000),
        (fixture.shuttle_deposit_type, 30_000),
        (fixture.other_type, 10_000),
    ] {
        pay(&test, &fixture, transaction_type, amount).await;
    }

    let body = get_ok(&test.app, &fixture.token, &player_summary_uri(&fixture)).await;
    assert_eq!(
        120_000,
        json_i64(&body, &["data", "registration_fee", "paid"])
    );
    assert_eq!(
        0,
        json_i64(&body, &["data", "registration_fee", "outstanding"])
    );
    assert_eq!(
        20_000,
        json_i64(&body, &["data", "registration_fee", "credit"])
    );
    assert_eq!(
        30_000,
        json_i64(&body, &["data", "shuttle_cock_usage", "deposit_paid"])
    );
    assert_eq!(
        10_000,
        json_i64(&body, &["data", "shuttle_cock_usage", "overflow_payment"])
    );
    assert_eq!(
        40_000,
        json_i64(&body, &["data", "shuttle_cock_usage", "remaining_deposit"])
    );
    assert_eq!(
        0,
        json_i64(&body, &["data", "shuttle_cock_usage", "credit"])
    );
    assert_eq!(
        150_000,
        json_i64(&body, &["data", "overall_balance", "total_required"])
    );
    assert_eq!(
        160_000,
        json_i64(&body, &["data", "overall_balance", "total_paid"])
    );
    assert_eq!(
        10_000,
        json_i64(&body, &["data", "overall_balance", "total_outstanding"])
    );
    assert_eq!(
        20_000,
        json_i64(&body, &["data", "overall_balance", "total_credit"])
    );
    assert_eq!(
        "partially_paid",
        body["data"]["overall_balance"]["status"]
            .as_str()
            .expect("overall status should be a string")
    );

    let body = get_ok(&test.app, &fixture.token, &player_outstanding_uri(&fixture)).await;
    assert_eq!(10_000, json_i64(&body, &["data", "total_outstanding"]));
    assert_eq!(20_000, json_i64(&body, &["data", "total_credit"]));
    let items = body["data"]["outstanding_items"]
        .as_array()
        .expect("outstanding items should be an array");
    assert_eq!(1, items.len(), "{items:?}");
    assert_eq!("shuttle_deposit", items[0]["type"]);
    assert_eq!(10_000, json_i64(&items[0], &["amount"]));
    assert!(items[0]["due_date"].is_null(), "{items:?}");

    let body = get_ok(&test.app, &fixture.token, &player_receipts_uri(&fixture)).await;
    assert_eq!(160_000, json_i64(&body, &["data", "total_paid"]));
    assert_eq!(20_000, json_i64(&body, &["data", "total_credit"]));
    assert!(
        body["data"]["receipts"]
            .as_array()
            .expect("receipts should be an array")
            .iter()
            .any(|receipt| {
                receipt["type"] == "other" && receipt["amount"].as_i64() == Some(10_000)
            }),
        "positive other payment should remain visible as a receipt: {body}"
    );

    let body = get_ok(&test.app, &fixture.token, &community_summary_uri(&fixture)).await;
    assert_eq!(
        20_000,
        json_i64(
            &body,
            &["data", "summary", "registration_fees", "total_credit"]
        )
    );
    assert_eq!(
        10_000,
        json_i64(
            &body,
            &[
                "data",
                "summary",
                "shuttle_deposits",
                "total_overflow_payments"
            ]
        )
    );
    assert_eq!(
        10_000,
        json_i64(
            &body,
            &["data", "summary", "overall_balance", "total_outstanding"]
        )
    );
    assert_eq!(
        20_000,
        json_i64(
            &body,
            &["data", "summary", "overall_balance", "total_credit"]
        )
    );
    let first_player = &body["data"]["players"][0];
    assert_eq!(20_000, json_i64(first_player, &["total_credit"]));

    let body = get_ok(
        &test.app,
        &fixture.token,
        &community_outstanding_uri(&fixture),
    )
    .await;
    assert_eq!(
        10_000,
        json_i64(&body, &["data", "summary", "total_outstanding_amount"])
    );
    assert_eq!(
        20_000,
        json_i64(&body, &["data", "summary", "total_credit_amount"])
    );

    let body = get_ok(&test.app, &fixture.token, &community_receipts_uri(&fixture)).await;
    assert_eq!(
        160_000,
        json_i64(&body, &["data", "summary", "total_paid_amount"])
    );
    assert_eq!(
        20_000,
        json_i64(&body, &["data", "summary", "total_credit_amount"])
    );

    test.cleanup().await;
}

#[tokio::test]
async fn shuttle_overpayment_has_positive_shuttle_credit_without_registration_credit() {
    let test = TestDb::new().await;
    let fixture = payment_fixture(&test, 100_000, 50_000).await;
    for (transaction_type, amount) in [
        (fixture.registration_type, 100_000),
        (fixture.other_type, 80_000),
    ] {
        pay(&test, &fixture, transaction_type, amount).await;
    }

    let body = get_ok(&test.app, &fixture.token, &player_summary_uri(&fixture)).await;
    assert_eq!(
        0,
        json_i64(&body, &["data", "registration_fee", "outstanding"])
    );
    assert_eq!(0, json_i64(&body, &["data", "registration_fee", "credit"]));
    assert_eq!(
        0,
        json_i64(&body, &["data", "shuttle_cock_usage", "deposit_paid"])
    );
    assert_eq!(
        80_000,
        json_i64(&body, &["data", "shuttle_cock_usage", "overflow_payment"])
    );
    assert_eq!(
        80_000,
        json_i64(&body, &["data", "shuttle_cock_usage", "remaining_deposit"])
    );
    assert_eq!(
        30_000,
        json_i64(&body, &["data", "shuttle_cock_usage", "credit"])
    );
    assert_eq!(
        150_000,
        json_i64(&body, &["data", "overall_balance", "total_required"])
    );
    assert_eq!(
        180_000,
        json_i64(&body, &["data", "overall_balance", "total_paid"])
    );
    assert_eq!(
        0,
        json_i64(&body, &["data", "overall_balance", "total_outstanding"])
    );
    assert_eq!(
        30_000,
        json_i64(&body, &["data", "overall_balance", "total_credit"])
    );

    let body = get_ok(&test.app, &fixture.token, &player_receipts_uri(&fixture)).await;
    assert_eq!(180_000, json_i64(&body, &["data", "total_paid"]));
    assert_eq!(30_000, json_i64(&body, &["data", "total_credit"]));

    test.cleanup().await;
}

#[tokio::test]
async fn exact_payments_have_no_outstanding_or_credit() {
    let test = TestDb::new().await;
    let fixture = payment_fixture(&test, 100_000, 50_000).await;
    for (transaction_type, amount) in [
        (fixture.registration_type, 100_000),
        (fixture.shuttle_deposit_type, 50_000),
    ] {
        pay(&test, &fixture, transaction_type, amount).await;
    }

    let body = get_ok(&test.app, &fixture.token, &player_outstanding_uri(&fixture)).await;
    assert_eq!(0, json_i64(&body, &["data", "total_outstanding"]));
    assert_eq!(0, json_i64(&body, &["data", "total_credit"]));
    assert!(body["data"]["outstanding_items"]
        .as_array()
        .expect("outstanding items should be an array")
        .is_empty());

    let body = get_ok(&test.app, &fixture.token, &player_summary_uri(&fixture)).await;
    assert_eq!(
        0,
        json_i64(&body, &["data", "overall_balance", "total_outstanding"])
    );
    assert_eq!(
        0,
        json_i64(&body, &["data", "overall_balance", "total_credit"])
    );
    assert_eq!(
        "fully_paid",
        body["data"]["overall_balance"]["status"]
            .as_str()
            .expect("overall status should be a string")
    );

    test.cleanup().await;
}
