mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    communities, courts, phase as phase_entity, player_pairs, player_registration, players, round,
    tournaments, users,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set};
use serde_json::json;
use uuid::Uuid;

fn admin_token(user: &users::Model) -> String {
    bearer_token(user.id, &user.email, &["admin"])
}

fn superadmin_token(user: &users::Model) -> String {
    bearer_token(user.id, &user.email, &["superadmin"])
}

async fn soft_delete_player(db: &sea_orm::DatabaseConnection, model: players::Model) {
    let active = players::ActiveModel {
        id: Set(model.id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    };
    active
        .update(db)
        .await
        .expect("failed to soft-delete player");
}

async fn soft_delete_pair(db: &sea_orm::DatabaseConnection, model: player_pairs::Model) {
    let active = player_pairs::ActiveModel {
        id: Set(model.id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    };
    active.update(db).await.expect("failed to soft-delete pair");
}

async fn soft_delete_community(db: &sea_orm::DatabaseConnection, model: communities::Model) {
    let active = communities::ActiveModel {
        id: Set(model.id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    };
    active
        .update(db)
        .await
        .expect("failed to soft-delete community");
}

async fn soft_delete_court(db: &sea_orm::DatabaseConnection, model: courts::Model) {
    let active = courts::ActiveModel {
        id: Set(model.id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    };
    active
        .update(db)
        .await
        .expect("failed to soft-delete court");
}

async fn soft_delete_round(db: &sea_orm::DatabaseConnection, model: round::Model) {
    let active = round::ActiveModel {
        id: Set(model.id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    };
    active
        .update(db)
        .await
        .expect("failed to soft-delete round");
}

async fn soft_delete_phase(db: &sea_orm::DatabaseConnection, model: phase_entity::Model) {
    let active = phase_entity::ActiveModel {
        id: Set(model.id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    };
    active
        .update(db)
        .await
        .expect("failed to soft-delete phase");
}

async fn soft_delete_tournament(db: &sea_orm::DatabaseConnection, model: tournaments::Model) {
    let active = tournaments::ActiveModel {
        id: Set(model.id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    };
    active
        .update(db)
        .await
        .expect("failed to soft-delete tournament");
}

async fn registration_for(
    db: &sea_orm::DatabaseConnection,
    player_id: Uuid,
) -> Option<player_registration::Model> {
    player_registration::Entity::find()
        .filter(player_registration::Column::PlayerId.eq(player_id))
        .one(db)
        .await
        .expect("failed to load registration")
}

#[tokio::test]
async fn public_viewer_read_surface_is_unauthenticated_and_minimized() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    fixtures.court(fixture.tournament.id).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let group = fixtures.group(fixture.tournament.id).await;
    fixtures.group_member(group.id, fixture.pair.id).await;
    fixtures.group_standing(group.id, fixture.pair.id).await;
    let match_ = fixtures
        .match_(fixture.tournament.id, round.id, Some(fixture.pair.id), None)
        .await;
    fixtures
        .second_place_ranking(fixture.tournament.id, fixture.pair.id, group.id)
        .await;
    let other_tournament = fixtures.tournament(Some(superadmin.id)).await;

    let read_paths = [
        format!("/public/tournaments/{}", fixture.tournament.id),
        format!("/public/tournaments/{}/communities", fixture.tournament.id),
        format!("/public/tournaments/{}/courts", fixture.tournament.id),
        format!("/public/tournaments/{}/players", fixture.tournament.id),
        format!("/public/tournaments/{}/player-pairs", fixture.tournament.id),
        format!("/public/tournaments/{}/groups", fixture.tournament.id),
        format!("/public/tournaments/{}/phases", fixture.tournament.id),
        format!("/public/phases/{}/rounds", phase.id),
        format!("/public/tournaments/{}/matches", fixture.tournament.id),
        format!(
            "/public/tournaments/{}/matches/{}",
            fixture.tournament.id, match_.id
        ),
        format!(
            "/public/tournaments/{}/groups/{}/standings",
            fixture.tournament.id, group.id
        ),
        format!(
            "/public/tournaments/{}/groups/standings",
            fixture.tournament.id
        ),
        format!(
            "/public/tournaments/{}/second-place-rankings",
            fixture.tournament.id
        ),
        format!(
            "/public/tournaments/{}/player-registrations/{}",
            fixture.tournament.id, fixture.player1.id
        ),
    ];

    for path in &read_paths {
        let (status, body) = call_app(&test.app, Method::GET, path, None, None).await;
        assert_eq!(StatusCode::OK, status, "public read {path} failed: {body}");
    }

    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &format!(
            "/public/tournaments/{}/matches?status=not-a-status",
            fixture.tournament.id
        ),
        None,
        None,
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "invalid public match status did not fail: {body}"
    );

    let (_, tournament_body) = call_app(
        &test.app,
        Method::GET,
        &format!("/public/tournaments/{}", fixture.tournament.id),
        None,
        None,
    )
    .await;
    assert!(tournament_body["data"].get("registration_fee").is_none());
    assert!(tournament_body["data"].get("shuttle_deposit").is_none());
    assert!(tournament_body["data"].get("created_by").is_none());
    assert_eq!(
        fixture.tournament.id.to_string(),
        tournament_body["data"]["id"]
    );

    let (_, players_body) = call_app(
        &test.app,
        Method::GET,
        &format!("/public/tournaments/{}/players", fixture.tournament.id),
        None,
        None,
    )
    .await;
    let public_player = players_body["data"]["items"]
        .as_array()
        .expect("players items must be an array")
        .first()
        .expect("public player list must not be empty");
    assert!(public_player.get("phone").is_none());
    assert!(public_player.get("created_at").is_none());
    assert!(public_player.get("registration").is_none());

    let (_, pairs_body) = call_app(
        &test.app,
        Method::GET,
        &format!("/public/tournaments/{}/player-pairs", fixture.tournament.id),
        None,
        None,
    )
    .await;
    let public_pair = pairs_body["data"]["items"]
        .as_array()
        .expect("pairs items must be an array")
        .first()
        .expect("public pair list must not be empty");
    assert!(public_pair.get("notes").is_none());
    assert!(public_pair.get("created_at").is_none());
    assert!(public_pair.get("player1").is_some());
    assert!(public_pair["player1"].get("registration").is_none());

    let (_, matches_body) = call_app(
        &test.app,
        Method::GET,
        &format!("/public/tournaments/{}/matches", fixture.tournament.id),
        None,
        None,
    )
    .await;
    let public_match = matches_body["data"]["items"]
        .as_array()
        .expect("matches items must be an array")
        .first()
        .expect("public match list must not be empty");
    assert!(public_match.get("created_at").is_none());
    assert!(public_match.get("updated_at").is_none());
    assert!(public_match.get("walkover_reason").is_none());
    assert_eq!(fixture.pair.id.to_string(), public_match["pair_a"]["id"]);

    let (_, group_standings_body) = call_app(
        &test.app,
        Method::GET,
        &format!(
            "/public/tournaments/{}/groups/{}/standings",
            fixture.tournament.id, group.id
        ),
        None,
        None,
    )
    .await;
    let group_standing = group_standings_body["data"]
        .as_array()
        .expect("group standings data must be an array")
        .first()
        .expect("public group standings must not be empty");
    assert!(group_standing.get("updated_at").is_none());
    assert_eq!(group.id.to_string(), group_standing["group_id"]);

    let (_, rankings_body) = call_app(
        &test.app,
        Method::GET,
        &format!(
            "/public/tournaments/{}/second-place-rankings",
            fixture.tournament.id
        ),
        None,
        None,
    )
    .await;
    let ranking = rankings_body["data"]
        .as_array()
        .expect("rankings data must be an array")
        .first()
        .expect("public ranking list must not be empty");
    assert!(ranking.get("updated_at").is_none());
    assert!(ranking.get("tournament_id").is_none());
    assert_eq!(fixture.pair.id.to_string(), ranking["pair_id"]);

    let wrong_tournament_id = other_tournament.id;
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &format!(
            "/public/tournaments/{}/matches/{}",
            wrong_tournament_id, match_.id
        ),
        None,
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "cross-tournament public match detail did not return a uniform 404: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &format!(
            "/public/tournaments/{}/player-registrations/{}",
            wrong_tournament_id, fixture.player1.id
        ),
        None,
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "cross-tournament public QR detail did not return a uniform 404: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &format!(
            "/public/tournaments/{}/groups/{}/standings",
            wrong_tournament_id, group.id
        ),
        None,
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "cross-tournament public group standings did not return a uniform 404: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn public_lists_never_include_soft_deleted_rows() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let court = fixtures.court(fixture.tournament.id).await;

    soft_delete_player(&test.db, fixture.player1.clone()).await;
    soft_delete_player(&test.db, fixture.player2.clone()).await;
    soft_delete_pair(&test.db, fixture.pair.clone()).await;
    soft_delete_community(&test.db, fixture.community.clone()).await;
    soft_delete_court(&test.db, court.clone()).await;

    let cases = [
        (
            format!(
                "/public/tournaments/{}/players?include_deleted=true",
                fixture.tournament.id
            ),
            fixture.player1.id,
        ),
        (
            format!(
                "/public/tournaments/{}/player-pairs?include_deleted=true",
                fixture.tournament.id
            ),
            fixture.pair.id,
        ),
        (
            format!(
                "/public/tournaments/{}/communities?include_deleted=true",
                fixture.tournament.id
            ),
            fixture.community.id,
        ),
        (
            format!(
                "/public/tournaments/{}/courts?include_deleted=true",
                fixture.tournament.id
            ),
            court.id,
        ),
    ];

    for (uri, deleted_id) in cases {
        let (status, body) = call_app(&test.app, Method::GET, &uri, None, None).await;
        assert_eq!(StatusCode::OK, status, "public list failed: {body}");
        let items = body["data"]["items"]
            .as_array()
            .expect("list items must be an array");
        assert!(
            !items
                .iter()
                .any(|item| item["id"] == deleted_id.to_string()),
            "soft-deleted row exposed by {uri}: {body}"
        );
    }

    test.cleanup().await;
}

#[tokio::test]
async fn unprefixed_admin_surface_remains_protected_and_full() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let group = fixtures.group(fixture.tournament.id).await;
    fixtures
        .second_place_ranking(fixture.tournament.id, fixture.pair.id, group.id)
        .await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let assigned_token = admin_token(&assigned_admin);
    let unassigned_token = admin_token(&unassigned_admin);

    let players_uri = format!("/tournaments/{}/players", fixture.tournament.id);
    let (status, body) = call_app(&test.app, Method::GET, &players_uri, None, None).await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "unprefixed players list was public: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &players_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned admin player list failed: {body}"
    );
    assert!(body["data"]["items"][0].get("phone").is_some());
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &players_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned admin player list allowed: {body}"
    );

    let tournament_uri = format!("/tournaments/{}", fixture.tournament.id);
    let (status, body) = call_app(&test.app, Method::GET, &tournament_uri, None, None).await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "unprefixed tournament detail was public: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &tournament_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned admin tournament detail failed: {body}"
    );
    assert!(body["data"].get("registration_fee").is_some());
    assert!(body["data"].get("created_by").is_some());

    let rankings_uri = format!(
        "/tournaments/{}/second-place-rankings",
        fixture.tournament.id
    );
    let (status, body) = call_app(&test.app, Method::GET, &rankings_uri, None, None).await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "unprefixed rankings read was public: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &rankings_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned rankings read allowed: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &rankings_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned rankings read failed: {body}"
    );
    assert!(body["data"][0].get("updated_at").is_some());

    let qr_detail_uri = format!(
        "/tournaments/{}/player-registrations/{}",
        fixture.tournament.id, fixture.player1.id
    );
    let qr_register_uri = format!(
        "/tournaments/{}/player-registrations/{}/register",
        fixture.tournament.id, fixture.player1.id
    );
    let (status, body) = call_app(&test.app, Method::GET, &qr_detail_uri, None, None).await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "unprefixed QR detail was public: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &qr_detail_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned staff QR detail allowed: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &qr_detail_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned staff QR detail failed: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &qr_register_uri,
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "unprefixed staff registration was public: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn protected_registration_detail_authorizes_before_lookup_and_hides_binding() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let dual_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    fixtures
        .tournament_admin(other_fixture.tournament.id, dual_admin.id)
        .await;
    let assigned_token = admin_token(&assigned_admin);
    let unassigned_token = admin_token(&unassigned_admin);
    let dual_token = admin_token(&dual_admin);

    let correct_uri = format!(
        "/tournaments/{}/player-registrations/{}",
        fixture.tournament.id, fixture.player1.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &correct_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned staff registration detail failed: {body}"
    );

    let mismatch_uri = format!(
        "/tournaments/{}/player-registrations/{}",
        fixture.tournament.id, other_fixture.player1.id
    );
    let missing_uri = format!(
        "/tournaments/{}/player-registrations/{}",
        fixture.tournament.id,
        uuid::Uuid::new_v4()
    );

    for uri in [&mismatch_uri, &missing_uri] {
        let (status, body) =
            call_app(&test.app, Method::GET, uri, Some(&unassigned_token), None).await;
        assert_eq!(
            StatusCode::FORBIDDEN,
            status,
            "unassigned staff registration detail must be rejected before lookup for {uri}: {body}"
        );
    }

    for uri in [&mismatch_uri, &missing_uri] {
        let (status, body) = call_app(&test.app, Method::GET, uri, Some(&dual_token), None).await;
        assert_eq!(
            StatusCode::NOT_FOUND,
            status,
            "authorized cross-tournament staff registration detail must be indistinguishable from missing for {uri}: {body}"
        );
    }

    test.cleanup().await;
}

