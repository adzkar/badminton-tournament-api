mod common;

use std::sync::Arc;

use badminton_tournament_api::domain::models::group_standing::GroupStanding;
use badminton_tournament_api::domain::models::player_pair::canonical_player_order;
use badminton_tournament_api::domain::repositories::group_member_repository::GroupMemberRepository;
use badminton_tournament_api::domain::repositories::group_standing_repository::GroupStandingRepository;
use badminton_tournament_api::domain::repositories::match_repository::{
    CreateMatchParams, MatchRepository,
};
use badminton_tournament_api::infrastructure::database::entities::{
    group_members, group_standing, player_pairs, player_registration, players, prize_rank,
    r#match as match_entity, second_place_ranking, tournaments, transaction, users,
};
use badminton_tournament_api::infrastructure::database::sea_group_member_repository::SeaGroupMemberRepository;
use badminton_tournament_api::infrastructure::database::sea_group_standing_repository::SeaGroupStandingRepository;
use badminton_tournament_api::infrastructure::database::sea_match_repository::SeaMatchRepository;
use chrono::{NaiveDate, Utc};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, EntityTrait, PaginatorTrait, Set};
use uuid::Uuid;

fn now() -> sea_orm::prelude::DateTimeWithTimeZone {
    Utc::now().into()
}

fn date() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 1, 2).expect("valid test date")
}

struct CrossFixture {
    tournament1: tournaments::Model,
    player1: players::Model,
    pair1: player_pairs::Model,
    tournament2: tournaments::Model,
    player2: players::Model,
    pair2: player_pairs::Model,
    creator: users::Model,
}

async fn cross_fixture(db: &sea_orm::DatabaseConnection) -> CrossFixture {
    let mut fixtures = FixtureBuilder::new(db);
    let creator = fixtures.user("admin").await;
    let tournament1 = fixtures.tournament(None).await;
    let community1 = fixtures.community(tournament1.id).await;
    let player1 = fixtures.player(tournament1.id, community1.id).await;
    let player1_second = fixtures.player(tournament1.id, community1.id).await;
    let pair1 = fixtures
        .player_pair(tournament1.id, player1.id, player1_second.id)
        .await;

    let tournament2 = fixtures.tournament(None).await;
    let community2 = fixtures.community(tournament2.id).await;
    let player2 = fixtures.player(tournament2.id, community2.id).await;
    let player2_second = fixtures.player(tournament2.id, community2.id).await;
    let pair2 = fixtures
        .player_pair(tournament2.id, player2.id, player2_second.id)
        .await;

    CrossFixture {
        tournament1,
        player1,
        pair1,
        tournament2,
        player2,
        pair2,
        creator,
    }
}

fn transaction_model(
    tournament_id: Uuid,
    player_id: Uuid,
    created_by: Uuid,
) -> transaction::ActiveModel {
    transaction::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        player_id: Set(player_id),
        transaction_type: Set(1),
        payment_method: Set("cash".to_string()),
        amount: Set(100_000),
        notes: Set(None),
        transacted_at: Set(date()),
        created_by: Set(created_by),
        created_at: Set(now()),
        updated_at: Set(now()),
        deleted_at: Set(None),
        prize_rank_id: Set(None),
    }
}

fn player_pair_model(
    tournament_id: Uuid,
    player1_id: Uuid,
    player2_id: Uuid,
) -> player_pairs::ActiveModel {
    let (player1_id, player2_id) = canonical_player_order(player1_id, player2_id);
    player_pairs::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        player1_id: Set(player1_id),
        player2_id: Set(player2_id),
        status: Set("active".to_string()),
        notes: Set(None),
        created_at: Set(now()),
        updated_at: Set(now()),
        deleted_at: Set(None),
    }
}

fn player_model(tournament_id: Uuid, community_id: Uuid, name: &str) -> players::ActiveModel {
    players::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        community_id: Set(community_id),
        name: Set(name.to_string()),
        phone: Set(None),
        created_at: Set(now()),
        updated_at: Set(now()),
        deleted_at: Set(None),
    }
}

fn prize_rank_model(tournament_id: Uuid, pair_id: Uuid) -> prize_rank::ActiveModel {
    prize_rank::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        rank: Set(1),
        pair_id: Set(pair_id),
        gross_amount: Set(100_000),
        shuttle_deduction: Set(0),
        net_amount: Set(100_000),
        created_at: Set(now()),
        updated_at: Set(now()),
        deleted_at: Set(None),
        paid_at: Set(None),
        paid_by: Set(None),
        voided_at: Set(None),
        voided_by: Set(None),
    }
}

