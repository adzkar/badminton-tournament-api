mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    communities, courts, group_standing, groups, phase, player_pairs, player_registration, players,
    r#match as match_entity, round, second_place_ranking, users,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, PaginatorTrait, QueryFilter, Set,
};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use badminton_tournament_api::infrastructure::database::sea_group_repository::SeaGroupRepository;
use badminton_tournament_api::infrastructure::database::sea_group_standing_repository::SeaGroupStandingRepository;
use badminton_tournament_api::infrastructure::database::sea_match_repository::SeaMatchRepository;
use badminton_tournament_api::services::group_standing_service::GroupStandingService;
use badminton_tournament_api::services::tournament_access_policy::TournamentAccessPolicy;

fn admin_token(user: &users::Model) -> String {
    bearer_token(user.id, &user.email, &["admin"])
}

fn viewer_token(user: &users::Model) -> String {
    bearer_token(user.id, &user.email, &["viewer"])
}

async fn assert_match_wiring(
    db: &sea_orm::DatabaseConnection,
    source_match_id: Uuid,
    target_match_id: Uuid,
    label: &str,
) {
    let persisted = match_entity::Entity::find_by_id(source_match_id)
        .one(db)
        .await
        .expect("failed to reload wired match")
        .expect("wired match missing");
    assert_eq!(
        Some(target_match_id),
        persisted.next_match_id,
        "{label} cleared next_match_id"
    );
    assert_eq!(
        Some("pair_a".to_string()),
        persisted.next_match_slot,
        "{label} cleared next_match_slot"
    );
}

macro_rules! soft_delete_fn {
    ($name:ident, $model:ty, $active:ty) => {
        async fn $name(db: &sea_orm::DatabaseConnection, model: $model) {
            let mut active = <$active as std::default::Default>::default();
            active.id = Set(model.id);
            active.deleted_at = Set(Some(Utc::now().into()));
            active
                .update(db)
                .await
                .expect("failed to soft-delete resource");
        }
    };
}
async fn set_second_place_position(
    db: &sea_orm::DatabaseConnection,
    standing: group_standing::Model,
) {
    let active = group_standing::ActiveModel {
        id: Set(standing.id),
        position: Set(Some(2)),
        ..Default::default()
    };
    active
        .update(db)
        .await
        .expect("failed to set second-place standing");
}

async fn set_standing_results(
    db: &sea_orm::DatabaseConnection,
    standing: group_standing::Model,
    wins: i16,
    pd: i16,
    pf: i16,
) {
    let active = group_standing::ActiveModel {
        id: Set(standing.id),
        wins: Set(wins),
        pd: Set(pd),
        pf: Set(pf),
        ..Default::default()
    };
    active
        .update(db)
        .await
        .expect("failed to set standing results");
}

async fn standing_position(
    db: &sea_orm::DatabaseConnection,
    group_id: Uuid,
    pair_id: Uuid,
) -> Option<i16> {
    group_standing::Entity::find()
        .filter(group_standing::Column::GroupId.eq(group_id))
        .filter(group_standing::Column::PairId.eq(pair_id))
        .one(db)
        .await
        .expect("failed to load standing")
        .expect("standing missing")
        .position
}

async fn pair_is_deleted(db: &sea_orm::DatabaseConnection, id: Uuid) -> bool {
    player_pairs::Entity::find_by_id(id)
        .one(db)
        .await
        .expect("failed to reload pair")
        .expect("pair missing")
        .deleted_at
        .is_some()
}

async fn phase_is_deleted(db: &sea_orm::DatabaseConnection, id: Uuid) -> bool {
    phase::Entity::find_by_id(id)
        .one(db)
        .await
        .expect("failed to reload phase")
        .expect("phase missing")
        .deleted_at
        .is_some()
}

async fn round_is_deleted(db: &sea_orm::DatabaseConnection, id: Uuid) -> bool {
    round::Entity::find_by_id(id)
        .one(db)
        .await
        .expect("failed to reload round")
        .expect("round missing")
        .deleted_at
        .is_some()
}

soft_delete_fn!(soft_delete_phase, phase::Model, phase::ActiveModel);
soft_delete_fn!(soft_delete_round, round::Model, round::ActiveModel);
soft_delete_fn!(
    soft_delete_pair,
    player_pairs::Model,
    player_pairs::ActiveModel
);
soft_delete_fn!(
    soft_delete_community,
    communities::Model,
    communities::ActiveModel
);
soft_delete_fn!(soft_delete_court, courts::Model, courts::ActiveModel);
soft_delete_fn!(soft_delete_group, groups::Model, groups::ActiveModel);
soft_delete_fn!(soft_delete_player, players::Model, players::ActiveModel);

macro_rules! is_deleted_fn {
    ($name:ident, $entity:ident) => {
        async fn $name(db: &sea_orm::DatabaseConnection, id: Uuid) -> bool {
            $entity::Entity::find_by_id(id)
                .one(db)
                .await
                .expect("failed to reload resource")
                .expect("resource missing")
                .deleted_at
                .is_some()
        }
    };
}

is_deleted_fn!(community_is_deleted, communities);
is_deleted_fn!(court_is_deleted, courts);
is_deleted_fn!(group_is_deleted, groups);
is_deleted_fn!(player_is_deleted, players);