#[tokio::test]
async fn public_qr_registration_is_always_player_and_staff_registration_is_attributed() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_tournament = fixtures.tournament(Some(superadmin.id)).await;
    let staff_player = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let unassigned_player = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let superadmin_player = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let assigned_token = admin_token(&assigned_admin);
    let unassigned_token = admin_token(&unassigned_admin);
    let superadmin_token = superadmin_token(&superadmin);

    let mismatched_register_uri = format!(
        "/public/tournaments/{}/player-registrations/{}/register",
        other_tournament.id, fixture.player2.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &mismatched_register_uri,
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "cross-tournament public QR registration did not return a uniform 404: {body}"
    );
    assert!(registration_for(&test.db, fixture.player2.id)
        .await
        .is_none());

    let long_device_register_uri = format!(
        "/public/tournaments/{}/player-registrations/{}/register",
        fixture.tournament.id, fixture.player2.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &long_device_register_uri,
        None,
        Some(json!({ "device_info": "x".repeat(513) })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "overlong public device_info accepted: {body}"
    );
    assert!(registration_for(&test.db, fixture.player2.id)
        .await
        .is_none());

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &long_device_register_uri,
        None,
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "bare public QR registration without content type failed: {body}"
    );
    let registration = registration_for(&test.db, fixture.player2.id)
        .await
        .expect("bare public registration missing");
    assert_eq!("self", registration.registered_by);
    assert_eq!(None, registration.device_info);

    let public_register_uri = format!(
        "/public/tournaments/{}/player-registrations/{}/register",
        fixture.tournament.id, fixture.player1.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &public_register_uri,
        Some(&unassigned_token),
        Some(json!({ "device_info": "public-test-device" })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "public QR registration failed: {body}"
    );
    assert!(body["data"].get("registered_by").is_none());
    assert!(body["data"].get("device_info").is_none());
    let registration = registration_for(&test.db, fixture.player1.id)
        .await
        .expect("public registration missing");
    assert_eq!("self", registration.registered_by);
    assert_eq!(
        Some("public-test-device".to_string()),
        registration.device_info
    );

    let staff_register_uri = format!(
        "/tournaments/{}/player-registrations/{}/register",
        fixture.tournament.id, staff_player.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &staff_register_uri,
        Some(&assigned_token),
        Some(json!({ "device_info": "staff-device" })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned staff registration failed: {body}"
    );
    assert_eq!("admin", body["data"]["registered_by"]);
    let registration = registration_for(&test.db, staff_player.id)
        .await
        .expect("staff registration missing");
    assert_eq!("admin", registration.registered_by);

    let unassigned_register_uri = format!(
        "/tournaments/{}/player-registrations/{}/register",
        fixture.tournament.id, unassigned_player.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &unassigned_register_uri,
        Some(&unassigned_token),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned staff registration allowed: {body}"
    );
    assert!(registration_for(&test.db, unassigned_player.id)
        .await
        .is_none());

    let superadmin_register_uri = format!(
        "/tournaments/{}/player-registrations/{}/register",
        fixture.tournament.id, superadmin_player.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &superadmin_register_uri,
        Some(&superadmin_token),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "superadmin staff registration failed: {body}"
    );
    let registration = registration_for(&test.db, superadmin_player.id)
        .await
        .expect("superadmin registration missing");
    assert_eq!("superadmin", registration.registered_by);

    test.cleanup().await;
}

#[tokio::test]
async fn public_surface_requires_active_parent_tournament() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    fixtures.court(fixture.tournament.id).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let group = fixtures.group(fixture.tournament.id).await;
    fixtures.group_member(group.id, fixture.pair.id).await;
    fixtures.group_standing(group.id, fixture.pair.id).await;
    let match_ = fixtures
        .match_(fixture.tournament.id, round.id, Some(fixture.pair.id), None)
        .await;
    fixtures
        .second_place_ranking(fixture.tournament.id, fixture.pair.id, group.id)
        .await;

    soft_delete_tournament(&test.db, fixture.tournament.clone()).await;

    let read_paths = [
        format!("/public/tournaments/{}", fixture.tournament.id),
        format!("/public/tournaments/{}/communities", fixture.tournament.id),
        format!("/public/tournaments/{}/courts", fixture.tournament.id),
        format!("/public/tournaments/{}/players", fixture.tournament.id),
        format!("/public/tournaments/{}/player-pairs", fixture.tournament.id),
        format!("/public/tournaments/{}/groups", fixture.tournament.id),
        format!("/public/tournaments/{}/phases", fixture.tournament.id),
        format!("/public/phases/{}/rounds", phase.id),
        format!("/public/tournaments/{}/matches", fixture.tournament.id),
        format!(
            "/public/tournaments/{}/matches/{}",
            fixture.tournament.id, match_.id
        ),
        format!(
            "/public/tournaments/{}/groups/standings",
            fixture.tournament.id
        ),
        format!(
            "/public/tournaments/{}/second-place-rankings",
            fixture.tournament.id
        ),
        format!(
            "/public/tournaments/{}/player-registrations/{}",
            fixture.tournament.id, fixture.player1.id
        ),
    ];

    for uri in read_paths {
        let (status, body) = call_app(&test.app, Method::GET, &uri, None, None).await;
        assert_eq!(
            StatusCode::NOT_FOUND,
            status,
            "soft-deleted tournament still exposed {uri}: {body}"
        );
    }

    let register_uri = format!(
        "/public/tournaments/{}/player-registrations/{}/register",
        fixture.tournament.id, fixture.player1.id
    );
    let (status, body) = call_app(&test.app, Method::POST, &register_uri, None, None).await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "soft-deleted tournament accepted QR registration: {body}"
    );
    assert!(registration_for(&test.db, fixture.player1.id)
        .await
        .is_none());

    test.cleanup().await;
}

