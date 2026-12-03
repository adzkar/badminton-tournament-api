mod common;

use axum::http::Method;
use axum::http::StatusCode;
use badminton_tournament_api::infrastructure::database::entities::tournaments;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{EntityTrait, PaginatorTrait};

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
