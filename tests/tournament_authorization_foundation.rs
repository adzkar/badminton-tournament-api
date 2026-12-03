mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::error::AppError;
use badminton_tournament_api::infrastructure::database::entities::{
    prize_rank as prize_rank_entity, transaction as transaction_entity, users,
};
use badminton_tournament_api::services::tournament_access_policy::{
    TournamentAccessPolicy, TournamentActor,
};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, TransactionTrait};
use serde_json::json;
use uuid::Uuid;

fn admin_token(user: &users::Model) -> String {
    bearer_token(user.id, &user.email, &["admin"])
}

fn superadmin_token(user: &users::Model) -> String {
    bearer_token(user.id, &user.email, &["superadmin"])
}

fn viewer_token(user: &users::Model) -> String {
    bearer_token(user.id, &user.email, &["viewer"])
}

async fn transaction_count(db: &sea_orm::DatabaseConnection, tournament_id: Uuid) -> u64 {
    transaction_entity::Entity::find()
        .filter(transaction_entity::Column::TournamentId.eq(tournament_id))
        .count(db)
        .await
        .expect("failed to count transactions")
}

async fn prize_rank_count(db: &sea_orm::DatabaseConnection, tournament_id: Uuid) -> u64 {
    prize_rank_entity::Entity::find()
        .filter(prize_rank_entity::Column::TournamentId.eq(tournament_id))
        .count(db)
        .await
        .expect("failed to count prize ranks")
}

#[tokio::test]
async fn access_policy_is_transaction_capable_and_enforces_binding() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let tournament = fixtures.tournament(Some(superadmin.id)).await;
    let other_tournament = fixtures.tournament(Some(superadmin.id)).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let actor = TournamentActor {
        user_id: Some(admin.id),
        is_superadmin: false,
    };

    let txn = test.db.begin().await.expect("failed to begin transaction");
    TournamentAccessPolicy::require_access_with(&txn, actor, tournament.id)
        .await
        .expect("assigned admin should be authorized inside a transaction");
    TournamentAccessPolicy::require_resource_access_with(&txn, actor, None, tournament.id)
        .await
        .expect("derived tournament access should use the resource tournament");

    let mismatch = TournamentAccessPolicy::require_resource_access_with(
        &txn,
        actor,
        Some(other_tournament.id),
        tournament.id,
    )
    .await
    .expect_err("path/resource tournament mismatch must be forbidden");
    assert!(matches!(mismatch, AppError::Forbidden));

    let missing_user = TournamentAccessPolicy::require_access_with(
        &txn,
        TournamentActor {
            user_id: None,
            is_superadmin: true,
        },
        tournament.id,
    )
    .await
    .expect_err("missing user context must fail closed even for superadmin claims");
    assert!(matches!(missing_user, AppError::Forbidden));
    txn.rollback()
        .await
        .expect("failed to roll back transaction");

    test.cleanup().await;
}

#[tokio::test]
async fn tournament_detail_matches_list_scoping() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let tournament = fixtures.tournament(Some(superadmin.id)).await;
    let assigned_admin = fixtures.admin_for_tournament(tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;

    let assigned_token = admin_token(&assigned_admin);
    let unassigned_token = admin_token(&unassigned_admin);
    let detail_uri = format!("/tournaments/{}", tournament.id);

    let (status, body) = call_app(&test.app, Method::GET, &detail_uri, None, None).await;
    assert_eq!(
        StatusCode::UNAUTHORIZED,
        status,
        "anonymous tournament detail should be a clean authentication rejection: {body}"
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
        "assigned admin detail failed: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::GET,
        "/tournaments",
        Some(&unassigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "unassigned admin list failed: {body}"
    );
    assert_eq!(0, body["data"]["total"].as_i64().unwrap_or(-1));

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
        "unassigned admin detail should match list scoping: {body}"
    );

    let superadmin_token = superadmin_token(&superadmin);
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &detail_uri,
        Some(&superadmin_token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "superadmin detail failed: {body}");

    test.cleanup().await;
}