fn match_model(tournament_id: Uuid, round_id: Uuid) -> match_entity::ActiveModel {
    match_entity::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        round_id: Set(round_id),
        pair_a_id: Set(None),
        pair_b_id: Set(None),
        winner_id: Set(None),
        loser_id: Set(None),
        next_match_id: Set(None),
        next_match_slot: Set(None),
        court_id: Set(None),
        points_to_win: Set(Some(21)),
        shuttles_used: Set(None),
        scheduled_at: Set(None),
        started_at: Set(None),
        completed_at: Set(None),
        status: Set("pending".to_string()),
        walkover_reason: Set(None),
        player_a_id: Set(None),
        player_a2_id: Set(None),
        player_b_id: Set(None),
        player_b2_id: Set(None),
        community_a_id: Set(None),
        community_b_id: Set(None),
        created_at: Set(now()),
        updated_at: Set(now()),
        winner_score: Set(None),
        loser_score: Set(None),
    }
}

fn second_place_model(
    tournament_id: Uuid,
    pair_id: Uuid,
    group_id: Uuid,
) -> second_place_ranking::ActiveModel {
    second_place_ranking::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        pair_id: Set(pair_id),
        group_id: Set(group_id),
        rank: Set(Some(1)),
        advancement: Set(Some("playoff".to_string())),
        updated_at: Set(now()),
    }
}

fn registration_model(tournament_id: Uuid, player_id: Uuid) -> player_registration::ActiveModel {
    player_registration::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        player_id: Set(player_id),
        registered_at: Set(now()),
        registered_by: Set("admin".to_string()),
        device_info: Set(None),
    }
}

#[tokio::test]
async fn transaction_player_must_belong_to_transaction_tournament() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;

    let result = transaction_model(
        fixture.tournament1.id,
        fixture.player2.id,
        fixture.creator.id,
    )
    .insert(&test.db)
    .await;

    assert!(
        result.is_err(),
        "database accepted a transaction whose player belongs to another tournament"
    );
    test.cleanup().await;
}

#[tokio::test]
async fn prize_rank_pair_must_belong_to_prize_tournament() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;

    let result = prize_rank_model(fixture.tournament1.id, fixture.pair2.id)
        .insert(&test.db)
        .await;

    assert!(
        result.is_err(),
        "database accepted a prize rank whose pair belongs to another tournament"
    );
    test.cleanup().await;
}

#[tokio::test]
async fn transaction_prize_rank_must_belong_to_transaction_tournament() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;
    let other_prize_rank = prize_rank_model(fixture.tournament2.id, fixture.pair2.id)
        .insert(&test.db)
        .await
        .expect("failed to insert prize rank");

    let mut row = transaction_model(
        fixture.tournament1.id,
        fixture.player1.id,
        fixture.creator.id,
    );
    row.prize_rank_id = Set(Some(other_prize_rank.id));
    let result = row.insert(&test.db).await;

    assert!(
        result.is_err(),
        "database accepted a transaction linked to another tournament's prize rank"
    );
    test.cleanup().await;
}

#[tokio::test]
async fn player_pair_members_must_belong_to_pair_tournament() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;
    // Use one member from each tournament so at least one composite member reference mismatches.
    let result = player_pair_model(
        fixture.tournament1.id,
        fixture.player1.id,
        fixture.player2.id,
    )
    .insert(&test.db)
    .await;

    assert!(
        result.is_err(),
        "database accepted a player pair with a member from another tournament"
    );
    test.cleanup().await;
}

#[tokio::test]
async fn player_community_must_belong_to_player_tournament() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let community2 = fixtures.community(fixture.tournament2.id).await;

    let result = player_model(fixture.tournament1.id, community2.id, "Mismatched player")
        .insert(&test.db)
        .await;

    assert!(
        result.is_err(),
        "database accepted a player whose community belongs to another tournament"
    );
    test.cleanup().await;
}

