mod common;

use axum::http::StatusCode;
use axum::response::IntoResponse;
use badminton_tournament_api::error::AppError;
use badminton_tournament_api::infrastructure::database::entities::{
    phase, player_pairs, round, user_roles, users,
};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, DbBackend, IntoActiveModel, Set,
    Statement,
};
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
async fn unmapped_postgres_check_constraint_keeps_generic_validation_error() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let match_row = fixtures.match_(tournament.id, round.id, None, None).await;

    let mut invalid_match = match_row.into_active_model();
    invalid_match.winner_score = Set(Some(-1));
    let error = invalid_match
        .update(&test.db)
        .await
        .expect_err("negative score should violate the match numeric check");
    let error = AppError::from_db_err(error);

    assert_error_response(
        error,
        StatusCode::BAD_REQUEST,
        "Invalid request: Invalid data violates a database constraint",
        &["ck_match_numeric_values"],
    )
    .await;

    test.cleanup().await;
}

#[tokio::test]
async fn postgres_tournament_check_constraints_map_to_friendly_validation_errors() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);

    let financial_tournament = fixtures.tournament(None).await;
    let mut invalid_tournament = financial_tournament.into_active_model();
    invalid_tournament.registration_fee = Set(-1);
    let error = invalid_tournament
        .update(&test.db)
        .await
        .expect_err("negative registration fee should violate the tournament financial check");
    assert_error_response(
        AppError::from_db_err(error),
        StatusCode::BAD_REQUEST,
        "Invalid request: Financial amounts must be non-negative",
        &["ck_tournaments_financial_nonnegative"],
    )
    .await;

    let status_tournament = fixtures.tournament(None).await;
    let mut invalid_tournament = status_tournament.into_active_model();
    invalid_tournament.status = Set("bogus".to_string());
    let error = invalid_tournament
        .update(&test.db)
        .await
        .expect_err("invalid status should violate the tournament status check");
    assert_error_response(
        AppError::from_db_err(error),
        StatusCode::BAD_REQUEST,
        "Invalid request: Tournament status must be draft, active, or completed",
        &["ck_tournaments_status_valid"],
    )
    .await;

    let date_tournament = fixtures.tournament(None).await;
    let mut invalid_tournament = date_tournament.into_active_model();
    invalid_tournament.started_at = Set(Some(
        chrono::NaiveDate::from_ymd_opt(2026, 1, 7).expect("valid test date"),
    ));
    invalid_tournament.ended_at = Set(Some(
        chrono::NaiveDate::from_ymd_opt(2026, 1, 1).expect("valid test date"),
    ));
    let error = invalid_tournament
        .update(&test.db)
        .await
        .expect_err("reversed dates should violate the tournament date-order check");
    assert_error_response(
        AppError::from_db_err(error),
        StatusCode::BAD_REQUEST,
        "Invalid request: End date cannot be before start date",
        &["ck_tournaments_date_order"],
    )
    .await;

    test.cleanup().await;
}

#[tokio::test]
async fn postgres_duplicate_sequence_and_pair_constraints_map_to_conflict_errors() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = fixtures.tournament_with_pair(None).await;

    let error = player_pairs::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(fixture.tournament.id),
        player1_id: Set(fixture.pair.player1_id),
        player2_id: Set(fixture.pair.player2_id),
        status: Set("active".to_string()),
        notes: Set(None),
        created_at: Set(chrono::Utc::now().into()),
        updated_at: Set(chrono::Utc::now().into()),
        deleted_at: Set(None),
    }
    .insert(&test.db)
    .await
    .expect_err("duplicate live canonical pair should violate pair uniqueness");
    assert_error_response(
        AppError::from_db_err(error),
        StatusCode::CONFLICT,
        "A pair with these players already exists",
        &["uq_player_pairs_live_canonical"],
    )
    .await;

    insert_phase(&test.db, fixture.tournament.id, 1)
        .await
        .expect("failed to insert initial phase");
    let error = insert_phase(&test.db, fixture.tournament.id, 1)
        .await
        .expect_err("duplicate live phase sequence should violate phase uniqueness");
    assert_error_response(
        AppError::from_db_err(error),
        StatusCode::CONFLICT,
        "A phase with this sequence already exists",
        &["uq_phase_live_tournament_sequence"],
    )
    .await;

    let round_phase = insert_phase(&test.db, fixture.tournament.id, 2)
        .await
        .expect("failed to insert round parent phase");
    insert_round(&test.db, round_phase.id, 1)
        .await
        .expect("failed to insert initial round");
    let error = insert_round(&test.db, round_phase.id, 1)
        .await
        .expect_err("duplicate live round sequence should violate round uniqueness");
    assert_error_response(
        AppError::from_db_err(error),
        StatusCode::CONFLICT,
        "A round with this sequence already exists",
        &["uq_round_live_phase_sequence"],
    )
    .await;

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

async fn insert_phase(
    db: &DatabaseConnection,
    tournament_id: Uuid,
    sequence: i16,
) -> Result<phase::Model, sea_orm::DbErr> {
    phase::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        r#type: Set("group".to_string()),
        name: Set(format!("Phase {sequence}")),
        sequence: Set(sequence),
        deleted_at: Set(None),
        created_at: Set(chrono::Utc::now().into()),
        updated_at: Set(chrono::Utc::now().into()),
        second_place_slots: Set(None),
    }
    .insert(db)
    .await
}

async fn insert_round(
    db: &DatabaseConnection,
    phase_id: Uuid,
    sequence: i16,
) -> Result<round::Model, sea_orm::DbErr> {
    round::ActiveModel {
        id: Set(Uuid::new_v4()),
        phase_id: Set(phase_id),
        name: Set(format!("Round {sequence}")),
        sequence: Set(sequence),
        deleted_at: Set(None),
        created_at: Set(chrono::Utc::now().into()),
        updated_at: Set(chrono::Utc::now().into()),
    }
    .insert(db)
    .await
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

async fn assert_error_response(
    error: AppError,
    expected_status: StatusCode,
    expected_message: &str,
    forbidden_terms: &[&str],
) {
    assert_eq!(expected_message, error.to_string());
    let response = error.into_response();
    assert_eq!(expected_status, response.status());
    let body = response_body(response).await;

    assert!(body.contains(expected_message));
    for forbidden_term in forbidden_terms {
        assert!(
            !body.contains(forbidden_term),
            "response leaked raw constraint name {forbidden_term}: {body}"
        );
    }
    assert!(!body.contains("ck_"));
    assert!(!body.contains("uq_"));
    assert!(!body.contains("23505"));
    assert!(!body.contains("23514"));
    assert!(!body.contains("SQLSTATE"));
}
