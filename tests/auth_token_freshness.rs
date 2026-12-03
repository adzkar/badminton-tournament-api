mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{roles, user_roles};
use badminton_tournament_api::services::auth_service::Claims;
use chrono::{Duration, Utc};
use common::auth::{bearer_token, call_app};
use common::builders::{FixtureBuilder, TEST_PASSWORD};
use common::test_db::{TestDb, TEST_JWT_SECRET};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, QueryFilter,
    Set,
};
use uuid::Uuid;

#[tokio::test]
async fn login_issues_a_24_hour_token_that_authenticates_successfully() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let login_started_at = Utc::now().timestamp();

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        "/auth/login",
        None,
        Some(serde_json::json!({
            "email": superadmin.email,
            "password": TEST_PASSWORD
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "login failed: {body}");
    let login_completed_at = Utc::now().timestamp();
    let token = body["data"]["token"]
        .as_str()
        .expect("login response should contain a token");

    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(TEST_JWT_SECRET.as_bytes()),
        &Validation::default(),
    )
    .expect("issued token should decode");
    let expiry = token_data.claims.exp as i64;
    let expected_min = login_started_at + 24 * 60 * 60 - 1;
    let expected_max = login_completed_at + 24 * 60 * 60 + 1;
    assert!(
        (expected_min..=expected_max).contains(&expiry),
        "token expiry should remain approximately 24 hours after issuance, got {expiry} outside {expected_min}..={expected_max}"
    );

    let (status, body) = call_app(&test.app, Method::GET, "/roles", Some(token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "issued token should authenticate with fresh roles: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn embedded_role_claims_are_replaced_with_current_database_roles() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);

    let viewer = fixtures.viewer().await;
    let forged_token = bearer_token(viewer.id, &viewer.email, &["superadmin"]);
    let (status, body) =
        call_app(&test.app, Method::GET, "/roles", Some(&forged_token), None).await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "stale elevated claims must not grant access: {body}"
    );

    let superadmin = fixtures.superadmin().await;
    let stale_low_privilege_token = bearer_token(superadmin.id, &superadmin.email, &[]);
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        "/roles",
        Some(&stale_low_privilege_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "fresh database roles must authorize a promoted user: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn demotion_takes_effect_on_the_next_authenticated_request() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let admin = fixtures.unassigned_admin().await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);

    let (status, body) = call_app(
        &test.app,
        Method::GET,
        "/transaction-types",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "initial admin request should succeed: {body}"
    );

    replace_user_role(&test.db, admin.id, "viewer").await;

    let (status, body) = call_app(
        &test.app,
        Method::GET,
        "/transaction-types",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "demoted user's old token must lose access immediately: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn soft_deleting_a_user_invalidates_their_existing_token() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    let (status, body) = call_app(&test.app, Method::GET, "/roles", Some(&token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "initial active-user request should succeed: {body}"
    );

    let mut deleted_user = superadmin.into_active_model();
    deleted_user.deleted_at = Set(Some(Utc::now().into()));
    deleted_user.updated_at = Set(Utc::now().into());
    deleted_user
        .update(&test.db)
        .await
        .expect("failed to soft-delete test user");

    let (status, body) = call_app(&test.app, Method::GET, "/roles", Some(&token), None).await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "soft-deleted user's token must be rejected: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn malformed_and_nonexistent_token_subjects_are_rejected() {
    let test = TestDb::new().await;

    let malformed_token = token_with_subject("not-a-uuid");
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        "/roles",
        Some(&malformed_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "malformed subject must be rejected: {body}"
    );

    let missing_user_token = bearer_token(Uuid::new_v4(), "missing@example.com", &["superadmin"]);
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        "/roles",
        Some(&missing_user_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "nonexistent subject must be rejected: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn expired_and_wrongly_signed_tokens_are_rejected() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;

    let expired_claims = Claims {
        sub: superadmin.id.to_string(),
        email: superadmin.email.clone(),
        roles: vec!["superadmin".to_string()],
        exp: (Utc::now() - Duration::hours(1)).timestamp() as usize,
    };
    let expired_token = encode(
        &Header::default(),
        &expired_claims,
        &EncodingKey::from_secret(TEST_JWT_SECRET.as_bytes()),
    )
    .expect("failed to mint expired test JWT");
    let (status, body) =
        call_app(&test.app, Method::GET, "/roles", Some(&expired_token), None).await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "expired token must be rejected: {body}"
    );

    let wrongly_signed_token = encode(
        &Header::default(),
        &Claims {
            sub: superadmin.id.to_string(),
            email: superadmin.email.clone(),
            roles: vec!["superadmin".to_string()],
            exp: (Utc::now() + Duration::hours(1)).timestamp() as usize,
        },
        &EncodingKey::from_secret(b"wrong-test-signing-secret-with-32-bytes"),
    )
    .expect("failed to mint wrongly signed test JWT");
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        "/roles",
        Some(&wrongly_signed_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "wrongly signed token must be rejected: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn logout_does_not_revoke_the_current_stateless_token() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        "/auth/logout",
        Some(&token),
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "logout failed: {body}");

    let (status, body) = call_app(&test.app, Method::GET, "/roles", Some(&token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "documented DG-12 semantic logout must not revoke the token: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn profile_response_reflects_current_user_and_role_state() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let user = fixtures.viewer().await;
    let user_id = user.id;
    let token = bearer_token(user_id, &user.email, &["viewer"]);
    let updated_email = format!("updated-{}", user.email);

    let mut updated_user = user.into_active_model();
    updated_user.email = Set(updated_email.clone());
    updated_user.updated_at = Set(Utc::now().into());
    updated_user
        .update(&test.db)
        .await
        .expect("failed to update test user email");
    replace_user_role(&test.db, user_id, "admin").await;

    let (status, body) =
        call_app(&test.app, Method::GET, "/auth/profile", Some(&token), None).await;

    assert_eq!(StatusCode::OK, status, "unexpected response: {body}");
    assert_eq!(updated_email, body["data"]["email"]);
    assert!(
        body["data"]["roles"]
            .as_array()
            .expect("roles should be an array")
            .iter()
            .any(|role| role == "admin"),
        "fresh admin role missing from profile: {body}"
    );

    test.cleanup().await;
}

async fn replace_user_role(db: &DatabaseConnection, user_id: Uuid, role_name: &str) {
    user_roles::Entity::delete_many()
        .filter(user_roles::Column::UserId.eq(user_id))
        .exec(db)
        .await
        .expect("failed to remove existing roles");
    let role = roles::Entity::find()
        .filter(roles::Column::Name.eq(role_name))
        .one(db)
        .await
        .expect("failed to load role")
        .unwrap_or_else(|| panic!("seeded role {role_name} missing"));

    user_roles::ActiveModel {
        user_id: Set(user_id),
        role_id: Set(role.id),
    }
    .insert(db)
    .await
    .expect("failed to assign replacement role");
}

fn token_with_subject(subject: &str) -> String {
    let claims = Claims {
        sub: subject.to_string(),
        email: "subject@example.com".to_string(),
        roles: vec!["superadmin".to_string()],
        exp: (Utc::now() + Duration::hours(1)).timestamp() as usize,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(TEST_JWT_SECRET.as_bytes()),
    )
    .expect("failed to mint test JWT")
}