#[tokio::test]
async fn public_nested_enrichment_excludes_soft_deleted_related_rows() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let group = fixtures.group(fixture.tournament.id).await;
    fixtures.group_member(group.id, fixture.pair.id).await;
    fixtures.group_standing(group.id, fixture.pair.id).await;
    let match_ = fixtures
        .match_(fixture.tournament.id, round.id, Some(fixture.pair.id), None)
        .await;
    fixtures
        .second_place_ranking(fixture.tournament.id, fixture.pair.id, group.id)
        .await;

    let groups_uri = format!("/public/tournaments/{}/groups", fixture.tournament.id);
    let pairs_uri = format!("/public/tournaments/{}/player-pairs", fixture.tournament.id);
    let matches_uri = format!("/public/tournaments/{}/matches", fixture.tournament.id);
    let standings_uri = format!(
        "/public/tournaments/{}/groups/standings",
        fixture.tournament.id
    );
    let rankings_uri = format!(
        "/public/tournaments/{}/second-place-rankings",
        fixture.tournament.id
    );

    let (status, body) = call_app(&test.app, Method::GET, &groups_uri, None, None).await;
    assert_eq!(StatusCode::OK, status, "initial groups failed: {body}");
    assert_eq!(
        1,
        body["data"]["items"][0]["members"]
            .as_array()
            .unwrap()
            .len()
    );
    let (status, body) = call_app(&test.app, Method::GET, &standings_uri, None, None).await;
    assert_eq!(StatusCode::OK, status, "initial standings failed: {body}");
    assert_eq!(1, body["data"][0]["standings"].as_array().unwrap().len());
    let (status, body) = call_app(&test.app, Method::GET, &rankings_uri, None, None).await;
    assert_eq!(StatusCode::OK, status, "initial rankings failed: {body}");
    assert_eq!(1, body["data"].as_array().unwrap().len());
    let (status, body) = call_app(&test.app, Method::GET, &matches_uri, None, None).await;
    assert_eq!(StatusCode::OK, status, "initial matches failed: {body}");
    assert!(body["data"]["items"][0]["pair_a"].is_object());
    assert_eq!(match_.id.to_string(), body["data"]["items"][0]["id"]);

    soft_delete_community(&test.db, fixture.community.clone()).await;

    let (status, body) = call_app(&test.app, Method::GET, &groups_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "groups after community deletion failed: {body}"
    );
    assert!(body["data"]["items"][0]["members"]
        .as_array()
        .unwrap()
        .is_empty());
    let (status, body) = call_app(&test.app, Method::GET, &pairs_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "pairs after community deletion failed: {body}"
    );
    assert!(body["data"]["items"].as_array().unwrap().is_empty());
    assert_eq!(
        0,
        body["data"]["total"].as_i64().unwrap(),
        "public pair count included a pair hidden by deleted enrichment: {body}"
    );
    let (status, body) = call_app(&test.app, Method::GET, &matches_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "matches after community deletion failed: {body}"
    );
    assert!(body["data"]["items"][0]["pair_a"].is_null());
    let (status, body) = call_app(&test.app, Method::GET, &rankings_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "rankings after community deletion failed: {body}"
    );
    assert!(body["data"].as_array().unwrap().is_empty());
    let (status, body) = call_app(&test.app, Method::GET, &standings_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "standings after community deletion failed: {body}"
    );
    assert_eq!(1, body["data"][0]["standings"].as_array().unwrap().len());

    soft_delete_pair(&test.db, fixture.pair.clone()).await;

    let (status, body) = call_app(&test.app, Method::GET, &standings_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "standings after pair deletion failed: {body}"
    );
    assert!(body["data"][0]["standings"].as_array().unwrap().is_empty());

    test.cleanup().await;
}

