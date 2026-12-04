mod common;

use axum::http::StatusCode;
use axum::response::IntoResponse;
use badminton_tournament_api::error::AppError;
use badminton_tournament_api::infrastructure::database::entities::{user_roles, users};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, ConnectionTrait, DbBackend, IntoActiveModel, Set, Statement};
use uuid::Uuid;

#[tokio::test]
async fn postgres_unique_constraint_maps_to_safe_domain_error() {
    let test = TestDb::new().await;
    let email = "duplicate-error-test@example.com";

    insert_user(&test, email).await;
    let error = insert_duplicate_user(&test, email).await;
    let error = AppError::from_db_err(error);

    assert!(matches!(error, AppError::EmailAlreadyTaken));
    let response = error.into_response();
    assert_eq!(StatusCode::CONFLICT, response.status());
    let body = response_body(response).await;
    assert!(body.contains("Email already taken"));
    assert!(!body.contains("users_email_key"));
    assert!(!body.contains(email));

    test.cleanup().await;
}

#[tokio::test]
async fn postgres_foreign_key_constraint_maps_to_safe_validation_error() {
    let test = TestDb::new().await;
    let user_id = insert_user(&test, "foreign-key-error-test@example.com").await;

    let error = user_roles::ActiveModel {
        user_id: Set(user_id),
        role_id: Set(32_767),
    }
    .insert(&test.db)
    .await
    .expect_err("missing role should violate the user_roles foreign key");
    let error = AppError::from_db_err(error);

    match error {
        AppError::BadRequest(message) => assert_eq!("Invalid role ID", message),
        other => panic!("expected invalid role error, got {other}"),
    }

    test.cleanup().await;
}

#[tokio::test]
async fn postgres_not_null_constraint_maps_to_safe_validation_error() {
    let test = TestDb::new().await;

    let error = test
        .db
        .execute(Statement::from_string(
            DbBackend::Postgres,
            "INSERT INTO users (id, name, email, password_hash, created_at, updated_at) VALUES ('00000000-0000-0000-0000-000000000001', 'No Email', NULL, 'hash', now(), now())",
        ))
        .await
        .expect_err("null email should violate the users table not-null constraint");
    let error = AppError::from_db_err(error);

    match error {
        AppError::BadRequest(message) => assert_eq!("Required field cannot be empty", message),
        other => panic!("expected required-field error, got {other}"),
    }

    test.cleanup().await;
}

#[tokio::test]
async fn postgres_check_constraint_maps_to_safe_validation_error() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;

    let mut invalid_tournament = tournament.into_active_model();
    invalid_tournament.registration_fee = Set(-1);
    let error = invalid_tournament
        .update(&test.db)
        .await
        .expect_err("negative registration fee should violate the tournament check");
    let error = AppError::from_db_err(error);

    match error {
        AppError::BadRequest(message) => {
            assert_eq!("Invalid data violates a database constraint", message)
        }
        other => panic!("expected check-constraint validation error, got {other}"),
    }

    test.cleanup().await;
}

#[tokio::test]
async fn unexpected_postgres_error_response_is_generic() {
    let test = TestDb::new().await;

    let error = test
        .db
        .execute(Statement::from_string(
            DbBackend::Postgres,
            "SELECT * FROM missing_error_hardening_table",
        ))
        .await
        .expect_err("missing table query should fail");
    let error = AppError::from_db_err(error);

    assert!(matches!(error, AppError::Database));
    let response = error.into_response();
    assert_eq!(StatusCode::INTERNAL_SERVER_ERROR, response.status());
    let body = response_body(response).await;
    assert!(body.contains("Database operation failed"));
    assert!(!body.contains("missing_error_hardening_table"));
    assert!(!body.contains("42P01"));
    assert!(!body.contains("relation"));

    test.cleanup().await;
}

async fn insert_user(test: &TestDb, email: &str) -> Uuid {
    user_model(email)
        .insert(&test.db)
        .await
        .expect("failed to insert initial user")
        .id
}

async fn insert_duplicate_user(test: &TestDb, email: &str) -> sea_orm::DbErr {
    user_model(email)
        .insert(&test.db)
        .await
        .expect_err("duplicate email should violate the users table unique constraint")
}

fn user_model(email: &str) -> users::ActiveModel {
    users::ActiveModel {
        id: Set(Uuid::new_v4()),
        name: Set("Error Hardening Test".to_string()),
        email: Set(email.to_string()),
        password_hash: Set("not-a-real-password-hash".to_string()),
        created_at: Set(chrono::Utc::now().into()),
        updated_at: Set(chrono::Utc::now().into()),
        deleted_at: Set(None),
    }
}

async fn response_body(response: axum::response::Response) -> String {
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should collect");
    String::from_utf8(body.to_vec()).expect("response body should be utf8")
}
