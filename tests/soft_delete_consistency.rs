mod common;

use axum::http::{Method, StatusCode};
use axum::Router;
use badminton_tournament_api::domain::repositories::player_pair_repository::PlayerPairRepository;
use badminton_tournament_api::error::AppError;
use badminton_tournament_api::infrastructure::database::entities::{player_pairs, tournaments};
use badminton_tournament_api::infrastructure::database::sea_player_pair_repository::SeaPlayerPairRepository;
use badminton_tournament_api::infrastructure::database::sea_tournament_repository::SeaTournamentRepository;
use badminton_tournament_api::services::tournament_access_policy::TournamentAccessPolicy;
use badminton_tournament_api::services::tournament_service::TournamentService;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, EntityTrait, Statement};
use std::sync::Arc;
use uuid::Uuid;

async fn mark_deleted(db: &DatabaseConnection, table: &str, id: Uuid) {
    let result = db
        .execute(Statement::from_sql_and_values(
            DbBackend::Postgres,
            format!("UPDATE {table} SET deleted_at = now() WHERE id = $1"),
            [id.into()],
        ))
        .await
        .expect("failed to soft-delete fixture row");
    assert_eq!(
        1,
        result.rows_affected(),
        "fixture row was not soft-deleted"
    );
}

async fn assert_include_deleted_parity(
    app: &Router,
    token: &str,
    uri: &str,
    expected_active: i64,
    expected_with_deleted: i64,
) {
    let (status, body) = call_app(app, Method::GET, uri, Some(token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "default list failed for {uri}: {body}"
    );
    assert_eq!(
        expected_active,
        body["data"]["total"]
            .as_i64()
            .expect("default total missing"),
        "default list total was inconsistent for {uri}: {body}"
    );

    let include_uri = format!("{uri}?include_deleted=true");
    let (status, body) = call_app(app, Method::GET, &include_uri, Some(token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "include-deleted list failed for {include_uri}: {body}"
    );
    assert_eq!(
        expected_with_deleted,
        body["data"]["total"]
            .as_i64()
            .expect("include total missing"),
        "include-deleted total did not match list behavior for {include_uri}: {body}"
    );
    assert_eq!(
        expected_with_deleted as usize,
        body["data"]["items"]
            .as_array()
            .expect("include items missing")
            .len(),
        "include-deleted items did not match total for {include_uri}: {body}"
    );
}

async fn assert_repeated_delete_is_conflict(app: &Router, token: &str, uri: &str) {
    let (status, body) = call_app(app, Method::DELETE, uri, Some(token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "initial delete failed for {uri}: {body}"
    );
    let (status, body) = call_app(app, Method::DELETE, uri, Some(token), None).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "repeated delete did not return the already-deleted conflict for {uri}: {body}"
    );
}

#[tokio::test]
async fn admin_list_totals_match_include_deleted_items_across_soft_deletable_resources() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);

    let active_community = fixtures.community(tournament.id).await;
    let deleted_community = fixtures.community(tournament.id).await;
    let deleted_court = fixtures.court(tournament.id).await;
    let deleted_player = fixtures.player(tournament.id, active_community.id).await;
    let pair_player1 = fixtures.player(tournament.id, active_community.id).await;
    let pair_player2 = fixtures.player(tournament.id, active_community.id).await;
    let deleted_pair = fixtures
        .player_pair(tournament.id, pair_player1.id, pair_player2.id)
        .await;
    let deleted_group = fixtures.group(tournament.id).await;
    fixtures
        .group_member(deleted_group.id, deleted_pair.id)
        .await;
    let deleted_phase = fixtures.phase(tournament.id).await;
    let active_phase_for_round = fixtures.phase(tournament.id).await;
    let deleted_round = fixtures.round(active_phase_for_round.id).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let deleted_transaction = fixtures
        .transaction(tournament.id, pair_player1.id, registration_type, admin.id)
        .await;
    let deleted_prize_rank = fixtures.prize_rank(tournament.id, deleted_pair.id).await;

    mark_deleted(&test.db, "communities", deleted_community.id).await;
    mark_deleted(&test.db, "courts", deleted_court.id).await;
    mark_deleted(&test.db, "players", deleted_player.id).await;
    mark_deleted(&test.db, "player_pairs", deleted_pair.id).await;
    mark_deleted(&test.db, "groups", deleted_group.id).await;
    mark_deleted(&test.db, "phase", deleted_phase.id).await;
    mark_deleted(&test.db, "round", deleted_round.id).await;
    mark_deleted(&test.db, "transaction", deleted_transaction.id).await;
    mark_deleted(&test.db, "prize_rank", deleted_prize_rank.id).await;

    assert_include_deleted_parity(
        &test.app,
        &token,
        &format!("/tournaments/{}/communities", tournament.id),
        1,
        2,
    )
    .await;
    assert_include_deleted_parity(
        &test.app,
        &token,
        &format!("/tournaments/{}/courts", tournament.id),
        0,
        1,
    )
    .await;
    assert_include_deleted_parity(
        &test.app,
        &token,
        &format!("/tournaments/{}/players", tournament.id),
        2,
        3,
    )
    .await;
    assert_include_deleted_parity(
        &test.app,
        &token,
        &format!("/tournaments/{}/player-pairs", tournament.id),
        0,
        1,
    )
    .await;
    assert_include_deleted_parity(
        &test.app,
        &token,
        &format!("/tournaments/{}/groups", tournament.id),
        0,
        1,
    )
    .await;
    assert_include_deleted_parity(
        &test.app,
        &token,
        &format!("/tournaments/{}/phases", tournament.id),
        1,
        2,
    )
    .await;
    assert_include_deleted_parity(
        &test.app,
        &token,
        &format!("/phases/{}/rounds", active_phase_for_round.id),
        0,
        1,
    )
    .await;
    assert_include_deleted_parity(
        &test.app,
        &token,
        &format!("/tournaments/{}/transactions", tournament.id),
        0,
        1,
    )
    .await;
    assert_include_deleted_parity(
        &test.app,
        &token,
        &format!("/tournaments/{}/prize-ranks", tournament.id),
        0,
        1,
    )
    .await;

    mark_deleted(&test.db, "tournaments", tournament.id).await;
    assert_include_deleted_parity(&test.app, &token, "/tournaments", 0, 1).await;

    test.cleanup().await;
}

