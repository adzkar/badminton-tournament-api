mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{roles, users};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set};
use serde_json::{json, Value};

#[tokio::test]
async fn superadmin_user_creation_enforces_the_password_policy() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let viewer_role = roles::Entity::find()
        .filter(roles::Column::Name.eq("viewer"))
        .one(&test.db)
        .await
        .expect("failed to load viewer role")
        .expect("viewer role missing");

    for (index, weak_password) in ["12345678901", "            "].iter().enumerate() {
        let email = format!("weak-password-{index}@example.com");
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            "/users",
            Some(&token),
            Some(create_user_payload(&email, weak_password, viewer_role.id)),
        )
        .await;

        assert_eq!(
            StatusCode::BAD_REQUEST,
            status,
            "weak password was accepted: {body}"
        );
        assert!(
            !body.to_string().contains(weak_password),
            "password validation error echoed the password: {body}"
        );
        let created = users::Entity::find()
            .filter(users::Column::Email.eq(&email))
            .one(&test.db)
            .await
            .expect("failed to query weak-password user");
        assert!(created.is_none(), "weak-password request created a user");
    }

    test.cleanup().await;
}

#[tokio::test]
async fn exactly_twelve_character_password_can_create_and_login() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let viewer_role = roles::Entity::find()
        .filter(roles::Column::Name.eq("viewer"))
        .one(&test.db)
        .await
        .expect("failed to load viewer role")
        .expect("viewer role missing");
    let email = "twelve-chars@example.com";
    let password = "123456789012";

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        "/users",
        Some(&token),
        Some(create_user_payload(email, password, viewer_role.id)),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "boundary-valid password was rejected: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        "/auth/login",
        None,
        Some(json!({
            "email": email,
            "password": password
        })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "created user could not log in: {body}"
    );
    assert_eq!(
        "viewer",
        body["data"]["user"]["roles"][0]
            .as_str()
            .expect("login response should include a role")
    );

    test.cleanup().await;
}

#[tokio::test]
async fn soft_deleted_user_credentials_are_rejected_generically() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let viewer = fixtures.viewer().await;
    let email = viewer.email.clone();

    let mut deleted_user = viewer.into_active_model();
    deleted_user.deleted_at = Set(Some(Utc::now().into()));
    deleted_user.updated_at = Set(Utc::now().into());
    deleted_user
        .update(&test.db)
        .await
        .expect("failed to soft-delete test user");

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        "/auth/login",
        None,
        Some(json!({
            "email": email,
            "password": common::builders::TEST_PASSWORD
        })),
    )
    .await;

    assert_eq!(StatusCode::UNAUTHORIZED, status);
    assert_eq!(
        "Invalid credentials",
        body["message"]
            .as_str()
            .expect("message should be a string"),
        "soft-deleted user login should use the generic response: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn unknown_email_and_wrong_password_return_the_same_response() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let viewer = fixtures.viewer().await;
    let password_guess = "incorrect-password";

    let (existing_status, existing_body) = call_app(
        &test.app,
        Method::POST,
        "/auth/login",
        None,
        Some(json!({
            "email": viewer.email,
            "password": password_guess
        })),
    )
    .await;
    let (missing_status, missing_body) = call_app(
        &test.app,
        Method::POST,
        "/auth/login",
        None,
        Some(json!({
            "email": "missing-account@example.com",
            "password": password_guess
        })),
    )
    .await;

    assert_eq!(StatusCode::UNAUTHORIZED, existing_status);
    assert_eq!(StatusCode::UNAUTHORIZED, missing_status);
    assert_eq!(
        existing_body, missing_body,
        "login responses distinguish existing and missing accounts"
    );
    assert!(!missing_body
        .to_string()
        .contains("missing-account@example.com"));

    test.cleanup().await;
}

fn create_user_payload(email: &str, password: &str, role_id: i16) -> Value {
    json!({
        "name": "Password Policy Test User",
        "email": email,
        "password": password,
        "role_id": role_id
    })
}
