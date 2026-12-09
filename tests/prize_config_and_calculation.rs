//! Prize configuration (L1) and system-calculated prize ranks (L2) for #32,
//! under ADR-0011 and ADR-0012, with the ADR-0014 deduction base: each
//! player's own `max(usage_cost - shuttle_paid, 0)`.

mod common;

use axum::http::{Method, StatusCode};
use axum::Router;
use badminton_tournament_api::infrastructure::database::entities::{
    player_pairs, prize_rank, r#match, tournaments, users,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel,
    PaginatorTrait, QueryFilter, Set,
};
use serde_json::{json, Value};
use uuid::Uuid;

const SHUTTLE_DEPOSIT: i32 = 20_000;
const SHUTTLE_PRICE: i32 = 5_000;

fn admin_token(user: &users::Model) -> String {
    bearer_token(user.id, &user.email, &["admin"])
}

struct PrizeFixture {
    tournament: tournaments::Model,
    admin: users::Model,
    token: String,
    pairs: Vec<player_pairs::Model>,
}

/// Tournament with a shuttle deposit, an assigned admin, and `pair_count` pairs
/// whose players have paid nothing and used no shuttles. The fixed deposit is
/// refundable, so on its own it never becomes a prize deduction (ADR-0014).
async fn prize_fixture(fixtures: &mut FixtureBuilder<'_>, pair_count: usize) -> PrizeFixture {
    let tournament = fixtures
        .tournament_with_finances(None, 0, SHUTTLE_DEPOSIT, SHUTTLE_PRICE)
        .await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = admin_token(&admin);
    let community = fixtures.community(tournament.id).await;
    let mut pairs = Vec::with_capacity(pair_count);
    for _ in 0..pair_count {
        let player1 = fixtures.player(tournament.id, community.id).await;
        let player2 = fixtures.player(tournament.id, community.id).await;
        pairs.push(
            fixtures
                .player_pair(tournament.id, player1.id, player2.id)
                .await,
        );
    }
    PrizeFixture {
        tournament,
        admin,
        token,
        pairs,
    }
}

fn configs_uri(tournament_id: Uuid) -> String {
    format!("/tournaments/{tournament_id}/prize-configs")
}

fn ranks_uri(tournament_id: Uuid) -> String {
    format!("/tournaments/{tournament_id}/prize-ranks")
}

async fn live_prize_rank_count(db: &DatabaseConnection, tournament_id: Uuid) -> u64 {
    prize_rank::Entity::find()
        .filter(prize_rank::Column::TournamentId.eq(tournament_id))
        .filter(prize_rank::Column::DeletedAt.is_null())
        .count(db)
        .await
        .expect("failed to count prize ranks")
}

async fn create_rank(
    app: &Router,
    fixture: &PrizeFixture,
    rank: i32,
    pair_id: Uuid,
) -> (StatusCode, Value) {
    call_app(
        app,
        Method::POST,
        &ranks_uri(fixture.tournament.id),
        Some(&fixture.token),
        Some(json!({"rank": rank, "pair_id": pair_id})),
    )
    .await
}

/// Complete a match between two pairs with `shuttles` billable shuttles, so
/// each of the four players uses `shuttles × SHUTTLE_PRICE`.
async fn play_match(
    fixtures: &mut FixtureBuilder<'_>,
    db: &DatabaseConnection,
    tournament_id: Uuid,
    pair_a: &player_pairs::Model,
    pair_b: &player_pairs::Model,
    shuttles: i16,
) {
    let phase = fixtures.phase(tournament_id).await;
    let round = fixtures.round(phase.id).await;
    let created = fixtures
        .match_(tournament_id, round.id, Some(pair_a.id), Some(pair_b.id))
        .await;
    let mut completed = created.into_active_model();
    completed.status = Set("completed".to_string());
    completed.shuttles_used = Set(Some(shuttles));
    completed.started_at = Set(Some(Utc::now().into()));
    completed.completed_at = Set(Some(Utc::now().into()));
    completed.winner_id = Set(Some(pair_a.id));
    completed.loser_id = Set(Some(pair_b.id));
    completed.winner_score = Set(Some(21));
    completed.loser_score = Set(Some(18));
    completed.player_a_id = Set(Some(pair_a.player1_id));
    completed.player_a2_id = Set(Some(pair_a.player2_id));
    completed.player_b_id = Set(Some(pair_b.player1_id));
    completed.player_b2_id = Set(Some(pair_b.player2_id));
    let _: r#match::Model = completed
        .update(db)
        .await
        .expect("failed to complete match");
}