#[tokio::test]
async fn repeated_deletes_return_conflict_instead_of_not_found() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);

    let community = fixtures.community(tournament.id).await;
    let court = fixtures.court(tournament.id).await;
    let player = fixtures.player(tournament.id, community.id).await;
    let pair_player1 = fixtures.player(tournament.id, community.id).await;
    let pair_player2 = fixtures.player(tournament.id, community.id).await;
    let pair = fixtures
        .player_pair(tournament.id, pair_player1.id, pair_player2.id)
        .await;
    let group = fixtures.group(tournament.id).await;
    let phase = fixtures.phase(tournament.id).await;
    let round_phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(round_phase.id).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let transaction = fixtures
        .transaction(tournament.id, player.id, registration_type, admin.id)
        .await;
    let prize_rank = fixtures.prize_rank(tournament.id, pair.id).await;
    let target_user = fixtures.viewer().await;
    let superadmin = fixtures.superadmin().await;
    let superadmin_token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    assert_repeated_delete_is_conflict(
        &test.app,
        &token,
        &format!(
            "/tournaments/{}/communities/{}",
            tournament.id, community.id
        ),
    )
    .await;
    assert_repeated_delete_is_conflict(
        &test.app,
        &token,
        &format!("/tournaments/{}/courts/{}", tournament.id, court.id),
    )
    .await;
    assert_repeated_delete_is_conflict(
        &test.app,
        &token,
        &format!("/tournaments/{}/players/{}", tournament.id, player.id),
    )
    .await;
    assert_repeated_delete_is_conflict(
        &test.app,
        &token,
        &format!("/tournaments/{}/player-pairs/{}", tournament.id, pair.id),
    )
    .await;
    assert_repeated_delete_is_conflict(
        &test.app,
        &token,
        &format!("/tournaments/{}/groups/{}", tournament.id, group.id),
    )
    .await;
    assert_repeated_delete_is_conflict(
        &test.app,
        &token,
        &format!("/tournaments/{}/phases/{}", tournament.id, phase.id),
    )
    .await;
    assert_repeated_delete_is_conflict(
        &test.app,
        &token,
        &format!("/phases/{}/rounds/{}", round_phase.id, round.id),
    )
    .await;
    assert_repeated_delete_is_conflict(
        &test.app,
        &token,
        &format!(
            "/tournaments/{}/transactions/{}",
            tournament.id, transaction.id
        ),
    )
    .await;
    assert_repeated_delete_is_conflict(
        &test.app,
        &token,
        &format!(
            "/tournaments/{}/prize-ranks/{}",
            tournament.id, prize_rank.id
        ),
    )
    .await;

    assert_repeated_delete_is_conflict(
        &test.app,
        &superadmin_token,
        &format!("/users/{}", target_user.id),
    )
    .await;
    assert_repeated_delete_is_conflict(
        &test.app,
        &superadmin_token,
        &format!("/tournaments/{}", tournament.id),
    )
    .await;

    test.cleanup().await;
}

