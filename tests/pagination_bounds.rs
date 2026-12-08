mod common;

use axum::http::{Method, StatusCode};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use serde_json::Value;

fn item_ids(body: &Value) -> Vec<String> {
    body["data"]["items"]
        .as_array()
        .expect("items missing")
        .iter()
        .map(|item| item["id"].as_str().expect("item id missing").to_string())
        .collect()
}

/// Encodes the shared repository pagination contract (`page.max(1)` and
/// `page_size.clamp(1, 100)`) on a representative tournament-scoped list.
#[tokio::test]
async fn page_size_is_capped_and_page_zero_and_past_end_pages_are_deterministic() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    for _ in 0..101 {
        fixtures.court(tournament.id).await;
    }
    let base = format!("/tournaments/{}/courts", tournament.id);
    let get = |query: &str| {
        let uri = format!("{base}?{query}");
        let app = test.app.clone();
        let token = token.clone();
        async move {
            let (status, body) = call_app(&app, Method::GET, &uri, Some(&token), None).await;
            assert_eq!(StatusCode::OK, status, "list failed for {uri}: {body}");
            body
        }
    };

    let oversized = get("page=1&page_size=1000").await;
    assert_eq!(100, item_ids(&oversized).len(), "page_size must cap at 100");
    assert_eq!(101, oversized["data"]["total"].as_i64().unwrap());

    let second_capped_page = get("page=2&page_size=1000").await;
    assert_eq!(1, item_ids(&second_capped_page).len());

    let zero_size = get("page=1&page_size=0").await;
    assert_eq!(1, item_ids(&zero_size).len(), "page_size=0 must clamp to 1");

    let page_zero = get("page=0&page_size=5").await;
    let page_one = get("page=1&page_size=5").await;
    assert_eq!(
        item_ids(&page_one),
        item_ids(&page_zero),
        "page=0 must behave as page=1"
    );

    let past_end = get("page=50&page_size=5").await;
    assert!(
        item_ids(&past_end).is_empty(),
        "past-end page must be empty"
    );
    assert_eq!(101, past_end["data"]["total"].as_i64().unwrap());

    test.cleanup().await;
}

/// List metadata reports the effective `page`/`limit`, not the raw request.
#[tokio::test]
async fn list_metadata_reports_effective_page_and_limit() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);

    let admin_route = format!("/tournaments/{}/courts", tournament.id);
    let public_route = format!("/public/tournaments/{}/courts", tournament.id);

    for (route, token) in [(admin_route, Some(token.as_str())), (public_route, None)] {
        for (query, expected_page, expected_limit) in [
            ("page=0&page_size=1000", 1, 100),
            ("page=1&page_size=18446744073709551615", 1, 100),
            ("page=9223372036854775808&page_size=1", i64::MAX, 1),
        ] {
            let uri = format!("{route}?{query}");
            let (status, body) = call_app(&test.app, Method::GET, &uri, token, None).await;
            assert_eq!(StatusCode::OK, status, "list failed for {uri}: {body}");
            assert_eq!(
                Some(expected_page),
                body["data"]["page"].as_i64(),
                "{uri}: {body}"
            );
            assert_eq!(
                Some(expected_limit),
                body["data"]["limit"].as_i64(),
                "{uri}: {body}"
            );
        }
    }

    test.cleanup().await;
}
