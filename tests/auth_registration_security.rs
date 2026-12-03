mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{roles, user_roles, users};
use badminton_tournament_api::infrastructure::database::superadmin_seed::{
    ensure_superadmin, SuperadminSeedError, SuperadminSeedOutcome,
};
use common::auth::call_app;
use common::test_db::TestDb;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, PaginatorTrait, QueryFilter, Statement,
};
use serde_json::json;

#[tokio::test]
async fn migrations_disable_and_anonymize_known_test_users() {
    let test = TestDb::new().await;
    let test_user_ids = vec![
        uuid::Uuid::parse_str("550e8400-e29b-41d4-a716-446655440001").unwrap(),
        uuid::Uuid::parse_str("550e8400-e29b-41d4-a716-446655440002").unwrap(),
        uuid::Uuid::parse_str("550e8400-e29b-41d4-a716-446655440003").unwrap(),
    ];

    let original_email_count = users::Entity::find()
        .filter(users::Column::Email.is_in([
            "superadmin@test.com",
            "admin@test.com",
            "viewer@test.com",
        ]))
        .count(&test.db)
        .await
        .expect("failed to count original test emails");
    assert_eq!(0, original_email_count);

    let known_hash_count = users::Entity::find()
        .filter(users::Column::PasswordHash.is_in([
            "$2b$12$CEMjrnpXl3zFMf6sqaWrHu.Y.YqfL.XB4rjXkjUp3CkEOr/jYs1MS",
            "$2b$12$yfVFSbaeIQp4vJSE4YPikOYxASnWn7fvqYBcFvM7VcnBZW5ifSBEe",
            "$2b$12$tDYezWl4b5sNvAFQZtHyd.904oZp8Em3swxGPyDRLGh8DS6k5lT2u",
        ]))
        .count(&test.db)
        .await
        .expect("failed to count known password hashes");
    assert_eq!(0, known_hash_count);

    let disabled_user_count = users::Entity::find()
        .filter(users::Column::Id.is_in(test_user_ids.clone()))
        .filter(users::Column::DeletedAt.is_not_null())
        .count(&test.db)
        .await
        .expect("failed to count disabled test users");
    assert_eq!(3, disabled_user_count);

    let role_assignment_count = user_roles::Entity::find()
        .filter(user_roles::Column::UserId.is_in(test_user_ids))
        .count(&test.db)
        .await
        .expect("failed to count test-user role assignments");
    assert_eq!(0, role_assignment_count);

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        "/auth/login",
        None,
        Some(json!({
            "email": "superadmin@test.com",
            "password": "superadmin123"
        })),
    )
    .await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "known test credentials unexpectedly authenticated: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn public_registration_is_disabled_and_creates_no_user() {
    let test = TestDb::new().await;
    let email = "self-service@example.com";
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        "/auth/register",
        None,
        Some(json!({
            "email": email,
            "password": "self-service-password-123",
            "name": "Self Service"
        })),
    )
    .await;

    assert_eq!(StatusCode::FORBIDDEN, status, "unexpected body: {body}");

    let created = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .one(&test.db)
        .await
        .expect("failed to query registered user");
    assert!(created.is_none(), "disabled registration created a user");

    test.cleanup().await;
}

#[tokio::test]
async fn explicit_superadmin_seed_rejects_weak_passwords_before_hashing() {
    let test = TestDb::new().await;

    let result = ensure_superadmin(
        &test.db,
        "weak-bootstrap@example.com",
        "short-pass",
        "Bootstrap Admin",
    )
    .await;

    assert!(matches!(result, Err(SuperadminSeedError::WeakPassword)));
    test.cleanup().await;
}

#[tokio::test]
async fn explicit_superadmin_seed_is_idempotent_and_assigns_named_role() {
    let test = TestDb::new().await;
    let email = "bootstrap@example.com";
    let password = "operator-chosen-password-123";
    let remapped_superadmin_role_id = 42i16;
    let role_update = test
        .db
        .execute(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE roles SET id = $1 WHERE name = $2",
            vec![remapped_superadmin_role_id.into(), "superadmin".into()],
        ))
        .await
        .expect("failed to remap superadmin role ID");
    assert_eq!(1, role_update.rows_affected());

    let first = ensure_superadmin(&test.db, email, password, "Bootstrap Admin")
        .await
        .expect("initial superadmin seed failed");
    assert_eq!(SuperadminSeedOutcome::Created, first);

    let user = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .one(&test.db)
        .await
        .expect("failed to query seeded user")
        .expect("seeded user missing");
    assert!(bcrypt::verify(password, &user.password_hash).expect("failed to verify password"));

    let superadmin_role = roles::Entity::find()
        .filter(roles::Column::Name.eq("superadmin"))
        .one(&test.db)
        .await
        .expect("failed to load superadmin role")
        .expect("superadmin role missing");
    assert_eq!(remapped_superadmin_role_id, superadmin_role.id);
    let assignment = user_roles::Entity::find_by_id((user.id, superadmin_role.id))
        .one(&test.db)
        .await
        .expect("failed to query role assignment");
    assert!(assignment.is_some(), "superadmin role was not assigned");

    let second = ensure_superadmin(&test.db, email, password, "Bootstrap Admin")
        .await
        .expect("idempotent superadmin seed failed");
    assert_eq!(SuperadminSeedOutcome::AlreadyPresent, second);

    let user_count = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .count(&test.db)
        .await
        .expect("failed to count seeded users");
    assert_eq!(1, user_count);

    test.cleanup().await;
}
