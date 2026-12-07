mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    group_standing, player_pairs, r#match as match_entity,
};
use badminton_tournament_api::infrastructure::database::sea_group_repository::SeaGroupRepository;
use badminton_tournament_api::infrastructure::database::sea_group_standing_repository::SeaGroupStandingRepository;
use badminton_tournament_api::services::group_standing_service::GroupStandingService;
use badminton_tournament_api::services::tournament_access_policy::TournamentAccessPolicy;
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use std::sync::Arc;
use uuid::Uuid;

#[tokio::test]
async fn all_group_standings_include_groups_beyond_repository_page_cap() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);

    for _ in 0..101 {
        fixtures.group(tournament.id).await;
    }

    let uri = format!("/tournaments/{}/groups/standings", tournament.id);
    let (status, body) = call_app(&test.app, Method::GET, &uri, Some(&token), None).await;

    assert_eq!(StatusCode::OK, status, "standings list failed: {body}");
    let groups = body["data"]
        .as_array()
        .expect("standings response data should be an array");
    assert_eq!(101, groups.len());

    test.cleanup().await;
}

async fn insert_pair(
    fixtures: &mut FixtureBuilder<'_>,
    tournament_id: Uuid,
    community_id: Uuid,
) -> player_pairs::Model {
    let player1 = fixtures.player(tournament_id, community_id).await;
    let player2 = fixtures.player(tournament_id, community_id).await;
    fixtures
        .player_pair(tournament_id, player1.id, player2.id)
        .await
}

async fn complete_match(
    fixtures: &mut FixtureBuilder<'_>,
    db: &DatabaseConnection,
    tournament_id: Uuid,
    round_id: Uuid,
    pair_a_id: Uuid,
    pair_b_id: Uuid,
    winner_id: Uuid,
) {
    let loser_id = if winner_id == pair_a_id {
        pair_b_id
    } else {
        pair_a_id
    };
    let match_ = fixtures
        .match_(tournament_id, round_id, Some(pair_a_id), Some(pair_b_id))
        .await;

    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(match_.id),
        winner_id: Set(Some(winner_id)),
        loser_id: Set(Some(loser_id)),
        winner_score: Set(Some(21)),
        loser_score: Set(Some(10)),
        status: Set("completed".to_string()),
        completed_at: Set(Some(Utc::now().into())),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to complete fixture match");
}

async fn complete_match_without_winner(
    fixtures: &mut FixtureBuilder<'_>,
    db: &DatabaseConnection,
    tournament_id: Uuid,
    round_id: Uuid,
    pair_a_id: Uuid,
    pair_b_id: Uuid,
) {
    let match_ = fixtures
        .match_(tournament_id, round_id, Some(pair_a_id), Some(pair_b_id))
        .await;

    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(match_.id),
        winner_id: Set(None),
        loser_id: Set(Some(pair_b_id)),
        winner_score: Set(Some(21)),
        loser_score: Set(Some(10)),
        status: Set("completed".to_string()),
        completed_at: Set(Some(Utc::now().into())),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to write incomplete fixture match");
}

async fn insert_tied_standings(
    fixtures: &mut FixtureBuilder<'_>,
    db: &DatabaseConnection,
    group_id: Uuid,
    pair_a_id: Uuid,
    pair_b_id: Uuid,
) {
    for pair_id in [pair_a_id, pair_b_id] {
        let standing = fixtures.group_standing(group_id, pair_id).await;
        group_standing::ActiveModel {
            id: sea_orm::ActiveValue::Unchanged(standing.id),
            matches_played: Set(2),
            wins: Set(1),
            losses: Set(1),
            pf: Set(31),
            pa: Set(31),
            pd: Set(0),
            updated_at: Set(Utc::now().into()),
            ..Default::default()
        }
        .update(db)
        .await
        .expect("failed to tie fixture standings");
    }
}

async fn standing_row(
    db: &DatabaseConnection,
    group_id: Uuid,
    pair_id: Uuid,
) -> group_standing::Model {
    group_standing::Entity::find()
        .filter(group_standing::Column::GroupId.eq(group_id))
        .filter(group_standing::Column::PairId.eq(pair_id))
        .one(db)
        .await
        .expect("failed to load standing")
        .expect("standing missing")
}

fn standing_service(db: &DatabaseConnection) -> GroupStandingService {
    let db = Arc::new(db.clone());
    GroupStandingService::new(
        Arc::new(SeaGroupStandingRepository::new(db.clone())),
        Arc::new(SeaGroupRepository::new(db.clone())),
        Arc::new(TournamentAccessPolicy::new(db)),
    )
}