#[tokio::test]
async fn community_list_denies_unassigned_admin_and_hides_binding_mismatch() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let tournament = fixtures.tournament(Some(superadmin.id)).await;
    let other_tournament = fixtures.tournament(Some(superadmin.id)).await;
    let community = fixtures.community(tournament.id).await;
    let other_community = fixtures.community(other_tournament.id).await;
    let assigned_admin = fixtures.admin_for_tournament(tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let dual_admin = fixtures.admin_for_tournament(tournament.id).await;
    fixtures
        .tournament_admin(other_tournament.id, dual_admin.id)
        .await;

    let list_uri = format!("/tournaments/{}/communities", tournament.id);
    let assigned_token = admin_token(&assigned_admin);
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
        "assigned community list failed: {body}"
    );
    assert_eq!(
        community.id.to_string(),
        body["data"]["items"][0]["id"].as_str().unwrap_or_default()
    );

    let unassigned_token = admin_token(&unassigned_admin);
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
        "unassigned admin must not receive a broad community list: {body}"
    );

    let mismatch_uri = format!(
        "/tournaments/{}/communities/{}",
        tournament.id, other_community.id
    );
    let dual_token = admin_token(&dual_admin);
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
        "community path/resource mismatch must be indistinguishable from a missing resource: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn unassigned_direct_resource_reads_do_not_leak_existence() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let transaction_type = fixtures.transaction_type_id("registration_fee").await as i32;
    let transaction = fixtures
        .transaction(
            fixture.tournament.id,
            fixture.player1.id,
            transaction_type,
            superadmin.id,
        )
        .await;
    let prize_rank = fixtures
        .prize_rank(fixture.tournament.id, fixture.pair.id)
        .await;
    let unassigned_token = admin_token(&unassigned_admin);
    let tournament_id = fixture.tournament.id;

    let existing_uris = [
        format!(
            "/tournaments/{}/communities/{}",
            tournament_id, fixture.community.id
        ),
        format!(
            "/tournaments/{}/transactions/{}",
            tournament_id, transaction.id
        ),
        format!(
            "/tournaments/{}/prize-ranks/{}",
            tournament_id, prize_rank.id
        ),
        format!(
            "/tournaments/{}/billing/players/{}/receipts",
            tournament_id, fixture.player1.id
        ),
        format!(
            "/tournaments/{}/billing/communities/{}/receipts",
            tournament_id, fixture.community.id
        ),
    ];
    let missing_uris = [
        format!(
            "/tournaments/{}/communities/{}",
            tournament_id,
            Uuid::new_v4()
        ),
        format!(
            "/tournaments/{}/transactions/{}",
            tournament_id,
            Uuid::new_v4()
        ),
        format!(
            "/tournaments/{}/prize-ranks/{}",
            tournament_id,
            Uuid::new_v4()
        ),
        format!(
            "/tournaments/{}/billing/players/{}/receipts",
            tournament_id,
            Uuid::new_v4()
        ),
        format!(
            "/tournaments/{}/billing/communities/{}/receipts",
            tournament_id,
            Uuid::new_v4()
        ),
    ];

    for uri in existing_uris.into_iter().chain(missing_uris) {
        let (status, body) =
            call_app(&test.app, Method::GET, &uri, Some(&unassigned_token), None).await;
        assert_eq!(
            StatusCode::FORBIDDEN,
            status,
            "unassigned direct resource read must be uniformly forbidden for {uri}: {body}"
        );
    }

    test.cleanup().await;
}