#[tokio::test]
async fn public_pair_pagination_filters_hidden_rows_before_slicing() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;

    let hidden_community = fixtures.community(fixture.tournament.id).await;
    let hidden_player1 = fixtures
        .player(fixture.tournament.id, hidden_community.id)
        .await;
    let hidden_player2 = fixtures
        .player(fixture.tournament.id, hidden_community.id)
        .await;
    fixtures
        .player_pair(fixture.tournament.id, hidden_player1.id, hidden_player2.id)
        .await;
    soft_delete_community(&test.db, hidden_community.clone()).await;

    let pairs_uri = format!(
        "/public/tournaments/{}/player-pairs?page=1&page_size=1",
        fixture.tournament.id
    );
    let (status, body) = call_app(&test.app, Method::GET, &pairs_uri, None, None).await;
    assert_eq!(StatusCode::OK, status, "public pair page failed: {body}");
    assert_eq!(
        1,
        body["data"]["total"].as_i64().unwrap(),
        "public pair total should count only visible rows: {body}"
    );
    let items = body["data"]["items"].as_array().unwrap();
    assert_eq!(
        1,
        items.len(),
        "hidden pair must not occupy the first database page slot: {body}"
    );
    assert_eq!(fixture.pair.id.to_string(), items[0]["id"]);

    test.cleanup().await;
}