#[tokio::test]
async fn head_to_head_positions_ignore_knockout_matches_and_handle_mixed_evidence() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let group_phase = fixtures.phase(tournament.id).await;
    let group_round = fixtures.round(group_phase.id).await;
    let knockout_phase = fixtures.knockout_phase(tournament.id, 0).await;
    let knockout_round = fixtures.round(knockout_phase.id).await;
    let group = fixtures.group(tournament.id).await;
    let pair_a = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let pair_b = insert_pair(&mut fixtures, tournament.id, community.id).await;
    fixtures.group_member(group.id, pair_a.id).await;
    fixtures.group_member(group.id, pair_b.id).await;
    insert_tied_standings(&mut fixtures, &test.db, group.id, pair_a.id, pair_b.id).await;

    complete_match(
        &mut fixtures,
        &test.db,
        tournament.id,
        group_round.id,
        pair_a.id,
        pair_b.id,
        pair_a.id,
    )
    .await;
    complete_match(
        &mut fixtures,
        &test.db,
        tournament.id,
        group_round.id,
        pair_b.id,
        pair_a.id,
        pair_a.id,
    )
    .await;
    complete_match(
        &mut fixtures,
        &test.db,
        tournament.id,
        knockout_round.id,
        pair_a.id,
        pair_b.id,
        pair_b.id,
    )
    .await;

    let service = standing_service(&test.db);
    service
        .calculate_positions(group.id)
        .await
        .expect("position calculation failed");

    let pair_a_standing = standing_row(&test.db, group.id, pair_a.id).await;
    let pair_b_standing = standing_row(&test.db, group.id, pair_b.id).await;
    assert_eq!(Some(1), pair_a_standing.position);
    assert_eq!(Some(2), pair_b_standing.position);
    assert!(pair_a_standing.tiebreak_method.is_none());
    assert!(pair_b_standing.tiebreak_method.is_none());

    complete_match(
        &mut fixtures,
        &test.db,
        tournament.id,
        group_round.id,
        pair_a.id,
        pair_b.id,
        pair_b.id,
    )
    .await;
    service
        .calculate_positions(group.id)
        .await
        .expect("mixed-evidence position calculation failed");

    let mut pair_ids = [pair_a.id, pair_b.id];
    pair_ids.sort();
    let first = standing_row(&test.db, group.id, pair_ids[0]).await;
    let second = standing_row(&test.db, group.id, pair_ids[1]).await;
    assert_eq!(Some(1), first.position);
    assert_eq!(Some(2), second.position);
    assert_eq!(Some("arbitrary"), first.tiebreak_method.as_deref());
    assert_eq!(Some("arbitrary"), second.tiebreak_method.as_deref());

    test.cleanup().await;
}

#[tokio::test]
async fn head_to_head_positions_treat_missing_winner_as_incomplete_evidence() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let group_phase = fixtures.phase(tournament.id).await;
    let group_round = fixtures.round(group_phase.id).await;
    let group = fixtures.group(tournament.id).await;
    let pair_a = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let pair_b = insert_pair(&mut fixtures, tournament.id, community.id).await;
    fixtures.group_member(group.id, pair_a.id).await;
    fixtures.group_member(group.id, pair_b.id).await;
    insert_tied_standings(&mut fixtures, &test.db, group.id, pair_a.id, pair_b.id).await;

    complete_match(
        &mut fixtures,
        &test.db,
        tournament.id,
        group_round.id,
        pair_a.id,
        pair_b.id,
        pair_a.id,
    )
    .await;
    complete_match_without_winner(
        &mut fixtures,
        &test.db,
        tournament.id,
        group_round.id,
        pair_a.id,
        pair_b.id,
    )
    .await;

    let service = standing_service(&test.db);
    service
        .calculate_positions(group.id)
        .await
        .expect("incomplete-evidence position calculation failed");

    let mut pair_ids = [pair_a.id, pair_b.id];
    pair_ids.sort();
    let first = standing_row(&test.db, group.id, pair_ids[0]).await;
    let second = standing_row(&test.db, group.id, pair_ids[1]).await;
    assert_eq!(Some(1), first.position);
    assert_eq!(Some(2), second.position);
    assert_eq!(Some("arbitrary"), first.tiebreak_method.as_deref());
    assert_eq!(Some("arbitrary"), second.tiebreak_method.as_deref());

    test.cleanup().await;
}