#[tokio::test]
async fn transactions_require_assignment_and_path_binding() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let transaction_type = fixtures.transaction_type_id("registration_fee").await as i32;
    let transaction = fixtures
        .transaction(
            other_fixture.tournament.id,
            other_fixture.player1.id,
            transaction_type,
            superadmin.id,
        )
        .await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let resource_admin = fixtures
        .admin_for_tournament(other_fixture.tournament.id)
        .await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let dual_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    fixtures
        .tournament_admin(other_fixture.tournament.id, dual_admin.id)
        .await;
    let viewer = fixtures.viewer().await;

    let own_transaction = fixtures
        .transaction(
            fixture.tournament.id,
            fixture.player1.id,
            transaction_type,
            superadmin.id,
        )
        .await;
    let list_uri = format!("/tournaments/{}/transactions", fixture.tournament.id);
    let detail_uri = format!(
        "/tournaments/{}/transactions/{}",
        fixture.tournament.id, own_transaction.id
    );

    let assigned_token = admin_token(&assigned_admin);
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
        "assigned transaction list failed: {body}"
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
        "assigned transaction detail failed: {body}"
    );

    let unassigned_token = admin_token(&unassigned_admin);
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
        "unassigned transaction list allowed: {body}"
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
        "unassigned transaction detail allowed: {body}"
    );

    let viewer_token = viewer_token(&viewer);
    let (status, body) =
        call_app(&test.app, Method::GET, &list_uri, Some(&viewer_token), None).await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "viewer financial access allowed: {body}"
    );

    let create_body = json!({
        "player_id": fixture.player1.id,
        "transaction_type": transaction_type,
        "payment_method": "cash",
        "amount": 1000,
        "notes": null,
        "transacted_at": "2026-01-02"
    });
    let before_count = transaction_count(&test.db, fixture.tournament.id).await;
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &list_uri,
        Some(&unassigned_token),
        Some(create_body),
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned transaction create allowed: {body}"
    );
    assert_eq!(
        before_count,
        transaction_count(&test.db, fixture.tournament.id).await
    );

    let mismatch_uri = format!(
        "/tournaments/{}/transactions/{}",
        fixture.tournament.id, transaction.id
    );
    let dual_token = admin_token(&dual_admin);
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
        "transaction mismatch read must be indistinguishable from a missing resource: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &mismatch_uri,
        Some(&dual_token),
        Some(json!({"amount": 1})),
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "transaction mismatch update must be indistinguishable from a missing resource: {body}"
    );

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
        "transaction mismatch delete must be indistinguishable from a missing resource: {body}"
    );

    let persisted = transaction_entity::Entity::find_by_id(transaction.id)
        .one(&test.db)
        .await
        .expect("failed to reload transaction")
        .expect("transaction missing");
    assert_eq!(100_000, persisted.amount);
    assert!(persisted.deleted_at.is_none());

    let resource_token = admin_token(&resource_admin);
    let resource_uri = format!(
        "/tournaments/{}/transactions/{}",
        other_fixture.tournament.id, transaction.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &resource_uri,
        Some(&resource_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "resource tournament admin detail failed: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn prize_ranks_require_assignment_and_path_binding() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let prize_rank = fixtures
        .prize_rank(other_fixture.tournament.id, other_fixture.pair.id)
        .await;
    let own_prize_rank = fixtures
        .prize_rank(fixture.tournament.id, fixture.pair.id)
        .await;
    let assigned_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let unassigned_admin = fixtures.unassigned_admin().await;
    let dual_admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    fixtures
        .tournament_admin(other_fixture.tournament.id, dual_admin.id)
        .await;
    let viewer = fixtures.viewer().await;

    let list_uri = format!("/tournaments/{}/prize-ranks", fixture.tournament.id);
    let detail_uri = format!(
        "/tournaments/{}/prize-ranks/{}",
        fixture.tournament.id, own_prize_rank.id
    );
    let assigned_token = admin_token(&assigned_admin);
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
        "assigned prize-rank list failed: {body}"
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
        "assigned prize-rank detail failed: {body}"
    );

    let unassigned_token = admin_token(&unassigned_admin);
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
        "unassigned prize-rank list allowed: {body}"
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
        "unassigned prize-rank detail allowed: {body}"
    );

    let viewer_token = viewer_token(&viewer);
    let (status, body) =
        call_app(&test.app, Method::GET, &list_uri, Some(&viewer_token), None).await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "viewer prize-rank access allowed: {body}"
    );

    let player3 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let player4 = fixtures
        .player(fixture.tournament.id, fixture.community.id)
        .await;
    let second_pair = fixtures
        .player_pair(fixture.tournament.id, player3.id, player4.id)
        .await;
    let before_count = prize_rank_count(&test.db, fixture.tournament.id).await;
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &list_uri,
        Some(&unassigned_token),
        Some(json!({
            "rank": 2,
            "pair_id": second_pair.id,
            "gross_amount": 50000,
            "shuttle_deduction": 0
        })),
    )
    .await;
    assert_eq!(
        StatusCode::FORBIDDEN,
        status,
        "unassigned prize-rank create allowed: {body}"
    );
    assert_eq!(
        before_count,
        prize_rank_count(&test.db, fixture.tournament.id).await
    );

    let mismatch_uri = format!(
        "/tournaments/{}/prize-ranks/{}",
        fixture.tournament.id, prize_rank.id
    );
    let dual_token = admin_token(&dual_admin);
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
        "prize-rank mismatch read must be indistinguishable from a missing resource: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &mismatch_uri,
        Some(&dual_token),
        Some(json!({"gross_amount": 1})),
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "prize-rank mismatch update must be indistinguishable from a missing resource: {body}"
    );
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
        "prize-rank mismatch delete must be indistinguishable from a missing resource: {body}"
    );

    let persisted = prize_rank_entity::Entity::find_by_id(prize_rank.id)
        .one(&test.db)
        .await
        .expect("failed to reload prize rank")
        .expect("prize rank missing");
    assert_eq!(100_000, persisted.gross_amount);
    assert!(persisted.deleted_at.is_none());

    test.cleanup().await;
}