#[tokio::test]
async fn match_child_references_must_belong_to_match_tournament() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let phase1 = fixtures.phase(fixture.tournament1.id).await;
    let round1 = fixtures.round(phase1.id).await;
    let phase2 = fixtures.phase(fixture.tournament2.id).await;
    let round2 = fixtures.round(phase2.id).await;
    let court2 = fixtures.court(fixture.tournament2.id).await;
    let match2 = match_model(fixture.tournament2.id, round2.id)
        .insert(&test.db)
        .await
        .expect("failed to insert valid tournament-two match");

    let mut pair_a_mismatch = match_model(fixture.tournament1.id, round1.id);
    pair_a_mismatch.pair_a_id = Set(Some(fixture.pair2.id));
    let result = pair_a_mismatch.insert(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted a cross-tournament pair_a"
    );

    let mut pair_b_mismatch = match_model(fixture.tournament1.id, round1.id);
    pair_b_mismatch.pair_b_id = Set(Some(fixture.pair2.id));
    let result = pair_b_mismatch.insert(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted a cross-tournament pair_b"
    );

    let mut winner_mismatch = match_model(fixture.tournament1.id, round1.id);
    winner_mismatch.winner_id = Set(Some(fixture.pair2.id));
    winner_mismatch.loser_id = Set(Some(fixture.pair1.id));
    winner_mismatch.winner_score = Set(Some(21));
    winner_mismatch.loser_score = Set(Some(10));
    let result = winner_mismatch.insert(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted a cross-tournament winner"
    );

    let mut loser_mismatch = match_model(fixture.tournament1.id, round1.id);
    loser_mismatch.winner_id = Set(Some(fixture.pair1.id));
    loser_mismatch.loser_id = Set(Some(fixture.pair2.id));
    loser_mismatch.winner_score = Set(Some(21));
    loser_mismatch.loser_score = Set(Some(10));
    let result = loser_mismatch.insert(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted a cross-tournament loser"
    );

    let mut court_mismatch = match_model(fixture.tournament1.id, round1.id);
    court_mismatch.court_id = Set(Some(court2.id));
    let result = court_mismatch.insert(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted a cross-tournament court"
    );

    let mut next_match_mismatch = match_model(fixture.tournament1.id, round1.id);
    next_match_mismatch.next_match_id = Set(Some(match2.id));
    next_match_mismatch.next_match_slot = Set(Some("pair_a".to_string()));
    let result = next_match_mismatch.insert(&test.db).await;
    assert!(
        result.is_err(),
        "database accepted a cross-tournament next-match reference"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn match_repository_rejects_round_from_another_tournament_without_writing() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let phase2 = fixtures.phase(fixture.tournament2.id).await;
    let round2 = fixtures.round(phase2.id).await;

    let repository = SeaMatchRepository::new(Arc::new(test.db.clone()));
    let result = repository
        .create(
            fixture.tournament1.id,
            CreateMatchParams {
                round_id: round2.id,
                next_match_id: None,
                next_match_slot: None,
                pair_a_id: None,
                pair_b_id: None,
                court_id: None,
                points_to_win: Some(21),
                scheduled_at: None,
                shuttles_used: None,
            },
        )
        .await;

    assert!(
        result.is_err(),
        "match repository accepted a round from another tournament"
    );
    assert_eq!(
        0,
        match_entity::Entity::find()
            .count(&test.db)
            .await
            .expect("failed to count matches"),
        "failed round validation left a partial match row"
    );
    test.cleanup().await;
}

#[tokio::test]
async fn group_member_repository_rejects_pair_from_another_tournament_without_writing() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let group1 = fixtures.group(fixture.tournament1.id).await;

    let repository = SeaGroupMemberRepository::new(Arc::new(test.db.clone()));
    let result = repository.create(group1.id, fixture.pair2.id).await;

    assert!(
        result.is_err(),
        "group member repository accepted a pair from another tournament"
    );
    assert_eq!(
        0,
        group_members::Entity::find()
            .count(&test.db)
            .await
            .expect("failed to count group members"),
        "failed group validation left a partial member row"
    );
    test.cleanup().await;
}

#[tokio::test]
async fn group_standing_repository_rejects_pair_from_another_tournament_without_writing() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let group1 = fixtures.group(fixture.tournament1.id).await;

    let repository = SeaGroupStandingRepository::new(Arc::new(test.db.clone()));
    let result = repository
        .create_or_update(GroupStanding {
            id: Uuid::new_v4(),
            group_id: group1.id,
            pair_id: fixture.pair2.id,
            matches_played: 0,
            wins: 0,
            losses: 0,
            pf: 0,
            pa: 0,
            pd: 0,
            position: None,
            tiebreak_method: None,
            updated_at: Utc::now(),
        })
        .await;

    assert!(
        result.is_err(),
        "group standing repository accepted a pair from another tournament"
    );
    assert_eq!(
        0,
        group_standing::Entity::find()
            .count(&test.db)
            .await
            .expect("failed to count standings"),
        "failed standing validation left a partial standing row"
    );
    test.cleanup().await;
}

#[tokio::test]
async fn second_place_pair_and_group_must_belong_to_ranking_tournament() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let group1 = fixtures.group(fixture.tournament1.id).await;
    let group2 = fixtures.group(fixture.tournament2.id).await;

    let pair_result = second_place_model(fixture.tournament1.id, fixture.pair2.id, group1.id)
        .insert(&test.db)
        .await;
    assert!(
        pair_result.is_err(),
        "database accepted a second-place row whose pair belongs to another tournament"
    );

    let group_result = second_place_model(fixture.tournament1.id, fixture.pair1.id, group2.id)
        .insert(&test.db)
        .await;
    assert!(
        group_result.is_err(),
        "database accepted a second-place row whose group belongs to another tournament"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn player_registration_player_must_belong_to_registration_tournament() {
    let test = TestDb::new().await;
    let fixture = cross_fixture(&test.db).await;

    let result = registration_model(fixture.tournament1.id, fixture.player2.id)
        .insert(&test.db)
        .await;

    assert!(
        result.is_err(),
        "database accepted a registration whose player belongs to another tournament"
    );
    test.cleanup().await;
}