#[tokio::test]
async fn admin_nested_enrichment_retains_soft_deleted_related_rows() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let token = admin_token(&assigned_admin);
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let group = fixtures.group(fixture.tournament.id).await;
    fixtures.group_member(group.id, fixture.pair.id).await;
    fixtures.group_standing(group.id, fixture.pair.id).await;
    let match_ = fixtures
        .match_(fixture.tournament.id, round.id, Some(fixture.pair.id), None)
        .await;
    fixtures
        .second_place_ranking(fixture.tournament.id, fixture.pair.id, group.id)
        .await;

    soft_delete_community(&test.db, fixture.community.clone()).await;
    soft_delete_pair(&test.db, fixture.pair.clone()).await;
    soft_delete_round(&test.db, round.clone()).await;

    let matches_uri = format!("/tournaments/{}/matches", fixture.tournament.id);
    let (status, body) = call_app(&test.app, Method::GET, &matches_uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "admin matches failed: {body}");
    assert_eq!(match_.id.to_string(), body["data"]["items"][0]["id"]);
    assert!(
        body["data"]["items"][0]["pair_a"].is_object(),
        "admin match list lost deleted pair enrichment: {body}"
    );

    let match_detail_uri = format!(
        "/tournaments/{}/matches/{}",
        fixture.tournament.id, match_.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &match_detail_uri,
        Some(&token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "admin match detail failed: {body}");
    assert!(
        body["data"]["pair_a"].is_object(),
        "admin match detail lost deleted pair enrichment: {body}"
    );

    let groups_uri = format!("/tournaments/{}/groups", fixture.tournament.id);
    let (status, body) = call_app(&test.app, Method::GET, &groups_uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "admin groups failed: {body}");
    assert_eq!(
        1,
        body["data"]["items"][0]["members"]
            .as_array()
            .unwrap()
            .len(),
        "admin group list lost deleted member enrichment: {body}"
    );

    let standings_uri = format!("/tournaments/{}/groups/standings", fixture.tournament.id);
    let (status, body) = call_app(&test.app, Method::GET, &standings_uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "admin standings failed: {body}");
    assert_eq!(
        1,
        body["data"][0]["standings"].as_array().unwrap().len(),
        "admin standings lost rows for deleted pairs: {body}"
    );

    let rankings_uri = format!(
        "/tournaments/{}/second-place-rankings",
        fixture.tournament.id
    );
    let (status, body) = call_app(&test.app, Method::GET, &rankings_uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "admin rankings failed: {body}");
    assert_eq!(
        1,
        body["data"].as_array().unwrap().len(),
        "admin rankings lost rows for deleted relations: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn public_matches_hide_deleted_round_and_court_enrichment() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let court = fixtures.court(fixture.tournament.id).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let match_ = fixtures
        .match_(fixture.tournament.id, round.id, Some(fixture.pair.id), None)
        .await;
    let mut active_match = match_.clone().into_active_model();
    active_match.court_id = Set(Some(court.id));
    active_match
        .update(&test.db)
        .await
        .expect("failed to assign match court");

    let detail_uri = format!(
        "/public/tournaments/{}/matches/{}",
        fixture.tournament.id, match_.id
    );
    let list_uri = format!("/public/tournaments/{}/matches", fixture.tournament.id);

    let (status, body) = call_app(&test.app, Method::GET, &detail_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "initial match detail failed: {body}"
    );
    assert_eq!(court.id.to_string(), body["data"]["court"]["id"]);

    soft_delete_court(&test.db, court).await;

    let (status, body) = call_app(&test.app, Method::GET, &detail_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "match after court deletion failed: {body}"
    );
    assert!(body["data"]["court"].is_null());

    soft_delete_round(&test.db, round).await;

    let (status, body) = call_app(&test.app, Method::GET, &list_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "matches after round deletion failed: {body}"
    );
    assert!(body["data"]["items"].as_array().unwrap().is_empty());
    let (status, body) = call_app(&test.app, Method::GET, &detail_uri, None, None).await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "match in soft-deleted round remained visible: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn public_matches_hide_matches_below_a_deleted_phase() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let match_ = fixtures
        .match_(fixture.tournament.id, round.id, Some(fixture.pair.id), None)
        .await;

    soft_delete_phase(&test.db, phase).await;

    let list_uri = format!("/public/tournaments/{}/matches", fixture.tournament.id);
    let detail_uri = format!(
        "/public/tournaments/{}/matches/{}",
        fixture.tournament.id, match_.id
    );
    let (status, body) = call_app(&test.app, Method::GET, &list_uri, None, None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "matches after phase deletion failed: {body}"
    );
    assert!(body["data"]["items"].as_array().unwrap().is_empty());
    let (status, body) = call_app(&test.app, Method::GET, &detail_uri, None, None).await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "match in soft-deleted phase remained visible: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn public_inventory_excludes_unapproved_resources_and_mutations() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let unapproved_reads = [
        "/public/tournaments".to_string(),
        format!(
            "/public/tournaments/{}/communities/{}",
            fixture.tournament.id, fixture.community.id
        ),
        format!("/public/tournaments/{}/transactions", fixture.tournament.id),
        format!("/public/tournaments/{}/prize-ranks", fixture.tournament.id),
        format!("/public/tournaments/{}/billing", fixture.tournament.id),
    ];

    for uri in unapproved_reads {
        let (status, body) = call_app(&test.app, Method::GET, &uri, None, None).await;
        assert_eq!(
            StatusCode::NOT_FOUND,
            status,
            "unapproved public read {uri} exists: {body}"
        );
    }

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("/public/tournaments/{}/players", fixture.tournament.id),
        None,
        Some(json!({ "community_id": fixture.community.id, "name": "Nope" })),
    )
    .await;
    assert_eq!(
        StatusCode::METHOD_NOT_ALLOWED,
        status,
        "unapproved public player mutation exists: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!(
            "/public/tournaments/{}/second-place-rankings/generate",
            fixture.tournament.id
        ),
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "unapproved public ranking generation exists: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &format!(
            "/public/tournaments/{}/player-registrations/{}/register",
            fixture.tournament.id, fixture.player1.id
        ),
        None,
        None,
    )
    .await;
    assert_eq!(
        StatusCode::METHOD_NOT_ALLOWED,
        status,
        "unapproved public registration deletion exists: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn repeated_public_qr_registration_is_rejected_deterministically() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let register_uri = |player_id: Uuid| {
        format!(
            "/public/tournaments/{}/player-registrations/{}/register",
            fixture.tournament.id, player_id
        )
    };
    let registration_count = |player_id: Uuid| {
        let db = test.db.clone();
        async move {
            player_registration::Entity::find()
                .filter(player_registration::Column::PlayerId.eq(player_id))
                .all(&db)
                .await
                .expect("failed to count registrations")
                .len()
        }
    };

    let sequential_uri = register_uri(fixture.player1.id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &sequential_uri,
        None,
        Some(json!({ "device_info": "first" })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "first registration failed: {body}");

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &sequential_uri,
        None,
        Some(json!({ "device_info": "second" })),
    )
    .await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "repeated registration must be rejected: {body}"
    );
    assert_eq!(1, registration_count(fixture.player1.id).await);
    let stored = registration_for(&test.db, fixture.player1.id)
        .await
        .expect("registration missing");
    assert_eq!(Some("first".to_string()), stored.device_info);

    let concurrent_uri = register_uri(fixture.player2.id);
    let (first, second) = tokio::join!(
        call_app(
            &test.app,
            Method::POST,
            &concurrent_uri,
            None,
            Some(json!({}))
        ),
        call_app(
            &test.app,
            Method::POST,
            &concurrent_uri,
            None,
            Some(json!({}))
        ),
    );
    let mut statuses = [first.0, second.0];
    statuses.sort_by_key(|status| status.as_u16());
    assert_eq!(
        [StatusCode::OK, StatusCode::CONFLICT],
        statuses,
        "concurrent registrations must produce one success and one conflict: {:?} / {:?}",
        first.1,
        second.1
    );
    assert_eq!(1, registration_count(fixture.player2.id).await);

    test.cleanup().await;
}
