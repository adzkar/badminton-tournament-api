//! Prize payout (#32 L3, ADR-0014): mark as paid, locking, and void.

mod common;

use axum::http::{Method, StatusCode};
use axum::Router;
use badminton_tournament_api::infrastructure::database::entities::{
    player_pairs, prize_rank, r#match, tournament_prize, tournaments, transaction, users,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, QueryFilter,
    QueryOrder, Set,
};
use serde_json::{json, Value};
use uuid::Uuid;

const SHUTTLE_DEPOSIT: i32 = 20_000;
const SHUTTLE_PRICE: i32 = 5_000;
const PRIZE: i32 = 100_001;

struct PayoutFixture {
    tournament: tournaments::Model,
    admin: users::Model,
    token: String,
    pair: player_pairs::Model,
    rank_id: Uuid,
}

impl PayoutFixture {
    fn rank_uri(&self) -> String {
        format!(
            "/tournaments/{}/prize-ranks/{}",
            self.tournament.id, self.rank_id
        )
    }

    fn players(&self) -> [Uuid; 2] {
        [self.pair.player1_id, self.pair.player2_id]
    }
}

/// One placed pair whose players each used 20,000 of shuttles. Player 1
/// deposited 5,000 (owes 15,000); player 2 deposited nothing (owes 20,000).
/// Prize: 100,001 gross, 35,000 deduction, 65,001 net.
async fn payout_fixture(test: &TestDb) -> PayoutFixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures
        .tournament_with_finances(None, 0, SHUTTLE_DEPOSIT, SHUTTLE_PRICE)
        .await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let community = fixtures.community(tournament.id).await;
    let mut pairs = Vec::new();
    for _ in 0..2 {
        let player1 = fixtures.player(tournament.id, community.id).await;
        let player2 = fixtures.player(tournament.id, community.id).await;
        pairs.push(
            fixtures
                .player_pair(tournament.id, player1.id, player2.id)
                .await,
        );
    }
    let pair = pairs[0].clone();

    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let created = fixtures
        .match_(tournament.id, round.id, Some(pair.id), Some(pairs[1].id))
        .await;
    let mut completed = created.into_active_model();
    completed.status = Set("completed".to_string());
    completed.shuttles_used = Set(Some(4));
    completed.started_at = Set(Some(Utc::now().into()));
    completed.completed_at = Set(Some(Utc::now().into()));
    completed.winner_id = Set(Some(pair.id));
    completed.loser_id = Set(Some(pairs[1].id));
    completed.winner_score = Set(Some(21));
    completed.loser_score = Set(Some(18));
    completed.player_a_id = Set(Some(pair.player1_id));
    completed.player_a2_id = Set(Some(pair.player2_id));
    completed.player_b_id = Set(Some(pairs[1].player1_id));
    completed.player_b2_id = Set(Some(pairs[1].player2_id));
    let _: r#match::Model = completed.update(&test.db).await.expect("complete match");

    let shuttle_type = fixtures.transaction_type_id("shuttle_deposit").await;
    fixtures
        .transaction_with_amount(
            tournament.id,
            pair.player1_id,
            shuttle_type,
            5_000,
            admin.id,
        )
        .await;
    fixtures.tournament_prize(tournament.id, 1, PRIZE, 1).await;

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("/tournaments/{}/prize-ranks", tournament.id),
        Some(&token),
        Some(json!({"rank": 1, "pair_id": pair.id})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!((100_001, 35_000, 65_001), amounts(&body));
    let rank_id = Uuid::parse_str(body["data"]["id"].as_str().unwrap()).unwrap();

    PayoutFixture {
        tournament,
        admin,
        token,
        pair,
        rank_id,
    }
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

async fn mark_paid(app: &Router, fixture: &PayoutFixture) -> (StatusCode, Value) {
    call_app(
        app,
        Method::POST,
        &format!("{}/mark-paid", fixture.rank_uri()),
        Some(&fixture.token),
        Some(json!({"payment_method": "cash"})),
    )
    .await
}

async fn void_payout(app: &Router, fixture: &PayoutFixture) -> (StatusCode, Value) {
    call_app(
        app,
        Method::POST,
        &format!("{}/void-payout", fixture.rank_uri()),
        Some(&fixture.token),
        None,
    )
    .await
}

async fn get_rank(app: &Router, fixture: &PayoutFixture) -> Value {
    let (status, body) = call_app(
        app,
        Method::GET,
        &fixture.rank_uri(),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    body
}

/// Ledger rows linked to the prize rank, oldest first.
async fn payout_rows(
    db: &DatabaseConnection,
    rank_id: Uuid,
    live_only: bool,
) -> Vec<transaction::Model> {
    let mut query =
        transaction::Entity::find().filter(transaction::Column::PrizeRankId.eq(rank_id));
    if live_only {
        query = query.filter(transaction::Column::DeletedAt.is_null());
    }
    query
        .order_by_asc(transaction::Column::CreatedAt)
        .order_by_asc(transaction::Column::Id)
        .all(db)
        .await
        .expect("load payout rows")
}

/// Sum of the tournament's live ledger: the last running balance.
async fn ledger_total(db: &DatabaseConnection, tournament_id: Uuid) -> i64 {
    transaction::Entity::find()
        .filter(transaction::Column::TournamentId.eq(tournament_id))
        .filter(transaction::Column::DeletedAt.is_null())
        .all(db)
        .await
        .expect("load ledger")
        .iter()
        .map(|row| i64::from(row.amount))
        .sum()
}

async fn billing_summary(app: &Router, fixture: &PayoutFixture, player_id: Uuid) -> Value {
    let (status, body) = call_app(
        app,
        Method::GET,
        &format!(
            "/tournaments/{}/billing/players/{player_id}/summary",
            fixture.tournament.id
        ),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    body["data"].clone()
}

fn shuttle_figures(summary: &Value) -> (i64, i64, i64) {
    let usage = &summary["shuttle_cock_usage"];
    (
        usage["deposit_paid"].as_i64().expect("deposit_paid"),
        usage["deposit_used"].as_i64().expect("deposit_used"),
        usage["remaining_deposit"]
            .as_i64()
            .expect("remaining_deposit"),
    )
}

#[tokio::test]
async fn mark_paid_freezes_values_settles_usage_and_pays_out_net() {
    let test = TestDb::new().await;
    let fixture = payout_fixture(&test).await;
    let before = ledger_total(&test.db, fixture.tournament.id).await;

    let (status, body) = mark_paid(&test.app, &fixture).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!((100_001, 35_000, 65_001), amounts(&body));
    assert!(body["data"]["paid_at"].is_string(), "{body}");
    assert_eq!(fixture.admin.id.to_string(), body["data"]["paid_by"]);

    let [player1, player2] = fixture.players();
    let rows: Vec<(Uuid, i16, i32)> = payout_rows(&test.db, fixture.rank_id, true)
        .await
        .into_iter()
        .map(|row| (row.player_id, row.transaction_type, row.amount))
        .collect();
    assert_eq!(4, rows.len(), "{rows:?}");
    // Gross split: player 2 gets the floor half, player 1 the remainder.
    assert!(rows.contains(&(player1, 4, -50_001)), "{rows:?}");
    assert!(rows.contains(&(player2, 4, -50_000)), "{rows:?}");
    // Each player is charged only their own unsettled usage.
    assert!(rows.contains(&(player1, 2, 15_000)), "{rows:?}");
    assert!(rows.contains(&(player2, 2, 20_000)), "{rows:?}");

    // Ledger cash out equals net.
    let after = ledger_total(&test.db, fixture.tournament.id).await;
    assert_eq!(-65_001, after - before);

    // Each player's shuttle usage is now covered by what they paid.
    for player_id in fixture.players() {
        let (paid, used, remaining) =
            shuttle_figures(&billing_summary(&test.app, &fixture, player_id).await);
        assert_eq!((20_000, 20_000, 0), (paid, used, remaining));
    }

    // A second mark-paid is rejected and writes nothing.
    let (status, body) = mark_paid(&test.app, &fixture).await;
    assert_eq!(StatusCode::CONFLICT, status, "{body}");
    assert_eq!(4, payout_rows(&test.db, fixture.rank_id, true).await.len());

    test.cleanup().await;
}

#[tokio::test]
async fn paid_row_is_locked_and_frozen() {
    let test = TestDb::new().await;
    let fixture = payout_fixture(&test).await;
    let (status, body) = mark_paid(&test.app, &fixture).await;
    assert_eq!(StatusCode::OK, status, "{body}");

    // PUT and DELETE are rejected.
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &fixture.rank_uri(),
        Some(&fixture.token),
        Some(json!({"rank": 1})),
    )
    .await;
    assert_eq!(StatusCode::CONFLICT, status, "{body}");
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &fixture.rank_uri(),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::CONFLICT, status, "{body}");

    // Restore is rejected even for a paid row soft-deleted outside the API.
    let stored = prize_rank::Entity::find_by_id(fixture.rank_id)
        .one(&test.db)
        .await
        .unwrap()
        .unwrap();
    let mut deleted = stored.clone().into_active_model();
    deleted.deleted_at = Set(Some(Utc::now().into()));
    deleted.update(&test.db).await.unwrap();
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{}/restore", fixture.rank_uri()),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::CONFLICT, status, "{body}");
    assert!(
        body["message"]
            .as_str()
            .unwrap_or_default()
            .contains("paid"),
        "{body}"
    );
    let mut live = stored.into_active_model();
    live.deleted_at = Set(None);
    live.update(&test.db).await.unwrap();

    // Configuration and payment changes do not move the frozen values.
    let config = tournament_prize::Entity::find()
        .filter(tournament_prize::Column::TournamentId.eq(fixture.tournament.id))
        .one(&test.db)
        .await
        .unwrap()
        .unwrap();
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &format!(
            "/tournaments/{}/prize-configs/{}",
            fixture.tournament.id, config.id
        ),
        Some(&fixture.token),
        Some(json!({"amount": 500_000})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let mut fixtures = FixtureBuilder::new(&test.db);
    let other_type = fixtures.transaction_type_id("other").await;
    fixtures
        .transaction_with_amount(
            fixture.tournament.id,
            fixture.pair.player2_id,
            other_type,
            40_000,
            fixture.admin.id,
        )
        .await;
    assert_eq!(
        (100_001, 35_000, 65_001),
        amounts(&get_rank(&test.app, &fixture).await)
    );

    // Payout ledger rows cannot be edited or deleted individually.
    let row = &payout_rows(&test.db, fixture.rank_id, true).await[0];
    let row_uri = format!(
        "/tournaments/{}/transactions/{}",
        fixture.tournament.id, row.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &row_uri,
        Some(&fixture.token),
        Some(json!({"notes": "edited"})),
    )
    .await;
    assert_eq!(StatusCode::CONFLICT, status, "{body}");
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &row_uri,
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::CONFLICT, status, "{body}");

    test.cleanup().await;
}

#[tokio::test]
async fn void_restores_billing_and_running_balance_and_guards_restore() {
    let test = TestDb::new().await;
    let fixture = payout_fixture(&test).await;
    let ledger_before = ledger_total(&test.db, fixture.tournament.id).await;
    let mut billing_before = Vec::new();
    for player_id in fixture.players() {
        billing_before.push(billing_summary(&test.app, &fixture, player_id).await);
    }

    let (status, body) = void_payout(&test.app, &fixture).await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "void of an unpaid rank: {body}"
    );

    let (status, body) = mark_paid(&test.app, &fixture).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let first_rows = payout_rows(&test.db, fixture.rank_id, true).await;

    let (status, body) = void_payout(&test.app, &fixture).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert!(body["data"]["paid_at"].is_null(), "{body}");
    assert!(body["data"]["voided_at"].is_string(), "{body}");
    assert_eq!(fixture.admin.id.to_string(), body["data"]["voided_by"]);
    // Values are live again.
    assert_eq!((100_001, 35_000, 65_001), amounts(&body));

    // The payout rows are soft-deleted, and billing and the ledger are back.
    assert!(payout_rows(&test.db, fixture.rank_id, true)
        .await
        .is_empty());
    assert_eq!(
        ledger_before,
        ledger_total(&test.db, fixture.tournament.id).await
    );
    for (player_id, before) in fixture.players().into_iter().zip(&billing_before) {
        assert_eq!(
            before,
            &billing_summary(&test.app, &fixture, player_id).await
        );
    }

    // The running balance continues from the pre-payout total.
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("/tournaments/{}/transactions", fixture.tournament.id),
        Some(&fixture.token),
        Some(json!({
            "player_id": fixture.pair.player1_id,
            "transaction_type": 2,
            "payment_method": "cash",
            "amount": 1_000,
            "transacted_at": Utc::now().date_naive(),
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    let new_id = body["data"]["id"].as_str().unwrap().to_string();
    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &format!(
            "/tournaments/{}/transactions/{new_id}",
            fixture.tournament.id
        ),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(ledger_before + 1_000, body["data"]["running_balance"]);

    // A voided payout row cannot be restored on its own.
    let restore_uri = |id: Uuid| {
        format!(
            "/tournaments/{}/transactions/{id}/restore",
            fixture.tournament.id
        )
    };
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &restore_uri(first_rows[0].id),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::CONFLICT, status, "{body}");

    // Paying again writes fresh rows; the old ones stay voided and guarded.
    let (status, body) = mark_paid(&test.app, &fixture).await;
    assert_eq!(StatusCode::OK, status, "{body}");
    // The 1,000 deposit after the void lowered player1's unsettled usage.
    assert_eq!((100_001, 34_000, 66_001), amounts(&body));
    assert!(body["data"]["voided_at"].is_null(), "{body}");
    let second_rows = payout_rows(&test.db, fixture.rank_id, true).await;
    assert_eq!(4, second_rows.len());
    assert!(second_rows
        .iter()
        .all(|row| first_rows.iter().all(|old| old.id != row.id)));
    assert_eq!(8, payout_rows(&test.db, fixture.rank_id, false).await.len());
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &restore_uri(first_rows[1].id),
        Some(&fixture.token),
        None,
    )
    .await;
    assert_eq!(StatusCode::CONFLICT, status, "{body}");

    test.cleanup().await;
}

#[tokio::test]
async fn concurrent_mark_paid_writes_exactly_once() {
    let test = TestDb::new().await;
    let fixture = payout_fixture(&test).await;
    let uri = format!("{}/mark-paid", fixture.rank_uri());

    let tasks: Vec<_> = (0..8)
        .map(|_| {
            let app = test.app.clone();
            let uri = uri.clone();
            let token = fixture.token.clone();
            tokio::spawn(async move {
                call_app(
                    &app,
                    Method::POST,
                    &uri,
                    Some(&token),
                    Some(json!({"payment_method": "transfer"})),
                )
                .await
            })
        })
        .collect();

    let mut paid = 0;
    for task in tasks {
        let (status, body) = task.await.expect("mark-paid task panicked");
        match status {
            StatusCode::OK => paid += 1,
            StatusCode::CONFLICT => {}
            other => panic!("unexpected status {other}: {body}"),
        }
    }
    assert_eq!(1, paid);
    assert_eq!(4, payout_rows(&test.db, fixture.rank_id, false).await.len());

    test.cleanup().await;
}

#[tokio::test]
async fn void_racing_mark_paid_keeps_ledger_and_state_consistent() {
    let test = TestDb::new().await;
    let fixture = payout_fixture(&test).await;
    let ledger_before = ledger_total(&test.db, fixture.tournament.id).await;

    for attempt in 0..5 {
        let (status, body) = mark_paid(&test.app, &fixture).await;
        if status == StatusCode::CONFLICT {
            // The previous round ended paid.
        } else {
            assert_eq!(StatusCode::OK, status, "attempt {attempt}: {body}");
        }

        let app = test.app.clone();
        let void_uri = format!("{}/void-payout", fixture.rank_uri());
        let pay_uri = format!("{}/mark-paid", fixture.rank_uri());
        let token = fixture.token.clone();
        let token2 = fixture.token.clone();
        let app2 = app.clone();
        let void_task = tokio::spawn(async move {
            call_app(&app, Method::POST, &void_uri, Some(&token), None).await
        });
        let pay_task = tokio::spawn(async move {
            call_app(
                &app2,
                Method::POST,
                &pay_uri,
                Some(&token2),
                Some(json!({"payment_method": "cash"})),
            )
            .await
        });
        let (void_status, void_body) = void_task.await.expect("void task panicked");
        let (pay_status, pay_body) = pay_task.await.expect("pay task panicked");
        assert_eq!(
            StatusCode::OK,
            void_status,
            "attempt {attempt}: {void_body}"
        );
        assert!(
            matches!(pay_status, StatusCode::OK | StatusCode::CONFLICT),
            "attempt {attempt}: {pay_status} {pay_body}"
        );

        // Whichever order won, the ledger matches the final state.
        let rank = get_rank(&test.app, &fixture).await;
        let live_rows = payout_rows(&test.db, fixture.rank_id, true).await;
        let total = ledger_total(&test.db, fixture.tournament.id).await;
        if rank["data"]["paid_at"].is_string() {
            assert_eq!(StatusCode::OK, pay_status, "attempt {attempt}");
            assert_eq!(4, live_rows.len(), "attempt {attempt}");
            assert_eq!((100_001, 35_000, 65_001), amounts(&rank));
            assert_eq!(ledger_before - 65_001, total, "attempt {attempt}");
        } else {
            assert_eq!(StatusCode::CONFLICT, pay_status, "attempt {attempt}");
            assert!(live_rows.is_empty(), "attempt {attempt}");
            assert_eq!(ledger_before, total, "attempt {attempt}");
        }
    }

    test.cleanup().await;
}