#[tokio::test]
async fn billing_endpoints_require_assignment_and_path_binding() {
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

    let assigned_paths = vec![
        format!(
            "/tournaments/{}/billing/players/{}/outstanding",
            fixture.tournament.id, fixture.player1.id
        ),
        format!(
            "/tournaments/{}/billing/players/{}/receipts",
            fixture.tournament.id, fixture.player1.id
        ),
        format!(
            "/tournaments/{}/billing/players/{}/summary",
            fixture.tournament.id, fixture.player1.id
        ),
        format!(
            "/tournaments/{}/billing/communities/{}/outstanding",
            fixture.tournament.id, fixture.community.id
        ),
        format!(
            "/tournaments/{}/billing/communities/{}/receipts",
            fixture.tournament.id, fixture.community.id
        ),
        format!(
            "/tournaments/{}/billing/communities/{}/summary",
            fixture.tournament.id, fixture.community.id
        ),
    ];

    for uri in &assigned_paths {
        let (status, body) =
            call_app(&test.app, Method::GET, uri, Some(&assigned_token), None).await;
        assert_eq!(
            StatusCode::OK,
            status,
            "assigned billing endpoint {uri} failed: {body}"
        );
        let (status, body) =
            call_app(&test.app, Method::GET, uri, Some(&unassigned_token), None).await;
        assert_eq!(
            StatusCode::FORBIDDEN,
            status,
            "unassigned billing endpoint {uri} allowed: {body}"
        );
    }

    let community_summary_uri = format!(
        "/tournaments/{}/billing/communities/{}/summary",
        fixture.tournament.id, fixture.community.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &community_summary_uri,
        Some(&assigned_token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "community billing summary failed: {body}"
    );
    assert_eq!(
        300_000, body["data"]["summary"]["overall_balance"]["total_required"],
        "community total_required must include both registration fees and shuttle deposits: {body}"
    );
    assert_eq!(
        300_000, body["data"]["summary"]["overall_balance"]["total_outstanding"],
        "community total_outstanding must include unpaid shuttle deposits: {body}"
    );

    let mismatched_paths = vec![
        format!(
            "/tournaments/{}/billing/players/{}/outstanding",
            fixture.tournament.id, other_fixture.player1.id
        ),
        format!(
            "/tournaments/{}/billing/players/{}/receipts",
            fixture.tournament.id, other_fixture.player1.id
        ),
        format!(
            "/tournaments/{}/billing/players/{}/summary",
            fixture.tournament.id, other_fixture.player1.id
        ),
        format!(
            "/tournaments/{}/billing/communities/{}/outstanding",
            fixture.tournament.id, other_fixture.community.id
        ),
        format!(
            "/tournaments/{}/billing/communities/{}/receipts",
            fixture.tournament.id, other_fixture.community.id
        ),
        format!(
            "/tournaments/{}/billing/communities/{}/summary",
            fixture.tournament.id, other_fixture.community.id
        ),
    ];

    for uri in &mismatched_paths {
        let (status, body) = call_app(&test.app, Method::GET, uri, Some(&dual_token), None).await;
        assert_eq!(
            StatusCode::NOT_FOUND,
            status,
            "mismatched billing endpoint {uri} must be indistinguishable from a missing resource: {body}"
        );
    }

    test.cleanup().await;
}
