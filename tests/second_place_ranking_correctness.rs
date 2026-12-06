mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    group_standing, second_place_ranking,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use std::collections::HashMap;
use uuid::Uuid;

async fn insert_pair(
    fixtures: &mut FixtureBuilder<'_>,
    tournament_id: Uuid,
    community_id: Uuid,
) -> Uuid {
    let player1 = fixtures.player(tournament_id, community_id).await;
    let player2 = fixtures.player(tournament_id, community_id).await;
    fixtures
        .player_pair(tournament_id, player1.id, player2.id)
        .await
        .id
}

async fn insert_second_place_standing(
    fixtures: &mut FixtureBuilder<'_>,
    db: &DatabaseConnection,
    tournament_id: Uuid,
    community_id: Uuid,
) -> Uuid {
    let pair_id = insert_pair(fixtures, tournament_id, community_id).await;
    let group = fixtures.group(tournament_id).await;
    fixtures.group_member(group.id, pair_id).await;
    let standing = fixtures.group_standing(group.id, pair_id).await;

    group_standing::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(standing.id),
        matches_played: Set(3),
        wins: Set(2),
        losses: Set(1),
        pf: Set(63),
        pa: Set(45),
        pd: Set(18),
        position: Set(Some(2)),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to mark fixture pair as second place");

    pair_id
}

async fn generate_rankings(test: &TestDb, tournament_id: Uuid, token: &str) {
    let uri = format!(
        "/tournaments/{}/second-place-rankings/generate",
        tournament_id
    );
    let (status, body) = call_app(&test.app, Method::POST, &uri, Some(token), None).await;
    assert_eq!(StatusCode::OK, status, "ranking generation failed: {body}");
}

async fn assert_exact_tie_rankings(test: &TestDb, tournament_id: Uuid, expected_advancement: &str) {
    let rows = second_place_ranking::Entity::find()
        .filter(second_place_ranking::Column::TournamentId.eq(tournament_id))
        .all(&test.db)
        .await
        .expect("failed to load generated rankings");
    assert_eq!(3, rows.len());
    let rows_by_pair: HashMap<Uuid, second_place_ranking::Model> =
        rows.into_iter().map(|row| (row.pair_id, row)).collect();

    let mut pair_ids = rows_by_pair.keys().copied().collect::<Vec<_>>();
    pair_ids.sort();
    for (index, pair_id) in pair_ids.iter().enumerate() {
        let rank = (index + 1) as i16;
        let row = rows_by_pair
            .get(pair_id)
            .expect("generated ranking missing deterministic pair");
        assert_eq!(Some(rank), row.rank);
        if rank == 1 {
            assert_eq!(Some("direct_knockout"), row.advancement.as_deref());
        } else {
            assert_eq!(Some(expected_advancement), row.advancement.as_deref());
        }
    }
}

async fn exact_tie_fixture(test: &TestDb, playoff: bool) -> (Uuid, String) {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    fixtures.knockout_phase(tournament.id, 1).await;
    if playoff {
        fixtures.playoff_phase(tournament.id).await;
    }

    for _ in 0..3 {
        insert_second_place_standing(&mut fixtures, &test.db, tournament.id, community.id).await;
    }

    (tournament.id, token)
}

#[tokio::test]
async fn exact_second_place_ties_are_deterministic_and_eliminated_without_playoff() {
    let test = TestDb::new().await;
    let (tournament_id, token) = exact_tie_fixture(&test, false).await;

    generate_rankings(&test, tournament_id, &token).await;
    assert_exact_tie_rankings(&test, tournament_id, "eliminated").await;
    generate_rankings(&test, tournament_id, &token).await;
    assert_exact_tie_rankings(&test, tournament_id, "eliminated").await;

    test.cleanup().await;
}

#[tokio::test]
async fn active_playoff_phase_makes_non_direct_second_places_playoff_eligible() {
    let test = TestDb::new().await;
    let (tournament_id, token) = exact_tie_fixture(&test, true).await;

    generate_rankings(&test, tournament_id, &token).await;
    assert_exact_tie_rankings(&test, tournament_id, "playoff").await;

    test.cleanup().await;
}