fn amounts(body: &Value) -> (i64, i64, i64) {
    let data = &body["data"];
    (
        data["gross_amount"].as_i64().expect("gross_amount"),
        data["shuttle_deduction"]
            .as_i64()
            .expect("shuttle_deduction"),
        data["net_amount"].as_i64().expect("net_amount"),
    )
}

#[tokio::test]
async fn prize_config_crud_validation_and_policy() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = prize_fixture(&mut fixtures, 1).await;
    let uri = configs_uri(fixture.tournament.id);
    let viewer = fixtures.viewer().await;
    let viewer_token = bearer_token(viewer.id, &viewer.email, &["viewer"]);
    let unassigned = fixtures.unassigned_admin().await;
    let unassigned_token = admin_token(&unassigned);

    for token in [&viewer_token, &unassigned_token] {
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &uri,
            Some(token),
            Some(json!({"rank": 1, "amount": 100_000})),
        )
        .await;
        assert_eq!(StatusCode::FORBIDDEN, status, "{body}");
        let (status, body) = call_app(&test.app, Method::GET, &uri, Some(token), None).await;
        assert_eq!(StatusCode::FORBIDDEN, status, "{body}");
    }

    for invalid in [
        json!({"rank": 0, "amount": 1}),
        json!({"rank": 1, "amount": -1}),
        json!({"rank": 1, "amount": 1, "max_pairs": 0}),
    ] {
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &uri,
            Some(&fixture.token),
            Some(invalid),
        )
        .await;
        assert_eq!(StatusCode::BAD_REQUEST, status, "{body}");
    }

    let mut ids = Vec::new();
    for (rank, amount, max_pairs) in [(3, 100_000, 2), (1, 500_000, 1), (2, 250_000, 1)] {
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &uri,
            Some(&fixture.token),
            Some(json!({"rank": rank, "amount": amount, "max_pairs": max_pairs})),
        )
        .await;
        assert_eq!(StatusCode::OK, status, "{body}");
        ids.push(body["data"]["id"].as_str().unwrap().to_string());
    }

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&fixture.token),
        Some(json!({"rank": 1, "amount": 1})),
    )
    .await;
    assert_eq!(StatusCode::CONFLICT, status, "duplicate rank: {body}");

    let (status, body) = call_app(&test.app, Method::GET, &uri, Some(&fixture.token), None).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let ranks: Vec<i64> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["rank"].as_i64().unwrap())
        .collect();
    assert_eq!(vec![1, 2, 3], ranks);

    let rank1_uri = format!("{uri}/{}", ids[1]);
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &rank1_uri,
        Some(&fixture.token),
        Some(json!({"amount": 600_000})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(600_000, body["data"]["amount"]);
    assert_eq!(1, body["data"]["rank"]);

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &rank1_uri,
        Some(&fixture.token),
        Some(json!({"rank": 4})),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "rank is not updatable: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &rank1_uri,
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{rank1_uri}/restore"),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert!(body["data"]["deleted_at"].is_null());

    test.cleanup().await;
}

#[tokio::test]
async fn prize_rank_rejects_client_money_and_unconfigured_rank() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = prize_fixture(&mut fixtures, 1).await;
    let pair_id = fixture.pairs[0].id;

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &ranks_uri(fixture.tournament.id),
        Some(&fixture.token),
        Some(json!({"rank": 1, "pair_id": pair_id, "gross_amount": 1_000_000})),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "client gross accepted: {body}"
    );

    let (status, body) = create_rank(&test.app, &fixture, 1, pair_id).await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "unconfigured rank accepted: {body}"
    );
    assert_eq!(
        0,
        live_prize_rank_count(&test.db, fixture.tournament.id).await
    );

    test.cleanup().await;
}

#[tokio::test]
async fn joint_third_pairs_each_get_full_amount_and_rank_is_bounded() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = prize_fixture(&mut fixtures, 3).await;
    fixtures
        .tournament_prize(fixture.tournament.id, 3, 100_000, 2)
        .await;
    for pair in &fixture.pairs[..2] {
        let (status, body) = create_rank(&test.app, &fixture, 3, pair.id).await;
        assert_eq!(StatusCode::OK, status, "{body}");
        // No shuttles used: the unpaid fixed deposit is not deducted.
        assert_eq!((100_000, 0, 100_000), amounts(&body));
    }

    let (status, body) = create_rank(&test.app, &fixture, 3, fixture.pairs[2].id).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "third joint-third pair accepted: {body}"
    );
    assert_eq!(
        2,
        live_prize_rank_count(&test.db, fixture.tournament.id).await
    );

    test.cleanup().await;
}