#[tokio::test]
async fn player_pair_mutations_require_assignment_and_path_binding() {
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

    let unassigned_token = admin_token(&unassigned_admin);
    let dual_token = admin_token(&dual_admin);

    let delete_uri = format!(
        "/tournaments/{}/player-pairs/{}",
        fixture.tournament.id, fixture.pair.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &delete_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned pair delete allowed: {body}"
    );
    assert!(!pair_is_deleted(&test.db, fixture.pair.id).await);

    let mismatch_uri = format!(
        "/tournaments/{}/player-pairs/{}",
        fixture.tournament.id, other_fixture.pair.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &mismatch_uri,
        Some(&dual_token),
        Some(json!({"notes": "must not persist"})),
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "mismatched pair update must hide the out-of-tournament resource: {body}"
    );
    let persisted = player_pairs::Entity::find_by_id(other_fixture.pair.id)
        .one(&test.db)
        .await
        .expect("failed to reload pair")
        .expect("pair missing");
    assert_eq!(other_fixture.pair.notes, persisted.notes);

    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &mismatch_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "mismatched pair delete must hide the out-of-tournament resource: {body}"
    );
    assert!(!pair_is_deleted(&test.db, other_fixture.pair.id).await);

    soft_delete_pair(&test.db, other_fixture.pair.clone()).await;
    let restore_uri = mismatch_uri.clone() + "/restore";
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &restore_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "mismatched pair restore must hide the out-of-tournament resource: {body}"
    );
    assert!(pair_is_deleted(&test.db, other_fixture.pair.id).await);

    let correct_restore_uri = format!(
        "/tournaments/{}/player-pairs/{}/restore",
        other_fixture.tournament.id, other_fixture.pair.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &correct_restore_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "correct pair restore failed: {body}"
    );
    assert!(!pair_is_deleted(&test.db, other_fixture.pair.id).await);

    let missing_uri = format!(
        "/tournaments/{}/player-pairs/{}",
        fixture.tournament.id,
        Uuid::new_v4()
    );
    let assigned_token = admin_token(&assigned_admin);
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &missing_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "missing pair delete did not propagate not-found: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn protected_reads_reject_anonymous_or_invalid_tokens_cleanly() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let group = fixtures.group(fixture.tournament.id).await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let assigned_token = admin_token(&assigned_admin);

    let uris = [
        format!("/tournaments/{}/groups", fixture.tournament.id),
        format!("/tournaments/{}/groups/{}", fixture.tournament.id, group.id),
        format!("/tournaments/{}/phases", fixture.tournament.id),
        format!("/tournaments/{}/phases/{}", fixture.tournament.id, phase.id),
        format!("/phases/{}/rounds", phase.id),
        format!("/phases/{}/rounds/{}", phase.id, round.id),
        format!("/tournaments/{}/player-pairs", fixture.tournament.id),
        format!(
            "/tournaments/{}/player-pairs/{}",
            fixture.tournament.id, fixture.pair.id
        ),
        format!("/tournaments/{}/matches", fixture.tournament.id),
        format!("/tournaments/{}/groups/standings", fixture.tournament.id),
        format!(
            "/tournaments/{}/groups/{}/standings",
            fixture.tournament.id, group.id
        ),
    ];

    for uri in &uris {
        for token in [None, Some("invalid-token")] {
            let (status, body) = call_app(&test.app, Method::GET, uri, token, None).await;
            assert_eq!(
                StatusCode::UNAUTHORIZED,
                status,
                "protected read did not cleanly reject token {:?} for {uri}: {body}",
                token
            );
        }

        let (status, body) =
            call_app(&test.app, Method::GET, uri, Some(&assigned_token), None).await;
        assert_eq!(
            StatusCode::OK,
            status,
            "assigned admin read failed for {uri}: {body}"
        );
    }

    test.cleanup().await;
}

#[tokio::test]
async fn player_pair_admin_reads_and_mutations_do_not_require_active_member_enrichment() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let assigned_token = admin_token(&assigned_admin);

    soft_delete_player(&test.db, fixture.player1.clone()).await;
    let group = fixtures.group(fixture.tournament.id).await;
    fixtures.group_member(group.id, fixture.pair.id).await;
    let standing = fixtures.group_standing(group.id, fixture.pair.id).await;
    set_second_place_position(&test.db, standing).await;

    let pair_uri = format!(
        "/tournaments/{}/player-pairs/{}",
        fixture.tournament.id, fixture.pair.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &pair_uri,
        Some(&assigned_token),
        Some(json!({"notes": "updated after member withdrawal"})),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "pair update should not require active member enrichment: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &pair_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "admin pair detail should hydrate soft-deleted members: {body}"
    );

    let list_uri = format!("/tournaments/{}/player-pairs", fixture.tournament.id);
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &list_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "admin pair list should hydrate soft-deleted members: {body}"
    );
    assert!(
        body["data"]["items"]
            .as_array()
            .expect("pair items must be an array")
            .iter()
            .any(|item| item["id"] == fixture.pair.id.to_string()),
        "admin pair list omitted a pair with a soft-deleted member: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &pair_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "pair delete should not require active member enrichment: {body}"
    );
    assert!(pair_is_deleted(&test.db, fixture.pair.id).await);
    assert_eq!(
        None,
        standing_position(&test.db, group.id, fixture.pair.id).await,
        "pair withdrawal must clear its stale standing position immediately"
    );

    let include_deleted_uri = format!("{list_uri}?include_deleted=true");
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &include_deleted_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "admin include-deleted pair list failed: {body}"
    );
    assert_eq!(
        1,
        body["data"]["total"].as_i64().unwrap(),
        "admin pair total must honor include_deleted: {body}"
    );
    assert!(
        body["data"]["items"]
            .as_array()
            .expect("pair items must be an array")
            .iter()
            .any(|item| item["id"] == fixture.pair.id.to_string()),
        "admin include-deleted pair list omitted the deleted pair: {body}"
    );

    let restore_uri = format!("{pair_uri}/restore");
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &restore_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "pair restore should not require active member enrichment: {body}"
    );
    assert!(!pair_is_deleted(&test.db, fixture.pair.id).await);

    test.cleanup().await;
}

