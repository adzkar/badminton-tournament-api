mod common;

use axum::http::{Method, StatusCode};
use axum::Router;
use badminton_tournament_api::infrastructure::database::entities::{
    communities, players, r#match as match_entity, tournaments,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, DatabaseConnection, IntoActiveModel, Set};
use serde_json::Value;
use uuid::Uuid;

const REGISTRATION_PAYMENT: i32 = 30_000;
const SHUTTLE_DEPOSIT_PAYMENT: i32 = 20_000;
const SHUTTLES_USED: i16 = 2;
const PLAYER_COUNT: i32 = 4;

struct ConfiguredTournamentFixture {
    tournament: tournaments::Model,
    community: communities::Model,
    player: players::Model,
}

fn json_i64(value: &Value, path: &[&str]) -> i64 {
    let mut current = value;
    for segment in path {
        current = &current[*segment];
    }
    current
        .as_i64()
        .unwrap_or_else(|| panic!("expected numeric value at {}", path.join(".")))
}

async fn configured_tournament_fixture(
    db: &DatabaseConnection,
    fixtures: &mut FixtureBuilder<'_>,
    created_by: Uuid,
    registration_fee: i32,
    shuttle_deposit: i32,
    shuttle_price: i32,
) -> ConfiguredTournamentFixture {
    let tournament = fixtures
        .tournament_with_finances(
            Some(created_by),
            registration_fee,
            shuttle_deposit,
            shuttle_price,
        )
        .await;
    let community = fixtures.community(tournament.id).await;
    let player1 = fixtures.player(tournament.id, community.id).await;
    let player2 = fixtures.player(tournament.id, community.id).await;
    let player3 = fixtures.player(tournament.id, community.id).await;
    let player4 = fixtures.player(tournament.id, community.id).await;
    let pair_a = fixtures
        .player_pair(tournament.id, player1.id, player2.id)
        .await;
    let pair_b = fixtures
        .player_pair(tournament.id, player3.id, player4.id)
        .await;
    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let match_ = fixtures
        .match_(tournament.id, round.id, Some(pair_a.id), Some(pair_b.id))
        .await;

    complete_match_with_shuttle_usage(
        db,
        match_,
        pair_a.id,
        pair_b.id,
        [player1.id, player2.id, player3.id, player4.id],
        community.id,
    )
    .await;

    let registration_type = fixtures.transaction_type_id("registration_fee").await as i32;
    let shuttle_deposit_type = fixtures.transaction_type_id("shuttle_deposit").await as i32;
    for player in [&player1, &player2, &player3, &player4] {
        fixtures
            .transaction_with_amount(
                tournament.id,
                player.id,
                registration_type,
                REGISTRATION_PAYMENT,
                created_by,
            )
            .await;
        fixtures
            .transaction_with_amount(
                tournament.id,
                player.id,
                shuttle_deposit_type,
                SHUTTLE_DEPOSIT_PAYMENT,
                created_by,
            )
            .await;
    }

    ConfiguredTournamentFixture {
        tournament,
        community,
        player: player1,
    }
}

async fn complete_match_with_shuttle_usage(
    db: &DatabaseConnection,
    match_: match_entity::Model,
    pair_a_id: Uuid,
    pair_b_id: Uuid,
    player_ids: [Uuid; 4],
    community_id: Uuid,
) {
    let mut completed_match = match_.into_active_model();
    completed_match.status = Set("completed".to_string());
    completed_match.shuttles_used = Set(Some(SHUTTLES_USED));
    completed_match.started_at = Set(Some(Utc::now().into()));
    completed_match.completed_at = Set(Some(Utc::now().into()));
    completed_match.winner_id = Set(Some(pair_a_id));
    completed_match.loser_id = Set(Some(pair_b_id));
    completed_match.winner_score = Set(Some(21));
    completed_match.loser_score = Set(Some(18));
    completed_match.player_a_id = Set(Some(player_ids[0]));
    completed_match.player_a2_id = Set(Some(player_ids[1]));
    completed_match.player_b_id = Set(Some(player_ids[2]));
    completed_match.player_b2_id = Set(Some(player_ids[3]));
    completed_match.community_a_id = Set(Some(community_id));
    completed_match.community_b_id = Set(Some(community_id));
    completed_match
        .update(db)
        .await
        .expect("failed to complete shuttle-usage match fixture");
}

async fn assert_player_billing(
    app: &Router,
    token: &str,
    fixture: &ConfiguredTournamentFixture,
    registration_fee: i32,
    shuttle_deposit: i32,
    shuttle_price: i32,
) {
    let shuttle_usage_cost = i32::from(SHUTTLES_USED) * shuttle_price;
    let total_paid = REGISTRATION_PAYMENT + SHUTTLE_DEPOSIT_PAYMENT;
    let total_required = registration_fee + shuttle_deposit + shuttle_usage_cost;
    let total_outstanding = total_required - total_paid;

    let summary_uri = format!(
        "/tournaments/{}/billing/players/{}/summary",
        fixture.tournament.id, fixture.player.id
    );
    let (status, body) = call_app(app, Method::GET, &summary_uri, Some(token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "player billing summary failed for {}: {body}",
        fixture.tournament.id
    );
    assert_eq!(
        registration_fee as i64,
        json_i64(&body, &["data", "registration_fee", "required"])
    );
    assert_eq!(
        REGISTRATION_PAYMENT as i64,
        json_i64(&body, &["data", "registration_fee", "paid"])
    );
    assert_eq!(
        (registration_fee - REGISTRATION_PAYMENT) as i64,
        json_i64(&body, &["data", "registration_fee", "outstanding"])
    );
    assert_eq!(
        shuttle_deposit as i64,
        json_i64(&body, &["data", "shuttle_cock_usage", "deposit_required"])
    );
    assert_eq!(
        SHUTTLE_DEPOSIT_PAYMENT as i64,
        json_i64(&body, &["data", "shuttle_cock_usage", "deposit_paid"])
    );
    assert_eq!(
        i32::from(SHUTTLES_USED) as i64,
        json_i64(&body, &["data", "shuttle_cock_usage", "shuttles_used"])
    );
    assert_eq!(
        shuttle_usage_cost as i64,
        json_i64(&body, &["data", "shuttle_cock_usage", "deposit_used"])
    );
    assert_eq!(
        total_required as i64,
        json_i64(&body, &["data", "overall_balance", "total_required"])
    );
    assert_eq!(
        total_paid as i64,
        json_i64(&body, &["data", "overall_balance", "total_paid"])
    );
    assert_eq!(
        total_outstanding as i64,
        json_i64(&body, &["data", "overall_balance", "total_outstanding"])
    );

    let outstanding_uri = format!(
        "/tournaments/{}/billing/players/{}/outstanding",
        fixture.tournament.id, fixture.player.id
    );
    let (status, body) = call_app(app, Method::GET, &outstanding_uri, Some(token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "player billing outstanding failed for {}: {body}",
        fixture.tournament.id
    );
    assert_eq!(
        total_outstanding as i64,
        json_i64(&body, &["data", "total_outstanding"])
    );
    let items = body["data"]["outstanding_items"]
        .as_array()
        .expect("outstanding items should be an array");
    let registration_item = items
        .iter()
        .find(|item| item["type"] == "registration_fee")
        .expect("registration fee outstanding item missing");
    let shuttle_item = items
        .iter()
        .find(|item| item["type"] == "shuttle_deposit")
        .expect("shuttle deposit outstanding item missing");
    assert_eq!(
        (registration_fee - REGISTRATION_PAYMENT) as i64,
        json_i64(registration_item, &["amount"])
    );
    assert_eq!(
        (shuttle_deposit + shuttle_usage_cost - SHUTTLE_DEPOSIT_PAYMENT) as i64,
        json_i64(shuttle_item, &["amount"])
    );
}

async fn assert_community_billing(
    app: &Router,
    token: &str,
    fixture: &ConfiguredTournamentFixture,
    registration_fee: i32,
    shuttle_deposit: i32,
    shuttle_price: i32,
) {
    let shuttle_usage_cost = i32::from(SHUTTLES_USED) * shuttle_price;
    let per_player_paid = REGISTRATION_PAYMENT + SHUTTLE_DEPOSIT_PAYMENT;
    let per_player_required = registration_fee + shuttle_deposit + shuttle_usage_cost;
    let per_player_outstanding = per_player_required - per_player_paid;

    let summary_uri = format!(
        "/tournaments/{}/billing/communities/{}/summary",
        fixture.tournament.id, fixture.community.id
    );
    let (status, body) = call_app(app, Method::GET, &summary_uri, Some(token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "community billing summary failed for {}: {body}",
        fixture.tournament.id
    );
    assert_eq!(
        PLAYER_COUNT as i64,
        json_i64(&body, &["data", "summary", "total_players"])
    );
    assert_eq!(
        (registration_fee * PLAYER_COUNT) as i64,
        json_i64(
            &body,
            &["data", "summary", "registration_fees", "total_required"]
        )
    );
    assert_eq!(
        (REGISTRATION_PAYMENT * PLAYER_COUNT) as i64,
        json_i64(
            &body,
            &["data", "summary", "registration_fees", "total_paid"]
        )
    );
    assert_eq!(
        ((registration_fee - REGISTRATION_PAYMENT) * PLAYER_COUNT) as i64,
        json_i64(
            &body,
            &["data", "summary", "registration_fees", "total_outstanding"]
        )
    );
    assert_eq!(
        (SHUTTLE_DEPOSIT_PAYMENT * PLAYER_COUNT) as i64,
        json_i64(
            &body,
            &["data", "summary", "shuttle_deposits", "total_deposits_paid"]
        )
    );
    assert_eq!(
        (shuttle_usage_cost * PLAYER_COUNT) as i64,
        json_i64(
            &body,
            &["data", "summary", "shuttle_deposits", "total_deposits_used"]
        )
    );
    assert_eq!(
        (per_player_required * PLAYER_COUNT) as i64,
        json_i64(
            &body,
            &["data", "summary", "overall_balance", "total_required"]
        )
    );
    assert_eq!(
        (per_player_paid * PLAYER_COUNT) as i64,
        json_i64(&body, &["data", "summary", "overall_balance", "total_paid"])
    );
    assert_eq!(
        (per_player_outstanding * PLAYER_COUNT) as i64,
        json_i64(
            &body,
            &["data", "summary", "overall_balance", "total_outstanding"]
        )
    );

    let outstanding_uri = format!(
        "/tournaments/{}/billing/communities/{}/outstanding",
        fixture.tournament.id, fixture.community.id
    );
    let (status, body) = call_app(app, Method::GET, &outstanding_uri, Some(token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "community billing outstanding failed for {}: {body}",
        fixture.tournament.id
    );
    assert_eq!(
        PLAYER_COUNT as i64,
        json_i64(&body, &["data", "summary", "total_players"])
    );
    assert_eq!(
        PLAYER_COUNT as i64,
        json_i64(&body, &["data", "summary", "players_with_outstanding"])
    );
    assert_eq!(
        (per_player_outstanding * PLAYER_COUNT) as i64,
        json_i64(&body, &["data", "summary", "total_outstanding_amount"])
    );
    assert_eq!(
        PLAYER_COUNT as i64,
        json_i64(&body, &["data", "pagination", "total_items"])
    );
}

#[tokio::test]
async fn billing_amounts_use_each_tournament_financial_configuration() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);

    let tournament_a = configured_tournament_fixture(
        &test.db,
        &mut fixtures,
        superadmin.id,
        120_000,
        40_000,
        10_000,
    )
    .await;
    let tournament_b = configured_tournament_fixture(
        &test.db,
        &mut fixtures,
        superadmin.id,
        80_000,
        60_000,
        25_000,
    )
    .await;

    assert_player_billing(&test.app, &token, &tournament_a, 120_000, 40_000, 10_000).await;
    assert_player_billing(&test.app, &token, &tournament_b, 80_000, 60_000, 25_000).await;
    assert_community_billing(&test.app, &token, &tournament_a, 120_000, 40_000, 10_000).await;
    assert_community_billing(&test.app, &token, &tournament_b, 80_000, 60_000, 25_000).await;

    test.cleanup().await;
}