#[tokio::test]
async fn deduction_is_each_players_unsettled_usage_capped_at_gross_and_live_on_read() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = prize_fixture(&mut fixtures, 2).await;
    let pair = &fixture.pairs[0];
    let config = fixtures
        .tournament_prize(fixture.tournament.id, 1, 100_000, 1)
        .await;
    // 4 shuttles: each player of both pairs uses 20,000.
    play_match(
        &mut fixtures,
        &test.db,
        fixture.tournament.id,
        pair,
        &fixture.pairs[1],
        4,
    )
    .await;

    // Neither player paid anything: each owes their full usage.
    let (status, body) = create_rank(&test.app, &fixture, 1, pair.id).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!((100_000, 40_000, 60_000), amounts(&body));
    let id = body["data"]["id"].as_str().unwrap().to_string();
    let rank_uri = format!("{}/{id}", ranks_uri(fixture.tournament.id));

    // player1 deposits more than they used: their share drops to 0, and their
    // 30,000 surplus does not offset player2's 20,000.
    let shuttle_type = fixtures.transaction_type_id("shuttle_deposit").await;
    fixtures
        .transaction_with_amount(
            fixture.tournament.id,
            pair.player1_id,
            shuttle_type,
            50_000,
            fixture.admin.id,
        )
        .await;
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &rank_uri,
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!((100_000, 20_000, 80_000), amounts(&body));

    // A positive type-5 overflow payment counts as shuttle money paid.
    let other_type = fixtures.transaction_type_id("other").await;
    fixtures
        .transaction_with_amount(
            fixture.tournament.id,
            pair.player2_id,
            other_type,
            5_000,
            fixture.admin.id,
        )
        .await;

    // Lowering the configured amount caps the deduction at gross.
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &format!("{}/{}", configs_uri(fixture.tournament.id), config.id),
        Some(&fixture.token),
        Some(json!({"amount": 10_000})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &ranks_uri(fixture.tournament.id),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let item = &body["data"]["items"][0];
    assert_eq!(10_000, item["gross_amount"]);
    assert_eq!(10_000, item["shuttle_deduction"]);
    assert_eq!(0, item["net_amount"]);

    // Restoring the amount shows player2's remaining 15,000.
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &format!("{}/{}", configs_uri(fixture.tournament.id), config.id),
        Some(&fixture.token),
        Some(json!({"amount": 100_000})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");

    // A write refreshes the stored snapshot, which satisfies the DB checks.
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &rank_uri,
        Some(&fixture.token),
        Some(json!({"rank": 1})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!((100_000, 15_000, 85_000), amounts(&body));
    let stored = prize_rank::Entity::find_by_id(Uuid::parse_str(&id).unwrap())
        .one(&test.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (100_000, 15_000, 85_000),
        (
            stored.gross_amount,
            stored.shuttle_deduction,
            stored.net_amount
        )
    );

    test.cleanup().await;
}

#[tokio::test]
async fn config_changes_cannot_strand_assigned_ranks() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = prize_fixture(&mut fixtures, 3).await;
    let rank3 = fixtures
        .tournament_prize(fixture.tournament.id, 3, 100_000, 2)
        .await;
    fixtures
        .tournament_prize(fixture.tournament.id, 1, 500_000, 1)
        .await;
    for pair in &fixture.pairs[..2] {
        let (status, body) = create_rank(&test.app, &fixture, 3, pair.id).await;
        assert_eq!(StatusCode::OK, status, "{body}");
    }
    let rank3_uri = format!("{}/{}", configs_uri(fixture.tournament.id), rank3.id);

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &rank3_uri,
        Some(&fixture.token),
        Some(json!({"max_pairs": 1})),
    )
    .await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "max_pairs below assigned: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &rank3_uri,
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "delete of assigned rank: {body}"
    );

    // Moving a rank-1 holder into the full rank 3, or to an unconfigured rank, is rejected.
    let (status, body) = create_rank(&test.app, &fixture, 1, fixture.pairs[2].id).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let rank1_uri = format!(
        "{}/{}",
        ranks_uri(fixture.tournament.id),
        body["data"]["id"].as_str().unwrap()
    );
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &rank1_uri,
        Some(&fixture.token),
        Some(json!({"rank": 3})),
    )
    .await;
    assert_eq!(StatusCode::CONFLICT, status, "{body}");
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &rank1_uri,
        Some(&fixture.token),
        Some(json!({"rank": 4})),
    )
    .await;
    assert_eq!(StatusCode::BAD_REQUEST, status, "{body}");

    // Restoring into a full rank is rejected too.
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &rank1_uri,
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let (status, body) = create_rank(&test.app, &fixture, 1, fixture.pairs[0].id).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "pair already holds rank 3: {body}"
    );
    let other_community = fixtures.community(fixture.tournament.id).await;
    let other = fixtures
        .player(fixture.tournament.id, other_community.id)
        .await;
    let other2 = fixtures
        .player(fixture.tournament.id, other.community_id)
        .await;
    let other_pair = fixtures
        .player_pair(fixture.tournament.id, other.id, other2.id)
        .await;
    let (status, body) = create_rank(&test.app, &fixture, 1, other_pair.id).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{rank1_uri}/restore"),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "restore into full rank: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn concurrent_creates_never_exceed_max_pairs() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = prize_fixture(&mut fixtures, 6).await;
    fixtures
        .tournament_prize(fixture.tournament.id, 3, 100_000, 2)
        .await;

    let tasks: Vec<_> = fixture
        .pairs
        .iter()
        .map(|pair| {
            let app = test.app.clone();
            let uri = ranks_uri(fixture.tournament.id);
            let token = fixture.token.clone();
            let pair_id = pair.id;
            tokio::spawn(async move {
                call_app(
                    &app,
                    Method::POST,
                    &uri,
                    Some(&token),
                    Some(json!({"rank": 3, "pair_id": pair_id})),
                )
                .await
            })
        })
        .collect();

    let mut created = 0;
    let mut full = 0;
    for task in tasks {
        let (status, body) = task.await.expect("create task panicked");
        match status {
            StatusCode::OK => created += 1,
            StatusCode::CONFLICT => full += 1,
            other => panic!("unexpected status {other}: {body}"),
        }
    }
    assert_eq!(2, created);
    assert_eq!(4, full);
    assert_eq!(
        2,
        live_prize_rank_count(&test.db, fixture.tournament.id).await
    );

    test.cleanup().await;
}