#[tokio::test]
async fn prize_rank_reads_and_pair_create_tolerate_soft_deleted_member_enrichment() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let prize_rank = fixtures
        .prize_rank(fixture.tournament.id, fixture.pair.id)
        .await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let assigned_token = admin_token(&assigned_admin);

    soft_delete_player(&test.db, fixture.player1.clone()).await;

    let ranks_uri = format!("/tournaments/{}/prize-ranks", fixture.tournament.id);
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &ranks_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "admin prize-rank list should hydrate soft-deleted pair members: {body}"
    );
    assert!(
        body["data"]["items"]
            .as_array()
            .expect("prize-rank items must be an array")
            .iter()
            .any(|item| item["id"] == prize_rank.id.to_string()),
        "admin prize-rank list omitted the rank after member withdrawal: {body}"
    );

    let rank_uri = format!(
        "/tournaments/{}/prize-ranks/{}",
        fixture.tournament.id, prize_rank.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &rank_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "admin prize-rank detail should hydrate soft-deleted pair members: {body}"
    );
    assert_eq!(prize_rank.id.to_string(), body["data"]["id"]);

    let withdrawn_community = fixtures.community(fixture.tournament.id).await;
    let player1 = fixtures
        .player(fixture.tournament.id, withdrawn_community.id)
        .await;
    let player2 = fixtures
        .player(fixture.tournament.id, withdrawn_community.id)
        .await;
    soft_delete_community(&test.db, withdrawn_community.clone()).await;

    let pairs_uri = format!("/tournaments/{}/player-pairs", fixture.tournament.id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &pairs_uri,
        Some(&assigned_token),
        Some(json!({
            "player1_id": player1.id,
            "player2_id": player2.id,
            "status": "active",
            "notes": null
        })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "pair create response should hydrate members below a soft-deleted community: {body}"
    );
    assert!(
        body["data"]["player1"]["community"].is_object(),
        "pair create response lost community enrichment: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn phase_and_round_restore_authorize_before_mutation() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let tournament_a = fixtures.tournament(Some(superadmin.id)).await;
    let tournament_b = fixtures.tournament(Some(superadmin.id)).await;
    let phase_a = fixtures.phase(tournament_a.id).await;
    let phase_b = fixtures.phase(tournament_b.id).await;
    let active_phase_b = fixtures.phase(tournament_b.id).await;
    let round_b = fixtures.round(phase_b.id).await;
    let active_round_b = fixtures.round(phase_b.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let resource_admin = fixtures.admin_for_tournament(tournament_b.id).await;
    let dual_admin = fixtures.admin_for_tournament(tournament_a.id).await;
    fixtures
        .tournament_admin(tournament_b.id, dual_admin.id)
        .await;

    let unassigned_token = admin_token(&unassigned_admin);
    let resource_token = admin_token(&resource_admin);
    let dual_token = admin_token(&dual_admin);

    let mismatched_phase_uri = format!(
        "/tournaments/{}/phases/{}",
        tournament_a.id, active_phase_b.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &mismatched_phase_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "mismatched phase read must hide the out-of-tournament resource: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &mismatched_phase_uri,
        Some(&dual_token),
        Some(json!({"name": "must not persist"})),
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "mismatched phase update must hide the out-of-tournament resource: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &mismatched_phase_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "mismatched phase delete must hide the out-of-tournament resource: {body}"
    );
    assert!(!phase_is_deleted(&test.db, active_phase_b.id).await);

    soft_delete_phase(&test.db, phase_b.clone()).await;
    soft_delete_round(&test.db, round_b.clone()).await;

    let phase_restore_uri = format!(
        "/tournaments/{}/phases/{}/restore",
        tournament_b.id, phase_b.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &phase_restore_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned phase restore allowed: {body}"
    );
    assert!(phase_is_deleted(&test.db, phase_b.id).await);

    let mismatched_phase_restore_uri = format!(
        "/tournaments/{}/phases/{}/restore",
        tournament_a.id, phase_b.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &mismatched_phase_restore_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "mismatched phase restore must hide the out-of-tournament resource: {body}"
    );
    assert!(phase_is_deleted(&test.db, phase_b.id).await);

    let round_restore_uri = format!("/phases/{}/rounds/{}/restore", phase_b.id, round_b.id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &round_restore_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned round restore allowed: {body}"
    );
    assert!(round_is_deleted(&test.db, round_b.id).await);

    let wrong_phase_round_restore_uri =
        format!("/phases/{}/rounds/{}/restore", phase_a.id, round_b.id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &wrong_phase_round_restore_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "wrong-phase round restore must hide the out-of-scope round: {body}"
    );
    assert!(round_is_deleted(&test.db, round_b.id).await);

    let wrong_phase_round_update_uri =
        format!("/phases/{}/rounds/{}", phase_a.id, active_round_b.id);
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &wrong_phase_round_update_uri,
        Some(&dual_token),
        Some(json!({"name": "must not persist"})),
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "wrong-phase round update must hide the out-of-scope round: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &phase_restore_uri,
        Some(&resource_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned phase restore failed: {body}"
    );
    assert!(!phase_is_deleted(&test.db, phase_b.id).await);

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &round_restore_uri,
        Some(&resource_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned round restore failed: {body}"
    );
    assert!(!round_is_deleted(&test.db, round_b.id).await);

    test.cleanup().await;
}

#[tokio::test]
async fn group_standings_require_tournament_access_and_path_binding() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let group = fixtures.group(fixture.tournament.id).await;
    let other_group = fixtures.group(other_fixture.tournament.id).await;
    fixtures.group_member(group.id, fixture.pair.id).await;
    fixtures.group_standing(group.id, fixture.pair.id).await;
    fixtures
        .group_member(other_group.id, other_fixture.pair.id)
        .await;
    fixtures
        .group_standing(other_group.id, other_fixture.pair.id)
        .await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let dual_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    fixtures
        .tournament_admin(other_fixture.tournament.id, dual_admin.id)
        .await;

    let assigned_token = admin_token(&assigned_admin);
    let unassigned_token = admin_token(&unassigned_admin);
    let dual_token = admin_token(&dual_admin);

    let all_uri = format!("/tournaments/{}/groups/standings", fixture.tournament.id);
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &all_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned all-standings read failed: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &all_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned all-standings read allowed: {body}"
    );

    let group_uri = format!(
        "/tournaments/{}/groups/{}/standings",
        fixture.tournament.id, group.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &group_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned group-standings read failed: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &group_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned group-standings read allowed: {body}"
    );

    let mismatch_uri = format!(
        "/tournaments/{}/groups/{}/standings",
        fixture.tournament.id, other_group.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &mismatch_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "mismatched group-standings read must hide the out-of-tournament group: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn second_place_generation_requires_admin_role_and_assignment() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    fixtures.knockout_phase(fixture.tournament.id, 1).await;
    let group = fixtures.group(fixture.tournament.id).await;
    fixtures.group_member(group.id, fixture.pair.id).await;
    let standing = fixtures.group_standing(group.id, fixture.pair.id).await;
    let mut standing_active = standing.into_active_model();
    standing_active.position = Set(Some(2));
    standing_active
        .update(&test.db)
        .await
        .expect("failed to set second-place standing");

    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let viewer = fixtures.viewer().await;
    fixtures
        .tournament_admin(fixture.tournament.id, viewer.id)
        .await;

    let generate_uri = format!(
        "/tournaments/{}/second-place-rankings/generate",
        fixture.tournament.id
    );
    let list_uri = format!(
        "/tournaments/{}/second-place-rankings",
        fixture.tournament.id
    );

    let (status, body) = call_app(&test.app, Method::GET, &list_uri, None, None).await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "unprefixed second-place read remained public: {body}"
    );

    let viewer_token = viewer_token(&viewer);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &generate_uri,
        Some(&viewer_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "viewer generation allowed: {body}"
    );

    let unassigned_token = admin_token(&unassigned_admin);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &generate_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned generation allowed: {body}"
    );
    let count = second_place_ranking::Entity::find()
        .filter(second_place_ranking::Column::TournamentId.eq(fixture.tournament.id))
        .count(&test.db)
        .await
        .expect("failed to count rankings");
    assert_eq!(0, count);

    let assigned_token = admin_token(&assigned_admin);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &generate_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "assigned generation failed: {body}");
    let count = second_place_ranking::Entity::find()
        .filter(second_place_ranking::Column::TournamentId.eq(fixture.tournament.id))
        .count(&test.db)
        .await
        .expect("failed to count rankings");
    assert_eq!(1, count);

    test.cleanup().await;
}