async fn assert_restore_active_row_is_conflict(app: &Router, token: &str, uri: &str) {
    let (status, body) = call_app(app, Method::POST, uri, Some(token), None).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "restoring an active row did not return the not-deleted conflict for {uri}: {body}"
    );
}

#[tokio::test]
async fn restoring_active_rows_returns_a_distinct_conflict() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let community = fixtures.community(tournament.id).await;
    let court = fixtures.court(tournament.id).await;
    let player = fixtures.player(tournament.id, community.id).await;
    let pair_player1 = fixtures.player(tournament.id, community.id).await;
    let pair_player2 = fixtures.player(tournament.id, community.id).await;
    let pair = fixtures
        .player_pair(tournament.id, pair_player1.id, pair_player2.id)
        .await;
    let group = fixtures.group(tournament.id).await;
    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let transaction = fixtures
        .transaction(tournament.id, player.id, registration_type, admin.id)
        .await;
    let prize_rank = fixtures.prize_rank(tournament.id, pair.id).await;
    let target_user = fixtures.viewer().await;
    let superadmin = fixtures.superadmin().await;
    let superadmin_token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    for (token, uri) in [
        (
            token.as_str(),
            format!(
                "/tournaments/{}/communities/{}/restore",
                tournament.id, community.id
            ),
        ),
        (
            token.as_str(),
            format!("/tournaments/{}/courts/{}/restore", tournament.id, court.id),
        ),
        (
            token.as_str(),
            format!(
                "/tournaments/{}/players/{}/restore",
                tournament.id, player.id
            ),
        ),
        (
            token.as_str(),
            format!(
                "/tournaments/{}/player-pairs/{}/restore",
                tournament.id, pair.id
            ),
        ),
        (
            token.as_str(),
            format!("/tournaments/{}/groups/{}/restore", tournament.id, group.id),
        ),
        (
            token.as_str(),
            format!("/tournaments/{}/phases/{}/restore", tournament.id, phase.id),
        ),
        (
            token.as_str(),
            format!("/phases/{}/rounds/{}/restore", phase.id, round.id),
        ),
        (
            token.as_str(),
            format!(
                "/tournaments/{}/transactions/{}/restore",
                tournament.id, transaction.id
            ),
        ),
        (
            token.as_str(),
            format!(
                "/tournaments/{}/prize-ranks/{}/restore",
                tournament.id, prize_rank.id
            ),
        ),
        (
            superadmin_token.as_str(),
            format!("/users/{}/restore", target_user.id),
        ),
        (
            superadmin_token.as_str(),
            format!("/tournaments/{}/restore", tournament.id),
        ),
    ] {
        assert_restore_active_row_is_conflict(&test.app, token, &uri).await;
    }

    test.cleanup().await;
}

#[tokio::test]
async fn transaction_and_prize_rank_restore_reactivate_rows_after_authorization() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let other_tournament = fixtures.tournament(None).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    fixtures
        .tournament_admin(other_tournament.id, admin.id)
        .await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let unassigned = fixtures.unassigned_admin().await;
    let unassigned_token = bearer_token(unassigned.id, &unassigned.email, &["admin"]);
    let community = fixtures.community(tournament.id).await;
    let player = fixtures.player(tournament.id, community.id).await;
    let partner = fixtures.player(tournament.id, community.id).await;
    let pair = fixtures
        .player_pair(tournament.id, player.id, partner.id)
        .await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let transaction = fixtures
        .transaction(tournament.id, player.id, registration_type, admin.id)
        .await;
    fixtures
        .tournament_prize(tournament.id, 1, 100_000, 1)
        .await;
    let prize_rank = fixtures.prize_rank(tournament.id, pair.id).await;

    for (segment, id) in [
        ("transactions", transaction.id),
        ("prize-ranks", prize_rank.id),
    ] {
        let resource_uri = format!("/tournaments/{}/{}/{}", tournament.id, segment, id);
        let (status, body) =
            call_app(&test.app, Method::DELETE, &resource_uri, Some(&token), None).await;
        assert_eq!(
            StatusCode::OK,
            status,
            "setup delete failed for {segment}: {body}"
        );

        let restore_uri = format!("{resource_uri}/restore");
        let wrong_tournament_restore_uri = format!(
            "/tournaments/{}/{}/{}/restore",
            other_tournament.id, segment, id
        );
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &restore_uri,
            Some(&unassigned_token),
            None,
        )
        .await;
        assert_eq!(
            StatusCode::FORBIDDEN,
            status,
            "unassigned admin restore was not forbidden for {segment}: {body}"
        );
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &wrong_tournament_restore_uri,
            Some(&token),
            None,
        )
        .await;
        assert_eq!(
            StatusCode::NOT_FOUND,
            status,
            "cross-tournament restore exposed {segment}: {body}"
        );

        let (status, body) =
            call_app(&test.app, Method::POST, &restore_uri, Some(&token), None).await;
        assert_eq!(
            StatusCode::OK,
            status,
            "authorized restore failed for {segment}: {body}"
        );
        assert!(
            body["data"]["deleted_at"].is_null(),
            "restored {segment} response did not clear deleted_at: {body}"
        );

        let (status, body) =
            call_app(&test.app, Method::GET, &resource_uri, Some(&token), None).await;
        assert_eq!(
            StatusCode::OK,
            status,
            "restored {segment} was not readable as an active row: {body}"
        );
        let (status, body) =
            call_app(&test.app, Method::POST, &restore_uri, Some(&token), None).await;
        assert_eq!(
            StatusCode::CONFLICT,
            status,
            "restoring an already-active {segment} did not conflict: {body}"
        );
    }

    test.cleanup().await;
}