#[tokio::test]
async fn concurrent_creates_for_same_pair_produce_one_row() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let fixture = prize_fixture(&mut fixtures, 1).await;
    fixtures
        .tournament_prize(fixture.tournament.id, 1, 500_000, 1)
        .await;
    fixtures
        .tournament_prize(fixture.tournament.id, 2, 250_000, 1)
        .await;
    let pair_id = fixture.pairs[0].id;

    let tasks: Vec<_> = [1, 2, 1, 2]
        .into_iter()
        .map(|rank| {
            let app = test.app.clone();
            let uri = ranks_uri(fixture.tournament.id);
            let token = fixture.token.clone();
            tokio::spawn(async move {
                call_app(
                    &app,
                    Method::POST,
                    &uri,
                    Some(&token),
                    Some(json!({"rank": rank, "pair_id": pair_id})),
                )
                .await
            })
        })
        .collect();

    let mut created = 0;
    for task in tasks {
        let (status, body) = task.await.expect("create task panicked");
        match status {
            StatusCode::OK => created += 1,
            StatusCode::CONFLICT => {}
            other => panic!("unexpected status {other}: {body}"),
        }
    }
    assert_eq!(1, created);
    assert_eq!(
        1,
        live_prize_rank_count(&test.db, fixture.tournament.id).await
    );

    test.cleanup().await;
}

#[tokio::test]
async fn tournament_prize_database_constraints_hold_without_the_api() {
    use badminton_tournament_api::infrastructure::database::entities::tournament_prize;
    use sea_orm::{ActiveModelTrait, Set};

    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let row = |rank: i32, amount: i32, max_pairs: i32| tournament_prize::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament.id),
        rank: Set(rank),
        amount: Set(amount),
        max_pairs: Set(max_pairs),
        created_at: Set(chrono::Utc::now().into()),
        updated_at: Set(chrono::Utc::now().into()),
        deleted_at: Set(None),
    };

    assert!(
        row(0, 1, 1).insert(&test.db).await.is_err(),
        "rank 0 accepted"
    );
    assert!(
        row(1, -1, 1).insert(&test.db).await.is_err(),
        "negative amount accepted"
    );
    assert!(
        row(1, 1, 0).insert(&test.db).await.is_err(),
        "max_pairs 0 accepted"
    );

    let first = row(1, 100, 1)
        .insert(&test.db)
        .await
        .expect("valid row rejected");
    assert!(
        row(1, 200, 1).insert(&test.db).await.is_err(),
        "duplicate live rank accepted"
    );

    let mut deleted = row(1, 300, 1);
    deleted.deleted_at = Set(Some(chrono::Utc::now().into()));
    deleted
        .insert(&test.db)
        .await
        .expect("soft-deleted duplicate rank must not conflict with the live row");
    assert_eq!(1, first.rank);

    test.cleanup().await;
}