#[tokio::test]
async fn standings_positions_skip_soft_deleted_pairs() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let group = fixtures.group(fixture.tournament.id).await;
    fixtures.group_member(group.id, fixture.pair.id).await;
    let leading_active_standing = fixtures.group_standing(group.id, fixture.pair.id).await;
    set_standing_results(&test.db, leading_active_standing, 5, 5, 15).await;

    let active_community = fixtures.community(fixture.tournament.id).await;
    let active_player1 = fixtures
        .player(fixture.tournament.id, active_community.id)
        .await;
    let active_player2 = fixtures
        .player(fixture.tournament.id, active_community.id)
        .await;
    let active_pair = fixtures
        .player_pair(fixture.tournament.id, active_player1.id, active_player2.id)
        .await;
    fixtures.group_member(group.id, active_pair.id).await;
    let trailing_active_standing = fixtures.group_standing(group.id, active_pair.id).await;
    set_standing_results(&test.db, trailing_active_standing, 4, 4, 12).await;

    let withdrawn_community = fixtures.community(fixture.tournament.id).await;
    let withdrawn_player1 = fixtures
        .player(fixture.tournament.id, withdrawn_community.id)
        .await;
    let withdrawn_player2 = fixtures
        .player(fixture.tournament.id, withdrawn_community.id)
        .await;
    let withdrawn_pair = fixtures
        .player_pair(
            fixture.tournament.id,
            withdrawn_player1.id,
            withdrawn_player2.id,
        )
        .await;
    fixtures.group_member(group.id, withdrawn_pair.id).await;
    let withdrawn_standing = fixtures.group_standing(group.id, withdrawn_pair.id).await;
    set_standing_results(&test.db, withdrawn_standing.clone(), 10, 10, 30).await;
    set_second_place_position(&test.db, withdrawn_standing).await;
    soft_delete_pair(&test.db, withdrawn_pair.clone()).await;

    let db_arc = Arc::new(test.db.clone());
    let access_policy = Arc::new(TournamentAccessPolicy::new(db_arc.clone()));
    let service = GroupStandingService::new(
        Arc::new(SeaGroupStandingRepository::new(db_arc.clone())),
        Arc::new(SeaGroupRepository::new(db_arc.clone())),
        Arc::new(SeaMatchRepository::new(db_arc)),
        access_policy,
    );
    service
        .calculate_positions(group.id)
        .await
        .expect("position calculation failed");

    assert_eq!(
        Some(1),
        standing_position(&test.db, group.id, fixture.pair.id).await
    );
    assert_eq!(
        Some(2),
        standing_position(&test.db, group.id, active_pair.id).await
    );
    assert_eq!(
        None,
        standing_position(&test.db, group.id, withdrawn_pair.id).await,
        "soft-deleted pair should not retain a stale calculated position"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn second_place_generation_excludes_deleted_pairs_and_groups() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    fixtures.knockout_phase(fixture.tournament.id, 3).await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;

    let active_group = fixtures.group(fixture.tournament.id).await;
    fixtures
        .group_member(active_group.id, fixture.pair.id)
        .await;
    let active_standing = fixtures
        .group_standing(active_group.id, fixture.pair.id)
        .await;
    set_second_place_position(&test.db, active_standing).await;

    let withdrawn_community = fixtures.community(fixture.tournament.id).await;
    let withdrawn_player1 = fixtures
        .player(fixture.tournament.id, withdrawn_community.id)
        .await;
    let withdrawn_player2 = fixtures
        .player(fixture.tournament.id, withdrawn_community.id)
        .await;
    let withdrawn_pair = fixtures
        .player_pair(
            fixture.tournament.id,
            withdrawn_player1.id,
            withdrawn_player2.id,
        )
        .await;
    let withdrawn_pair_group = fixtures.group(fixture.tournament.id).await;
    fixtures
        .group_member(withdrawn_pair_group.id, withdrawn_pair.id)
        .await;
    let withdrawn_standing = fixtures
        .group_standing(withdrawn_pair_group.id, withdrawn_pair.id)
        .await;
    set_second_place_position(&test.db, withdrawn_standing).await;
    soft_delete_pair(&test.db, withdrawn_pair).await;

    let deleted_group_community = fixtures.community(fixture.tournament.id).await;
    let deleted_group_player1 = fixtures
        .player(fixture.tournament.id, deleted_group_community.id)
        .await;
    let deleted_group_player2 = fixtures
        .player(fixture.tournament.id, deleted_group_community.id)
        .await;
    let deleted_group_pair = fixtures
        .player_pair(
            fixture.tournament.id,
            deleted_group_player1.id,
            deleted_group_player2.id,
        )
        .await;
    let deleted_group = fixtures.group(fixture.tournament.id).await;
    fixtures
        .group_member(deleted_group.id, deleted_group_pair.id)
        .await;
    let deleted_group_standing = fixtures
        .group_standing(deleted_group.id, deleted_group_pair.id)
        .await;
    set_second_place_position(&test.db, deleted_group_standing).await;
    soft_delete_group(&test.db, deleted_group).await;

    let assigned_token = admin_token(&assigned_admin);
    let generate_uri = format!(
        "/tournaments/{}/second-place-rankings/generate",
        fixture.tournament.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &generate_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "assigned generation failed: {body}");

    let rankings = second_place_ranking::Entity::find()
        .filter(second_place_ranking::Column::TournamentId.eq(fixture.tournament.id))
        .all(&test.db)
        .await
        .expect("failed to load generated rankings");
    assert_eq!(
        vec![fixture.pair.id],
        rankings
            .iter()
            .map(|ranking| ranking.pair_id)
            .collect::<Vec<_>>(),
        "generation included a soft-deleted pair or group: {rankings:?}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn core_nested_resources_enforce_path_binding_and_safe_restore() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let court = fixtures.court(other_fixture.tournament.id).await;
    let group = fixtures.group(other_fixture.tournament.id).await;
    let dual_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    fixtures
        .tournament_admin(other_fixture.tournament.id, dual_admin.id)
        .await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let dual_token = admin_token(&dual_admin);
    let unassigned_token = admin_token(&unassigned_admin);

    for segment in ["communities", "players", "courts", "groups", "player-pairs"] {
        let list_uri = format!("/tournaments/{}/{segment}", fixture.tournament.id);
        let (status, body) = call_app(
            &test.app,
            Method::GET,
            &list_uri,
            Some(&unassigned_token),
            None,
        )
        .await;
        assert_eq!(
            StatusCode::FORBIDDEN,
            status,
            "unassigned {segment} list allowed: {body}"
        );
    }

    let resources = vec![
        ("communities", other_fixture.community.id),
        ("players", other_fixture.player1.id),
        ("courts", court.id),
        ("groups", group.id),
    ];

    for (segment, resource_id) in &resources {
        let mismatch_uri = format!(
            "/tournaments/{}/{}/{}",
            fixture.tournament.id, segment, resource_id
        );
        for method in [Method::GET, Method::PUT, Method::DELETE] {
            let body = if method == Method::PUT {
                Some(json!({}))
            } else {
                None
            };
            let (status, body) = call_app(
                &test.app,
                method.clone(),
                &mismatch_uri,
                Some(&dual_token),
                body,
            )
            .await;
            assert_eq!(
                StatusCode::NOT_FOUND,
                status,
                "mismatched {segment} {} must hide the out-of-tournament resource: {body}",
                method.as_str()
            );
        }
    }

    soft_delete_community(&test.db, other_fixture.community.clone()).await;
    soft_delete_player(&test.db, other_fixture.player1.clone()).await;
    soft_delete_court(&test.db, court.clone()).await;
    soft_delete_group(&test.db, group.clone()).await;

    for (segment, resource_id) in &resources {
        let mismatch_restore_uri = format!(
            "/tournaments/{}/{}/{}/restore",
            fixture.tournament.id, segment, resource_id
        );
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &mismatch_restore_uri,
            Some(&dual_token),
            None,
        )
        .await;
        assert_eq!(
            StatusCode::NOT_FOUND,
            status,
            "mismatched {segment} restore must hide the out-of-tournament resource: {body}"
        );
    }
    assert!(community_is_deleted(&test.db, other_fixture.community.id).await);
    assert!(player_is_deleted(&test.db, other_fixture.player1.id).await);
    assert!(court_is_deleted(&test.db, court.id).await);
    assert!(group_is_deleted(&test.db, group.id).await);

    for (segment, resource_id) in &resources {
        let correct_restore_uri = format!(
            "/tournaments/{}/{}/{}/restore",
            other_fixture.tournament.id, segment, resource_id
        );
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &correct_restore_uri,
            Some(&dual_token),
            None,
        )
        .await;
        assert_eq!(
            StatusCode::OK,
            status,
            "correct {segment} restore failed: {body}"
        );
    }
    assert!(!community_is_deleted(&test.db, other_fixture.community.id).await);
    assert!(!player_is_deleted(&test.db, other_fixture.player1.id).await);
    assert!(!court_is_deleted(&test.db, court.id).await);
    assert!(!group_is_deleted(&test.db, group.id).await);

    let player_uri = format!(
        "/tournaments/{}/players/{}",
        other_fixture.tournament.id, other_fixture.player1.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &player_uri,
        Some(&dual_token),
        Some(json!({"community_id": fixture.community.id})),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "cross-tournament player community accepted: {body}"
    );

    let players_uri = format!("/tournaments/{}/players", other_fixture.tournament.id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &players_uri,
        Some(&dual_token),
        Some(json!({
            "community_id": fixture.community.id,
            "name": "cross tournament player",
            "phone": null
        })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "cross-tournament create community accepted: {body}"
    );

    let group_uri = format!(
        "/tournaments/{}/groups/{}",
        other_fixture.tournament.id, group.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &group_uri,
        Some(&dual_token),
        Some(json!({"pair_ids": [fixture.pair.id]})),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "cross-tournament group pair accepted: {body}"
    );

    let pairs_uri = format!("/tournaments/{}/player-pairs", other_fixture.tournament.id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &pairs_uri,
        Some(&dual_token),
        Some(json!({
            "player1_id": fixture.player1.id,
            "player2_id": other_fixture.player2.id,
            "status": "active",
            "notes": null
        })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "cross-tournament pair create accepted: {body}"
    );

    let pair_uri = format!(
        "/tournaments/{}/player-pairs/{}",
        other_fixture.tournament.id, other_fixture.pair.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &pair_uri,
        Some(&dual_token),
        Some(json!({"player1_id": fixture.player1.id})),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "cross-tournament pair update accepted: {body}"
    );
    let persisted_pair = player_pairs::Entity::find_by_id(other_fixture.pair.id)
        .one(&test.db)
        .await
        .expect("failed to reload pair")
        .expect("pair missing");
    assert_eq!(other_fixture.pair.player1_id, persisted_pair.player1_id);

    test.cleanup().await;
}

#[tokio::test]
async fn match_mutations_enforce_path_binding_and_child_tournament_ownership() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let knockout_phase = fixtures.knockout_phase(fixture.tournament.id, 0).await;
    let round = fixtures.round(phase.id).await;
    let other_phase = fixtures.phase(other_fixture.tournament.id).await;
    let other_round = fixtures.round(other_phase.id).await;
    let match_ = fixtures
        .match_(fixture.tournament.id, round.id, None, None)
        .await;
    let player3 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let player4 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let second_pair = fixtures
        .player_pair(fixture.tournament.id, player3.id, player4.id)
        .await;
    let seeded_match = fixtures
        .match_(
            fixture.tournament.id,
            round.id,
            Some(fixture.pair.id),
            Some(second_pair.id),
        )
        .await;
    let other_match = fixtures
        .match_(other_fixture.tournament.id, other_round.id, None, None)
        .await;
    let court = fixtures.court(fixture.tournament.id).await;
    let other_court = fixtures.court(other_fixture.tournament.id).await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let dual_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    fixtures
        .tournament_admin(other_fixture.tournament.id, dual_admin.id)
        .await;

    let assigned_token = admin_token(&assigned_admin);
    let unassigned_token = admin_token(&unassigned_admin);
    let dual_token = admin_token(&dual_admin);

    let list_uri = format!("/tournaments/{}/matches", fixture.tournament.id);
    let detail_uri = format!(
        "/tournaments/{}/matches/{}",
        fixture.tournament.id, match_.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &list_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "assigned match list failed: {body}");
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &format!("{list_uri}?status=not-a-status"),
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "invalid administrative match status did not fail: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &detail_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned match detail failed: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &list_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned match list allowed: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &detail_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned match detail allowed: {body}"
    );

    let mismatch_base = format!(
        "/tournaments/{}/matches/{}",
        fixture.tournament.id, other_match.id
    );
    let operations = vec![
        (Method::GET, mismatch_base.clone(), None),
        (Method::PATCH, mismatch_base.clone(), Some(json!({}))),
        (
            Method::POST,
            format!("{mismatch_base}/seed"),
            Some(json!({})),
        ),
        (Method::DELETE, format!("{mismatch_base}/seed/a"), None),
        (Method::DELETE, format!("{mismatch_base}/seed/b"), None),
        (Method::POST, format!("{mismatch_base}/start"), None),
        (
            Method::POST,
            format!("{mismatch_base}/complete"),
            Some(json!({
                "winner_id": other_fixture.pair.id,
                "winner_score": 21,
                "loser_score": 10,
                "shuttles_used": null
            })),
        ),
        (
            Method::POST,
            format!("{mismatch_base}/walkover"),
            Some(json!({
                "winner_id": other_fixture.pair.id,
                "walkover_reason": "injury",
                "winner_score": 21,
                "loser_score": 0
            })),
        ),
        (
            Method::POST,
            format!("{mismatch_base}/correct-score"),
            Some(json!({
                "winner_id": other_fixture.pair.id,
                "winner_score": 21,
                "loser_score": 11,
                "shuttles_used": null
            })),
        ),
        (Method::POST, format!("{mismatch_base}/reset"), None),
        (
            Method::POST,
            format!("{mismatch_base}/clear-schedule"),
            None,
        ),
    ];

    for (method, uri, body) in operations {
        let (status, response) =
            call_app(&test.app, method.clone(), &uri, Some(&dual_token), body).await;
        assert_eq!(
            StatusCode::NOT_FOUND,
            status,
            "mismatched match {} must hide the out-of-tournament resource: {response}",
            method.as_str()
        );
    }
    let persisted = match_entity::Entity::find_by_id(other_match.id)
        .one(&test.db)
        .await
        .expect("failed to reload match")
        .expect("match missing");
    assert_eq!("pending", persisted.status);
    assert!(persisted.pair_a_id.is_none());
    assert!(persisted.court_id.is_none());

    async fn match_count(db: &sea_orm::DatabaseConnection, tournament_id: Uuid) -> u64 {
        match_entity::Entity::find()
            .filter(match_entity::Column::TournamentId.eq(tournament_id))
            .count(db)
            .await
            .expect("failed to count matches")
    }

    let create_uri = format!("/tournaments/{}/matches", fixture.tournament.id);
    let base_create = json!({
        "round_id": round.id,
        "next_match_id": null,
        "next_match_slot": null,
        "pair_a_id": null,
        "pair_b_id": null,
        "court_id": null,
        "points_to_win": 21,
        "scheduled_at": null,
        "shuttles_used": null
    });
    let invalid_creates = vec![
        ("round", json!({"round_id": other_round.id})),
        ("pair", json!({"pair_a_id": other_fixture.pair.id})),
        ("court", json!({"court_id": other_court.id})),
        (
            "next_match",
            json!({"next_match_id": other_match.id, "next_match_slot": "pair_a"}),
        ),
    ];
    for (label, patch) in invalid_creates {
        let mut body = base_create.clone();
        body.as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
        let before = match_count(&test.db, fixture.tournament.id).await;
        let (status, response) = call_app(
            &test.app,
            Method::POST,
            &create_uri,
            Some(&assigned_token),
            Some(body),
        )
        .await;
        assert_eq!(
            StatusCode::BAD_REQUEST,
            status,
            "cross-tournament {label} reference accepted: {response}"
        );
        assert_eq!(before, match_count(&test.db, fixture.tournament.id).await);
    }

    let (status, response) = call_app(
        &test.app,
        Method::POST,
        &create_uri,
        Some(&assigned_token),
        Some(base_create),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "valid match create failed: {response}"
    );

    let update_uri = format!(
        "/tournaments/{}/matches/{}",
        fixture.tournament.id, match_.id
    );
    let (status, response) = call_app(
        &test.app,
        Method::PATCH,
        &update_uri,
        Some(&assigned_token),
        Some(json!({"court_id": other_court.id})),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "cross-tournament court update accepted: {response}"
    );
    let persisted = match_entity::Entity::find_by_id(match_.id)
        .one(&test.db)
        .await
        .expect("failed to reload match")
        .expect("match missing");
    assert!(persisted.court_id.is_none());

    let (status, response) = call_app(
        &test.app,
        Method::PATCH,
        &update_uri,
        Some(&assigned_token),
        Some(json!({"court_id": court.id})),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "valid court update failed: {response}"
    );

    let bracket_uri = format!("/tournaments/{}/brackets/generate", fixture.tournament.id);
    let bracket_body = json!({
        "phase_id": knockout_phase.id,
        "rounds": [{
            "name": "Final",
            "sequence": 1,
            "match_count": 1,
            "points_to_win": 21
        }],
        "second_place_slots": 0,
        "include_third_place_match": false
    });
    let before_matches = match_count(&test.db, fixture.tournament.id).await;
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &bracket_uri,
        Some(&unassigned_token),
        Some(bracket_body),
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned bracket generation allowed: {body}"
    );
    assert_eq!(
        before_matches,
        match_count(&test.db, fixture.tournament.id).await
    );

    let start_uri = format!(
        "/tournaments/{}/matches/{}/start",
        fixture.tournament.id, seeded_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &start_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "seeded match start failed: {body}");

    let complete_uri = format!(
        "/tournaments/{}/matches/{}/complete",
        fixture.tournament.id, seeded_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &complete_uri,
        Some(&assigned_token),
        Some(json!({
            "winner_id": other_fixture.pair.id,
            "winner_score": 21,
            "loser_score": 10,
            "shuttles_used": null
        })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "cross-tournament winner accepted: {body}"
    );
    let persisted = match_entity::Entity::find_by_id(seeded_match.id)
        .one(&test.db)
        .await
        .expect("failed to reload seeded match")
        .expect("seeded match missing");
    assert_eq!("ongoing", persisted.status);
    assert!(persisted.winner_id.is_none());

    let seed_uri = format!(
        "/tournaments/{}/matches/{}/seed",
        fixture.tournament.id, match_.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &seed_uri,
        Some(&assigned_token),
        Some(json!({
            "pair_a_id": fixture.pair.id,
            "pair_b_id": second_pair.id
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "match seed failed: {body}");

    let unseed_a_uri = format!(
        "/tournaments/{}/matches/{}/seed/a",
        fixture.tournament.id, match_.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &unseed_a_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "match unseed A failed: {body}");
    let persisted = match_entity::Entity::find_by_id(match_.id)
        .one(&test.db)
        .await
        .expect("failed to reload unseeded match")
        .expect("unseeded match missing");
    assert!(persisted.pair_a_id.is_none());
    assert_eq!(Some(second_pair.id), persisted.pair_b_id);

    let reset_uri = format!(
        "/tournaments/{}/matches/{}/reset",
        fixture.tournament.id, seeded_match.id
    );
    let clear_schedule_uri = format!(
        "/tournaments/{}/matches/{}/clear-schedule",
        fixture.tournament.id, seeded_match.id
    );
    let unseed_b_uri = format!(
        "/tournaments/{}/matches/{}/seed/b",
        fixture.tournament.id, match_.id
    );
    for (method, uri) in [
        (Method::DELETE, unseed_b_uri.clone()),
        (Method::POST, reset_uri.clone()),
        (Method::POST, clear_schedule_uri.clone()),
    ] {
        let (status, body) = call_app(&test.app, method.clone(), &uri, None, None).await;
        assert_eq!(
            StatusCode::UNAUTHORIZED,
            status,
            "anonymous {} {} did not fail: {body}",
            method.as_str(),
            uri
        );
    }
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &reset_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned match reset allowed: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &reset_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "match reset failed: {body}");
    let persisted = match_entity::Entity::find_by_id(seeded_match.id)
        .one(&test.db)
        .await
        .expect("failed to reload reset match")
        .expect("reset match missing");
    assert_eq!("pending", persisted.status);
    assert!(persisted.winner_id.is_none());
    assert!(persisted.started_at.is_none());

    let schedule_update_uri = format!(
        "/tournaments/{}/matches/{}",
        fixture.tournament.id, seeded_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::PATCH,
        &schedule_update_uri,
        Some(&assigned_token),
        Some(json!({"court_id": court.id})),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "match schedule setup failed: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &clear_schedule_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "match clear-schedule failed: {body}"
    );
    let persisted = match_entity::Entity::find_by_id(seeded_match.id)
        .one(&test.db)
        .await
        .expect("failed to reload schedule-cleared match")
        .expect("schedule-cleared match missing");
    assert!(persisted.court_id.is_none());
    assert!(persisted.scheduled_at.is_none());

    test.cleanup().await;
}

#[tokio::test]
async fn match_lifecycle_updates_preserve_bracket_wiring() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let player3 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let player4 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let second_pair = fixtures
        .player_pair(fixture.tournament.id, player3.id, player4.id)
        .await;
    let source_match = fixtures
        .match_(fixture.tournament.id, round.id, None, None)
        .await;
    let target_match = fixtures
        .match_(fixture.tournament.id, round.id, None, None)
        .await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let assigned_token = admin_token(&assigned_admin);

    let mut wired = source_match.clone().into_active_model();
    wired.next_match_id = Set(Some(target_match.id));
    wired.next_match_slot = Set(Some("pair_a".to_string()));
    wired
        .update(&test.db)
        .await
        .expect("failed to wire source match");

    let seed_uri = format!(
        "/tournaments/{}/matches/{}/seed",
        fixture.tournament.id, source_match.id
    );
    let seed_body = json!({
        "pair_a_id": fixture.pair.id,
        "pair_b_id": second_pair.id
    });
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &seed_uri,
        Some(&assigned_token),
        Some(seed_body.clone()),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "wiring seed failed: {body}");
    assert_match_wiring(&test.db, source_match.id, target_match.id, "seed").await;

    let unseed_a_uri = format!(
        "/tournaments/{}/matches/{}/seed/a",
        fixture.tournament.id, source_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &unseed_a_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "wiring unseed failed: {body}");
    assert_eq!(
        "pending", body["data"]["status"],
        "unseeded match status was not preserved as pending: {body}"
    );
    assert_match_wiring(&test.db, source_match.id, target_match.id, "unseed").await;

    let pending_list_uri = format!(
        "/tournaments/{}/matches?status=pending",
        fixture.tournament.id
    );
    let (pending_status, pending_body) = call_app(
        &test.app,
        Method::GET,
        &pending_list_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        pending_status,
        "pending match status filter failed: {pending_body}"
    );
    assert!(
        pending_body["data"]["items"]
            .as_array()
            .expect("pending match list must be an array")
            .iter()
            .any(|item| item["id"] == source_match.id.to_string()),
        "unseeded match missing from pending status filter: {pending_body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &seed_uri,
        Some(&assigned_token),
        Some(seed_body),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "wiring re-seed failed: {body}");

    let start_uri = format!(
        "/tournaments/{}/matches/{}/start",
        fixture.tournament.id, source_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &start_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "wiring start failed: {body}");
    assert_match_wiring(&test.db, source_match.id, target_match.id, "start").await;

    let reset_uri = format!(
        "/tournaments/{}/matches/{}/reset",
        fixture.tournament.id, source_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &reset_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "wiring reset failed: {body}");
    assert_match_wiring(&test.db, source_match.id, target_match.id, "reset").await;

    test.cleanup().await;
}

