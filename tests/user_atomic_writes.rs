mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    roles, tournament_admins, user_roles, users,
};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, PaginatorTrait, QueryFilter, Statement,
};
use serde_json::json;
use uuid::Uuid;

async fn role_id(db: &sea_orm::DatabaseConnection, name: &str) -> i16 {
    roles::Entity::find()
        .filter(roles::Column::Name.eq(name))
        .one(db)
        .await
        .expect("failed to query role")
        .unwrap_or_else(|| panic!("role {name} missing"))
        .id
}

async fn execute(db: &sea_orm::DatabaseConnection, sql: &str) {
    db.execute(Statement::from_string(DbBackend::Postgres, sql))
        .await
        .expect("failed to execute trigger-management SQL");
}

async fn install_user_roles_failure(db: &sea_orm::DatabaseConnection) {
    execute(
        db,
        "CREATE OR REPLACE FUNCTION fail_ws02_user_role_insert() RETURNS trigger AS $$ BEGIN RAISE EXCEPTION 'forced user role failure'; END; $$ LANGUAGE plpgsql",
    )
    .await;
    execute(
        db,
        "CREATE TRIGGER ws02_fail_user_role_insert BEFORE INSERT ON user_roles FOR EACH ROW EXECUTE FUNCTION fail_ws02_user_role_insert()",
    )
    .await;
}

async fn drop_user_roles_failure(db: &sea_orm::DatabaseConnection) {
    execute(
        db,
        "DROP TRIGGER IF EXISTS ws02_fail_user_role_insert ON user_roles",
    )
    .await;
    execute(db, "DROP FUNCTION IF EXISTS fail_ws02_user_role_insert()").await;
}

async fn install_tournament_admins_failure(db: &sea_orm::DatabaseConnection) {
    execute(
        db,
        "CREATE OR REPLACE FUNCTION fail_ws02_tournament_admin_insert() RETURNS trigger AS $$ BEGIN RAISE EXCEPTION 'forced tournament admin failure'; END; $$ LANGUAGE plpgsql",
    )
    .await;
    execute(
        db,
        "CREATE TRIGGER ws02_fail_tournament_admin_insert BEFORE INSERT ON tournament_admins FOR EACH ROW EXECUTE FUNCTION fail_ws02_tournament_admin_insert()",
    )
    .await;
}

async fn drop_tournament_admins_failure(db: &sea_orm::DatabaseConnection) {
    execute(
        db,
        "DROP TRIGGER IF EXISTS ws02_fail_tournament_admin_insert ON tournament_admins",
    )
    .await;
    execute(
        db,
        "DROP FUNCTION IF EXISTS fail_ws02_tournament_admin_insert()",
    )
    .await;
}

async fn user_count_by_email(db: &sea_orm::DatabaseConnection, email: &str) -> u64 {
    users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .count(db)
        .await
        .expect("failed to count users")
}

async fn tournament_assignment_count(
    db: &sea_orm::DatabaseConnection,
    user_id: Uuid,
    tournament_id: Uuid,
) -> u64 {
    tournament_admins::Entity::find()
        .filter(tournament_admins::Column::UserId.eq(user_id))
        .filter(tournament_admins::Column::TournamentId.eq(tournament_id))
        .count(db)
        .await
        .expect("failed to count tournament assignments")
}

#[tokio::test]
async fn user_creation_rolls_back_user_when_role_assignment_fails() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let tournament = fixtures.tournament(None).await;
    let viewer_role = role_id(&test.db, "viewer").await;
    let email = "atomic-create@example.com";
    install_user_roles_failure(&test.db).await;

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        "/users",
        Some(&token),
        Some(json!({
            "name": "Atomic Create",
            "email": email,
            "password": "123456789012",
            "role_id": viewer_role,
            "tournament_ids": [tournament.id]
        })),
    )
    .await;

    assert_eq!(
        StatusCode::INTERNAL_SERVER_ERROR,
        status,
        "forced role failure should produce a generic server error: {body}"
    );
    assert!(
        !body.to_string().contains("fail_ws02_user_role_insert"),
        "server error leaked trigger details: {body}"
    );
    assert_eq!(
        0,
        user_count_by_email(&test.db, email).await,
        "failed role assignment left a partial user row"
    );

    drop_user_roles_failure(&test.db).await;
    test.cleanup().await;
}