#[tokio::test]
async fn user_restore_reactivates_a_deleted_user() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let target = fixtures.viewer().await;
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let user_uri = format!("/users/{}", target.id);

    let (status, body) = call_app(&test.app, Method::DELETE, &user_uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "setup user delete failed: {body}");
    let (status, _) = call_app(&test.app, Method::GET, &user_uri, Some(&token), None).await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "deleted user remained visible as active"
    );

    let restore_uri = format!("{user_uri}/restore");
    let (status, body) = call_app(&test.app, Method::POST, &restore_uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "user restore failed: {body}");
    let (status, body) = call_app(&test.app, Method::GET, &user_uri, Some(&token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "restored user was not readable as active: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn tournament_restore_requires_superadmin_and_preserves_deleted_state_on_failure() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    mark_deleted(&test.db, "tournaments", tournament.id).await;

    let connection = Arc::new(test.db.clone());
    let repository = SeaTournamentRepository::new(connection.clone());
    let access_policy = TournamentAccessPolicy::new(connection);
    let service = TournamentService::new(Arc::new(repository), Arc::new(access_policy));
    let result = service.restore(tournament.id, Some(admin.id), false).await;
    assert!(
        matches!(result, Err(AppError::Forbidden)),
        "non-superadmin tournament restore did not fail explicitly"
    );
    let persisted = tournaments::Entity::find_by_id(tournament.id)
        .one(&test.db)
        .await
        .expect("failed to reload tournament")
        .expect("tournament missing");
    assert!(
        persisted.deleted_at.is_some(),
        "unauthorized restore attempt cleared deleted_at"
    );

    let superadmin = fixtures.superadmin().await;
    let superadmin_token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("/tournaments/{}/restore", tournament.id),
        Some(&superadmin_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "superadmin tournament restore failed: {body}"
    );
    let persisted = tournaments::Entity::find_by_id(tournament.id)
        .one(&test.db)
        .await
        .expect("failed to reload restored tournament")
        .expect("tournament missing after restore");
    assert!(
        persisted.deleted_at.is_none(),
        "authorized restore did not clear deleted_at"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn restoring_a_player_pair_respects_live_uniqueness() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let player1 = fixtures.player(tournament.id, community.id).await;
    let player2 = fixtures.player(tournament.id, community.id).await;
    let deleted_pair = fixtures
        .player_pair(tournament.id, player1.id, player2.id)
        .await;
    let repository = SeaPlayerPairRepository::new(Arc::new(test.db.clone()));
    repository
        .delete(deleted_pair.id)
        .await
        .expect("failed to delete original pair");
    let replacement = fixtures
        .player_pair(tournament.id, player1.id, player2.id)
        .await;

    let result = repository.restore(deleted_pair.id).await;

    assert!(
        result.is_err(),
        "restore unexpectedly violated live player-pair uniqueness"
    );
    let persisted = player_pairs::Entity::find_by_id(deleted_pair.id)
        .one(&test.db)
        .await
        .expect("failed to reload original pair")
        .expect("original pair missing");
    assert!(
        persisted.deleted_at.is_some(),
        "failed uniqueness-conflicting restore cleared deleted_at"
    );
    assert_ne!(
        replacement.id, persisted.id,
        "fixture accidentally reused the original pair ID"
    );

    test.cleanup().await;
}
