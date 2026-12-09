mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::transaction;
use chrono::{NaiveDate, TimeZone, Utc};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::prelude::DateTimeWithTimeZone;
use sea_orm::{ActiveModelTrait, Set};
use serde_json::Value;
use uuid::Uuid;

fn json_i64(value: &Value, path: &[&str]) -> i64 {
    let mut current = value;
    for segment in path {
        current = &current[*segment];
    }
    current
        .as_i64()
        .unwrap_or_else(|| panic!("expected numeric value at {}", path.join(".")))
}

fn fixed_created_at() -> DateTimeWithTimeZone {
    Utc.with_ymd_and_hms(2026, 1, 2, 12, 0, 0)
        .single()
        .expect("fixed timestamp should be valid")
        .into()
}

async fn insert_transaction_at(
    test: &TestDb,
    id: Uuid,
    tournament_id: Uuid,
    player_id: Uuid,
    transaction_type: i16,
    amount: i32,
    created_by: Uuid,
) -> transaction::Model {
    let timestamp = fixed_created_at();
    transaction::ActiveModel {
        id: Set(id),
        tournament_id: Set(tournament_id),
        player_id: Set(player_id),
        transaction_type: Set(transaction_type),
        payment_method: Set("cash".to_string()),
        amount: Set(amount),
        notes: Set(None),
        transacted_at: Set(NaiveDate::from_ymd_opt(2026, 1, 2).expect("valid date")),
        created_by: Set(created_by),
        created_at: Set(timestamp),
        updated_at: Set(timestamp),
        deleted_at: Set(None),
        prize_rank_id: Set(None),
    }
    .insert(&test.db)
    .await
    .expect("failed to insert transaction fixture")
}

#[tokio::test]
async fn same_timestamp_running_balances_use_deterministic_id_order_without_truncation() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    let first_id = Uuid::from_u128(1);
    let second_id = Uuid::from_u128(2);
    let third_id = Uuid::from_u128(3);
    for (id, amount) in [
        (third_id, 1_000_000_000),
        (first_id, 1_500_000_000),
        (second_id, 100_000_000),
    ] {
        insert_transaction_at(
            &test,
            id,
            fixture.tournament.id,
            fixture.player1.id,
            registration_type,
            amount,
            superadmin.id,
        )
        .await;
    }

    let list_uri = format!(
        "/tournaments/{}/transactions?page=1&page_size=10",
        fixture.tournament.id
    );
    let mut repeated_items = None;
    for attempt in 1..=2 {
        let (status, body) = call_app(&test.app, Method::GET, &list_uri, Some(&token), None).await;
        assert_eq!(StatusCode::OK, status, "attempt {attempt}: {body}");
        let items = body["data"]["items"]
            .as_array()
            .expect("transaction items should be an array")
            .clone();
        assert_eq!(3, items.len(), "attempt {attempt}: {items:?}");

        let returned_ids: Vec<Uuid> = items
            .iter()
            .map(|item| {
                Uuid::parse_str(
                    item["id"]
                        .as_str()
                        .expect("transaction id should be a string"),
                )
                .expect("transaction id should be a uuid")
            })
            .collect();
        assert_eq!(
            vec![first_id, second_id, third_id],
            returned_ids,
            "attempt {attempt} did not use id ordering"
        );

        let expected_balances = [1_500_000_000_i64, 1_600_000_000, 2_600_000_000];
        for (item, expected_balance) in items.iter().zip(expected_balances) {
            assert_eq!(
                expected_balance,
                json_i64(item, &["running_balance"]),
                "attempt {attempt} produced a truncated or misordered running balance"
            );
        }
        assert!(
            expected_balances[2] > i64::from(i32::MAX),
            "test fixture must exceed the 32-bit integer range"
        );

        if let Some(previous) = &repeated_items {
            assert_eq!(
                previous, &items,
                "identical queries returned different ordering"
            );
        } else {
            repeated_items = Some(items);
        }
    }

    let detail_uri = format!(
        "/tournaments/{}/transactions/{}",
        fixture.tournament.id, third_id
    );
    let (status, body) = call_app(&test.app, Method::GET, &detail_uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(
        2_600_000_000_i64,
        json_i64(&body, &["data", "running_balance"])
    );

    test.cleanup().await;
}

#[tokio::test]
async fn billing_payment_totals_above_i32_max_are_not_truncated() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    for amount in [1_500_000_000, 1_000_000_000] {
        fixtures
            .transaction_with_amount(
                fixture.tournament.id,
                fixture.player1.id,
                registration_type,
                amount,
                superadmin.id,
            )
            .await;
    }
    let expected_total = 2_500_000_000_i64;
    assert!(expected_total > i64::from(i32::MAX));

    let receipts_uri = format!(
        "/tournaments/{}/billing/players/{}/receipts",
        fixture.tournament.id, fixture.player1.id
    );
    let (status, body) = call_app(&test.app, Method::GET, &receipts_uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(expected_total, json_i64(&body, &["data", "total_paid"]));

    let player_summary_uri = format!(
        "/tournaments/{}/billing/players/{}/summary",
        fixture.tournament.id, fixture.player1.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &player_summary_uri,
        Some(&token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(
        expected_total,
        json_i64(&body, &["data", "registration_fee", "paid"])
    );

    let community_summary_uri = format!(
        "/tournaments/{}/billing/communities/{}/summary",
        fixture.tournament.id, fixture.community.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &community_summary_uri,
        Some(&token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(
        expected_total,
        json_i64(
            &body,
            &["data", "summary", "registration_fees", "total_paid"]
        )
    );

    test.cleanup().await;
}