#[tokio::test]
async fn user_creation_commits_user_role_and_tournament_assignment_together() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let tournament = fixtures.tournament(None).await;
    let admin_role = role_id(&test.db, "admin").await;
    let email = "atomic-success@example.com";

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        "/users",
        Some(&token),
        Some(json!({
            "name": "Atomic Success",
            "email": email,
            "password": "123456789012",
            "role_id": admin_role,
            "tournament_ids": [tournament.id]
        })),
    )
    .await;

    assert_eq!(StatusCode::OK, status, "atomic create failed: {body}");
    let user = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .one(&test.db)
        .await
        .expect("failed to load created user")
        .expect("created user missing");
    let role_assignment = user_roles::Entity::find()
        .filter(user_roles::Column::UserId.eq(user.id))
        .one(&test.db)
        .await
        .expect("failed to load role assignment")
        .expect("role assignment missing");
    assert_eq!(admin_role, role_assignment.role_id);
    assert_eq!(
        1,
        tournament_assignment_count(&test.db, user.id, tournament.id).await,
        "tournament-admin assignment missing after successful create"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn role_replacement_rolls_back_user_update_and_preserves_original_role() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let user = fixtures.user("admin").await;
    let original_name = user.name.clone();
    let admin_role = role_id(&test.db, "admin").await;
    let viewer_role = role_id(&test.db, "viewer").await;
    install_user_roles_failure(&test.db).await;

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &format!("/users/{}", user.id),
        Some(&token),
        Some(json!({
            "name": "Rolled Back Name",
            "role_id": viewer_role
        })),
    )
    .await;

    assert_eq!(
        StatusCode::INTERNAL_SERVER_ERROR,
        status,
        "forced role replacement failure should produce a generic server error: {body}"
    );
    let persisted_user = users::Entity::find_by_id(user.id)
        .one(&test.db)
        .await
        .expect("failed to reload user")
        .expect("user missing");
    assert_eq!(
        original_name, persisted_user.name,
        "failed role replacement left a partial user update"
    );
    let assignment = user_roles::Entity::find()
        .filter(user_roles::Column::UserId.eq(user.id))
        .one(&test.db)
        .await
        .expect("failed to reload role assignment")
        .expect("original role assignment missing");
    assert_eq!(
        admin_role, assignment.role_id,
        "failed role replacement did not preserve the original role"
    );

    drop_user_roles_failure(&test.db).await;
    test.cleanup().await;
}

#[tokio::test]
async fn tournament_admin_replacement_rolls_back_and_preserves_original_assignments() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let tournament1 = fixtures.tournament(None).await;
    let tournament2 = fixtures.tournament(None).await;
    let user = fixtures.user("admin").await;
    fixtures.tournament_admin(tournament1.id, user.id).await;
    install_tournament_admins_failure(&test.db).await;

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &format!("/users/{}", user.id),
        Some(&token),
        Some(json!({
            "tournament_ids": [tournament2.id]
        })),
    )
    .await;

    assert_eq!(
        StatusCode::INTERNAL_SERVER_ERROR,
        status,
        "forced tournament assignment failure should produce a generic server error: {body}"
    );
    assert_eq!(
        1,
        tournament_assignment_count(&test.db, user.id, tournament1.id).await,
        "failed tournament-admin replacement removed the original assignment"
    );
    assert_eq!(
        0,
        tournament_assignment_count(&test.db, user.id, tournament2.id).await,
        "failed tournament-admin replacement left the new assignment"
    );

    drop_tournament_admins_failure(&test.db).await;
    test.cleanup().await;
}

#[tokio::test]
async fn successful_update_replaces_role_and_tournament_assignments_together() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let tournament1 = fixtures.tournament(None).await;
    let tournament2 = fixtures.tournament(None).await;
    let user = fixtures.user("admin").await;
    fixtures.tournament_admin(tournament1.id, user.id).await;
    let viewer_role = role_id(&test.db, "viewer").await;

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &format!("/users/{}", user.id),
        Some(&token),
        Some(json!({
            "name": "Updated Atomically",
            "role_id": viewer_role,
            "tournament_ids": [tournament2.id]
        })),
    )
    .await;

    assert_eq!(StatusCode::OK, status, "atomic update failed: {body}");
    let assignment = user_roles::Entity::find()
        .filter(user_roles::Column::UserId.eq(user.id))
        .one(&test.db)
        .await
        .expect("failed to reload role assignment")
        .expect("role assignment missing");
    assert_eq!(viewer_role, assignment.role_id);
    assert_eq!(
        0,
        tournament_assignment_count(&test.db, user.id, tournament1.id).await
    );
    assert_eq!(
        1,
        tournament_assignment_count(&test.db, user.id, tournament2.id).await
    );

    test.cleanup().await;
}
