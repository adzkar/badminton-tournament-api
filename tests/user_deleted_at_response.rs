//! #98: `deleted_at` is exposed on every user response.

mod common;

use axum::http::{Method, StatusCode};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use serde_json::Value;

fn find<'a>(items: &'a [Value], id: &str) -> &'a Value {
    items
        .iter()
        .find(|item| item["id"] == id)
        .unwrap_or_else(|| panic!("user {id} missing from list"))
}

#[tokio::test]
async fn deleted_at_distinguishes_deleted_users_and_restore_clears_it() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let target = fixtures.viewer().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let target_id = target.id.to_string();
    let uri = format!("/users/{target_id}");

    // Active user: key present and null on GET.
    let (status, body) = call_app(&test.app, Method::GET, &uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert!(
        body["data"].as_object().unwrap().contains_key("deleted_at"),
        "{body}"
    );
    assert!(body["data"]["deleted_at"].is_null(), "{body}");

    let (status, body) = call_app(&test.app, Method::DELETE, &uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "{body}");

    // include_deleted=true distinguishes deleted from active users.
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        "/users?include_deleted=true&page_size=100",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let items = body["data"]["items"].as_array().unwrap();
    assert!(
        find(items, &target_id)["deleted_at"].is_string(),
        "deleted user must carry deleted_at: {body}"
    );
    assert!(
        find(items, &superadmin.id.to_string())["deleted_at"].is_null(),
        "active user must have null deleted_at: {body}"
    );

    // Restore returns deleted_at null.
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{uri}/restore"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert!(body["data"]["deleted_at"].is_null(), "{body}");

    test.cleanup().await;
}
