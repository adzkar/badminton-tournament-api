mod common;

use axum::http::Method;
use axum::http::StatusCode;
use badminton_tournament_api::infrastructure::database::entities::tournaments;
use common::auth::{
    assert_authorization_matrix, assert_rejected_mutation_preserves_state, bearer_token, call_app,
    AuthorizationMatrixCase,
};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{EntityTrait, PaginatorTrait};
use serde_json::json;

#[tokio::test]
async fn disposable_database_app_and_fixtures_are_usable() {
    let test = TestDb::new().await;

    let (status, body) = call_app(&test.app, Method::GET, "/health", None, None).await;
    assert_eq!(StatusCode::OK, status, "health response: {body}");
    assert_eq!("ok", body["status"]);

    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let court = fixtures.court(fixture.tournament.id).await;
    let group = fixtures.group(fixture.tournament.id).await;
    fixtures.group_member(group.id, fixture.pair.id).await;
    fixtures.group_standing(group.id, fixture.pair.id).await;
    fixtures
        .match_(fixture.tournament.id, round.id, Some(fixture.pair.id), None)
        .await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    fixtures
        .transaction(
            fixture.tournament.id,
            fixture.player1.id,
            i32::from(registration_type),
            superadmin.id,
        )
        .await;
    fixtures
        .prize_rank(fixture.tournament.id, fixture.pair.id)
        .await;
    fixtures
        .second_place_ranking(fixture.tournament.id, fixture.pair.id, group.id)
        .await;
    fixtures
        .player_registration(fixture.tournament.id, fixture.player1.id)
        .await;
    assert_ne!(superadmin.id, assigned_admin.id);
    assert!(court.id != fixture.community.id);

    let (status, _) = call_app(&test.app, Method::GET, "/tournaments", None, None).await;
    assert_eq!(StatusCode::UNAUTHORIZED, status);

    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let (status, body) = call_app(&test.app, Method::GET, "/tournaments", Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "tournament list response: {body}");

    test.cleanup().await;
}

#[tokio::test]
async fn authorization_matrix_helper_checks_bodies_and_side_effects() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let tournament = fixtures.tournament(Some(superadmin.id)).await;
    let assigned_admin = fixtures.admin_for_tournament(tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let viewer = fixtures.viewer().await;

    let superadmin_token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let assigned_admin_token = bearer_token(assigned_admin.id, &assigned_admin.email, &["admin"]);
    let unassigned_admin_token =
        bearer_token(unassigned_admin.id, &unassigned_admin.email, &["admin"]);
    let viewer_token = bearer_token(viewer.id, &viewer.email, &["viewer"]);
    let payload = json!({
        "name": "Matrix Tournament",
        "registration_fee": 1000,
        "shuttle_deposit": 500,
        "shuttle_price": 100
    });

    let db = test.db.clone();
    let tournament_count_snapshot = move || {
        let db = db.clone();
        async move {
            tournaments::Entity::find()
                .count(&db)
                .await
                .expect("failed to count tournaments")
        }
    };

    assert_authorization_matrix(
        &test.app,
        Method::POST,
        "/tournaments",
        Some(payload.clone()),
        vec![
            AuthorizationMatrixCase::new("superadmin", Some(superadmin_token), StatusCode::OK)
                .body_assertion(|label, body| {
                    assert_eq!(
                        "superadmin", label,
                        "body assertion received wrong case label"
                    );
                    assert_eq!(
                        Some("Tournament created successfully"),
                        body["message"].as_str(),
                        "{label} returned unexpected success message"
                    );
                    assert_eq!(
                        Some("Matrix Tournament"),
                        body["data"]["name"].as_str(),
                        "{label} returned unexpected tournament name"
                    );
                })
                .expect_state_changed(),
            AuthorizationMatrixCase::new(
                "assigned admin",
                Some(assigned_admin_token),
                StatusCode::FORBIDDEN,
            )
            .exact_body(json!({"message": "Forbidden", "error": {}}))
            .expect_state_unchanged(),
            AuthorizationMatrixCase::new(
                "unassigned admin",
                Some(unassigned_admin_token),
                StatusCode::FORBIDDEN,
            )
            .exact_body(json!({"message": "Forbidden", "error": {}}))
            .expect_state_unchanged(),
            AuthorizationMatrixCase::new(
                "viewer",
                Some(viewer_token.clone()),
                StatusCode::FORBIDDEN,
            )
            .exact_body(json!({"message": "Forbidden", "error": {}}))
            .expect_state_unchanged(),
            AuthorizationMatrixCase::new("anonymous", None, StatusCode::UNAUTHORIZED)
                .exact_body(json!({"message": "Unauthorized", "error": {}}))
                .expect_state_unchanged(),
        ],
        tournament_count_snapshot,
    )
    .await;

    let db = test.db.clone();
    assert_rejected_mutation_preserves_state(
        &test.app,
        Method::POST,
        "/tournaments",
        Some(&viewer_token),
        payload,
        StatusCode::FORBIDDEN,
        move || {
            let db = db.clone();
            async move {
                tournaments::Entity::find()
                    .count(&db)
                    .await
                    .expect("failed to count tournaments")
            }
        },
    )
    .await;

    let final_count = tournaments::Entity::find()
        .count(&test.db)
        .await
        .expect("failed to count final tournaments");
    assert_eq!(2, final_count);

    test.cleanup().await;
}

#[tokio::test]
async fn disposable_schemas_isolate_parallel_tests() {
    let (first, second) = tokio::join!(TestDb::new(), TestDb::new());

    let mut fixtures = FixtureBuilder::new(&first.db);
    fixtures.tournament(None).await;

    let first_count = tournaments::Entity::find()
        .count(&first.db)
        .await
        .expect("failed to count first schema tournaments");
    let second_count = tournaments::Entity::find()
        .count(&second.db)
        .await
        .expect("failed to count second schema tournaments");

    assert_eq!(1, first_count);
    assert_eq!(0, second_count);

    tokio::join!(first.cleanup(), second.cleanup());
}