#[tokio::test]
async fn protected_registration_delete_authorizes_before_mutation() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let dual_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    fixtures
        .tournament_admin(other_fixture.tournament.id, dual_admin.id)
        .await;
    let unassigned_token = admin_token(&unassigned_admin);
    let dual_token = admin_token(&dual_admin);

    async fn registration_count(db: &sea_orm::DatabaseConnection, player_id: Uuid) -> u64 {
        player_registration::Entity::find()
            .filter(player_registration::Column::PlayerId.eq(player_id))
            .count(db)
            .await
            .expect("failed to count registrations")
    }

    let register_uri = format!(
        "/public/tournaments/{}/player-registrations/{}/register",
        other_fixture.tournament.id, other_fixture.player1.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &register_uri,
        None,
        Some(json!({})),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "public registration setup failed: {body}"
    );
    assert_eq!(
        1,
        registration_count(&test.db, other_fixture.player1.id).await
    );

    let correct_delete_uri = format!(
        "/tournaments/{}/player-registrations/{}/register",
        other_fixture.tournament.id, other_fixture.player1.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &correct_delete_uri,
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned registration delete allowed: {body}"
    );
    assert_eq!(
        1,
        registration_count(&test.db, other_fixture.player1.id).await
    );

    let mismatch_delete_uri = format!(
        "/tournaments/{}/player-registrations/{}/register",
        fixture.tournament.id, other_fixture.player1.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &mismatch_delete_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "mismatched registration delete must hide the out-of-tournament player: {body}"
    );
    assert_eq!(
        1,
        registration_count(&test.db, other_fixture.player1.id).await
    );

    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &correct_delete_uri,
        Some(&dual_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "assigned registration delete failed: {body}"
    );
    assert_eq!(
        0,
        registration_count(&test.db, other_fixture.player1.id).await
    );

    test.cleanup().await;
}
