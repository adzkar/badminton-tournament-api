//! #99: `second_place_slots` is exposed on every phase read/write response.

mod common;

use axum::http::{Method, StatusCode};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use serde_json::json;

#[tokio::test]
async fn second_place_slots_round_trips_through_phase_responses() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let base = format!("/tournaments/{}/phases", tournament.id);

    // Create: unset value is serialized as null (key present).
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &base,
        Some(&token),
        Some(json!({"phase_type": "group", "name": "Groups", "sequence": 1})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert!(
        body["data"]
            .as_object()
            .unwrap()
            .contains_key("second_place_slots"),
        "{body}"
    );
    assert!(body["data"]["second_place_slots"].is_null(), "{body}");
    let id = body["data"]["id"].as_str().unwrap().to_string();
    let uri = format!("{base}/{id}");

    // Update: PUT value is echoed, then readable via GET and list.
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &uri,
        Some(&token),
        Some(json!({"second_place_slots": 3})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(json!(3), body["data"]["second_place_slots"], "{body}");

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &uri,
        Some(&token),
        Some(json!({"second_place_slots": null})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(json!(3), body["data"]["second_place_slots"], "{body}");

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &uri,
        Some(&token),
        Some(json!({"name": "Groups"})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(json!(3), body["data"]["second_place_slots"], "{body}");

    let (status, body) = call_app(&test.app, Method::GET, &uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(json!(3), body["data"]["second_place_slots"], "{body}");

    let (status, body) = call_app(&test.app, Method::GET, &base, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let items = body["data"]["items"].as_array().unwrap();
    assert_eq!(json!(3), items[0]["second_place_slots"], "{body}");

    // Restore after soft-delete keeps the stored value.
    let (status, body) = call_app(&test.app, Method::DELETE, &uri, Some(&token), None).await;
    assert!(status.is_success(), "{body}");
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{uri}/restore"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(json!(3), body["data"]["second_place_slots"], "{body}");

    test.cleanup().await;
}
