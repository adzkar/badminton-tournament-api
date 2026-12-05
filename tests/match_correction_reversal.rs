mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    group_standing, player_pairs, r#match as match_entity, second_place_ranking,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use serde_json::{json, Value};
use uuid::Uuid;

struct SemifinalFixture {
    tournament_id: Uuid,
    token: String,
    semifinal_a_id: Uuid,
    semifinal_b_id: Uuid,
    final_id: Uuid,
    third_place_id: Uuid,
    pairs: Vec<player_pairs::Model>,
}

struct MultiLevelFixture {
    tournament_id: Uuid,
    token: String,
    quarterfinal_a1_id: Uuid,
    quarterfinal_a2_id: Uuid,
    quarterfinal_b1_id: Uuid,
    quarterfinal_b2_id: Uuid,
    semifinal_a_id: Uuid,
    semifinal_b_id: Uuid,
    final_id: Uuid,
    third_place_id: Uuid,
    pairs: Vec<player_pairs::Model>,
}

async fn reload_match(db: &DatabaseConnection, id: Uuid) -> match_entity::Model {
    match_entity::Entity::find_by_id(id)
        .one(db)
        .await
        .expect("failed to reload match")
        .expect("match missing")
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

async fn wire_match(
    db: &DatabaseConnection,
    source_match_id: Uuid,
    target_match_id: Uuid,
    slot: &str,
) {
    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(source_match_id),
        next_match_id: Set(Some(target_match_id)),
        next_match_slot: Set(Some(slot.to_string())),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to wire match");
}

async fn seed_pair_a(db: &DatabaseConnection, match_id: Uuid, pair_id: Uuid) {
    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(match_id),
        pair_a_id: Set(Some(pair_id)),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to seed pair_a");
}

async fn semifinal_fixture(test: &TestDb) -> SemifinalFixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let phase = fixtures.knockout_phase(tournament.id, 0).await;
    let final_round = fixtures.round(phase.id).await;
    let semifinal_round = fixtures.round(phase.id).await;
    let third_place_round = fixtures.round(phase.id).await;
    let final_match = fixtures
        .match_(tournament.id, final_round.id, None, None)
        .await;
    let third_place_match = fixtures
        .match_(tournament.id, third_place_round.id, None, None)
        .await;

    let mut pairs = Vec::new();
    for _ in 0..5 {
        pairs.push(insert_pair(&mut fixtures, tournament.id, community.id).await);
    }

    let semifinal_a = fixtures
        .match_(
            tournament.id,
            semifinal_round.id,
            Some(pairs[0].id),
            Some(pairs[1].id),
        )
        .await;
    let semifinal_b = fixtures
        .match_(
            tournament.id,
            semifinal_round.id,
            Some(pairs[2].id),
            Some(pairs[3].id),
        )
        .await;
    wire_match(&test.db, semifinal_a.id, final_match.id, "pair_a").await;
    wire_match(&test.db, semifinal_b.id, final_match.id, "pair_b").await;

    SemifinalFixture {
        tournament_id: tournament.id,
        token,
        semifinal_a_id: semifinal_a.id,
        semifinal_b_id: semifinal_b.id,
        final_id: final_match.id,
        third_place_id: third_place_match.id,
        pairs,
    }
}

async fn multi_level_fixture(test: &TestDb) -> MultiLevelFixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let phase = fixtures.knockout_phase(tournament.id, 0).await;
    let final_round = fixtures.round(phase.id).await;
    let semifinal_round = fixtures.round(phase.id).await;
    let quarterfinal_round = fixtures.round(phase.id).await;
    let third_place_round = fixtures.round(phase.id).await;

    let final_match = fixtures
        .match_(tournament.id, final_round.id, None, None)
        .await;
    let semifinal_a = fixtures
        .match_(tournament.id, semifinal_round.id, None, None)
        .await;
    let semifinal_b = fixtures
        .match_(tournament.id, semifinal_round.id, None, None)
        .await;
    let third_place_match = fixtures
        .match_(tournament.id, third_place_round.id, None, None)
        .await;

    let mut pairs = Vec::new();
    for _ in 0..8 {
        pairs.push(insert_pair(&mut fixtures, tournament.id, community.id).await);
    }
    let mut quarterfinals = Vec::new();
    for index in 0..4 {
        quarterfinals.push(
            fixtures
                .match_(
                    tournament.id,
                    quarterfinal_round.id,
                    Some(pairs[index * 2].id),
                    Some(pairs[index * 2 + 1].id),
                )
                .await,
        );
    }

    wire_match(&test.db, quarterfinals[0].id, semifinal_a.id, "pair_a").await;
    wire_match(&test.db, quarterfinals[1].id, semifinal_a.id, "pair_b").await;
    wire_match(&test.db, quarterfinals[2].id, semifinal_b.id, "pair_a").await;
    wire_match(&test.db, quarterfinals[3].id, semifinal_b.id, "pair_b").await;
    wire_match(&test.db, semifinal_a.id, final_match.id, "pair_a").await;
    wire_match(&test.db, semifinal_b.id, final_match.id, "pair_b").await;

    MultiLevelFixture {
        tournament_id: tournament.id,
        token,
        quarterfinal_a1_id: quarterfinals[0].id,
        quarterfinal_a2_id: quarterfinals[1].id,
        quarterfinal_b1_id: quarterfinals[2].id,
        quarterfinal_b2_id: quarterfinals[3].id,
        semifinal_a_id: semifinal_a.id,
        semifinal_b_id: semifinal_b.id,
        final_id: final_match.id,
        third_place_id: third_place_match.id,
        pairs,
    }
}

async fn start_match(test: &TestDb, tournament_id: Uuid, token: &str, match_id: Uuid) {
    let uri = format!("/tournaments/{tournament_id}/matches/{match_id}/start");
    let (status, body) = call_app(&test.app, Method::POST, &uri, Some(token), None).await;
    assert_eq!(StatusCode::OK, status, "match start failed: {body}");
}

async fn complete_match(
    test: &TestDb,
    tournament_id: Uuid,
    token: &str,
    match_id: Uuid,
    winner_id: Uuid,
    winner_score: i16,
    loser_score: i16,
) -> (StatusCode, Value) {
    let uri = format!("/tournaments/{tournament_id}/matches/{match_id}/complete");
    call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(token),
        Some(json!({
            "winner_id": winner_id,
            "winner_score": winner_score,
            "loser_score": loser_score,
        })),
    )
    .await
}

async fn complete_match_success(
    test: &TestDb,
    tournament_id: Uuid,
    token: &str,
    match_id: Uuid,
    winner_id: Uuid,
    winner_score: i16,
    loser_score: i16,
) {
    start_match(test, tournament_id, token, match_id).await;
    let (status, body) = complete_match(
        test,
        tournament_id,
        token,
        match_id,
        winner_id,
        winner_score,
        loser_score,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "match completion failed: {body}");
}

async fn correct_score(
    test: &TestDb,
    tournament_id: Uuid,
    token: &str,
    match_id: Uuid,
    winner_id: Uuid,
    winner_score: i16,
    loser_score: i16,
) -> (StatusCode, Value) {
    let uri = format!("/tournaments/{tournament_id}/matches/{match_id}/correct-score");
    call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(token),
        Some(json!({
            "winner_id": winner_id,
            "winner_score": winner_score,
            "loser_score": loser_score,
            "shuttles_used": 2
        })),
    )
    .await
}

async fn correct_score_success(
    test: &TestDb,
    tournament_id: Uuid,
    token: &str,
    match_id: Uuid,
    winner_id: Uuid,
    winner_score: i16,
    loser_score: i16,
) {
    let (status, body) = correct_score(
        test,
        tournament_id,
        token,
        match_id,
        winner_id,
        winner_score,
        loser_score,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "score correction failed: {body}");
}

fn assert_pending_result_cleared(match_: &match_entity::Model) {
    assert_eq!("pending", match_.status);
    assert_eq!(None, match_.winner_id);
    assert_eq!(None, match_.loser_id);
    assert_eq!(None, match_.winner_score);
    assert_eq!(None, match_.loser_score);
    assert_eq!(None, match_.started_at);
    assert_eq!(None, match_.completed_at);
    assert_eq!(None, match_.walkover_reason);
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
        .expect("failed to load group standing")
        .expect("group standing missing")
}

#[tokio::test]
async fn corrected_semifinal_reverses_completed_and_ongoing_downstream_matches_and_is_repeatable() {
    let test = TestDb::new().await;
    let fixture = semifinal_fixture(&test).await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_a_id,
        fixture.pairs[0].id,
        21,
        12,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_b_id,
        fixture.pairs[2].id,
        21,
        13,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.final_id,
        fixture.pairs[0].id,
        21,
        10,
    )
    .await;
    start_match(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.third_place_id,
    )
    .await;

    correct_score_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_a_id,
        fixture.pairs[1].id,
        21,
        19,
    )
    .await;

    let source = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!(Some(fixture.pairs[1].id), source.winner_id);
    assert_eq!(Some(fixture.pairs[0].id), source.loser_id);
    assert_eq!(Some(21), source.winner_score);
    assert_eq!(Some(19), source.loser_score);
    assert_eq!(Some(2), source.shuttles_used);

    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(Some(fixture.pairs[1].id), final_match.pair_a_id);
    assert_eq!(Some(fixture.pairs[2].id), final_match.pair_b_id);
    assert_pending_result_cleared(&final_match);
    let third_place = reload_match(&test.db, fixture.third_place_id).await;
    assert_eq!(Some(fixture.pairs[0].id), third_place.pair_a_id);
    assert_eq!(Some(fixture.pairs[3].id), third_place.pair_b_id);
    assert_pending_result_cleared(&third_place);

    correct_score_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_a_id,
        fixture.pairs[1].id,
        21,
        17,
    )
    .await;
    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(Some(fixture.pairs[1].id), final_match.pair_a_id);
    assert_eq!(Some(fixture.pairs[2].id), final_match.pair_b_id);
    assert_pending_result_cleared(&final_match);
    let third_place = reload_match(&test.db, fixture.third_place_id).await;
    assert_eq!(Some(fixture.pairs[0].id), third_place.pair_a_id);
    assert_eq!(Some(fixture.pairs[3].id), third_place.pair_b_id);
    assert_pending_result_cleared(&third_place);

    test.cleanup().await;
}

#[tokio::test]
async fn corrected_terminal_final_rewrites_result_in_place() {
    let test = TestDb::new().await;
    let fixture = semifinal_fixture(&test).await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_a_id,
        fixture.pairs[0].id,
        21,
        12,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_b_id,
        fixture.pairs[2].id,
        21,
        13,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.final_id,
        fixture.pairs[0].id,
        21,
        10,
    )
    .await;

    correct_score_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.final_id,
        fixture.pairs[2].id,
        21,
        18,
    )
    .await;

    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(fixture.final_id, final_match.id);
    assert_eq!("completed", final_match.status);
    assert_eq!(Some(fixture.pairs[0].id), final_match.pair_a_id);
    assert_eq!(Some(fixture.pairs[2].id), final_match.pair_b_id);
    assert_eq!(Some(fixture.pairs[2].id), final_match.winner_id);
    assert_eq!(Some(fixture.pairs[0].id), final_match.loser_id);
    assert_eq!(Some(21), final_match.winner_score);
    assert_eq!(Some(18), final_match.loser_score);
    assert_eq!(Some(2), final_match.shuttles_used);

    let semifinal_a = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!("completed", semifinal_a.status);
    assert_eq!(Some(fixture.pairs[0].id), semifinal_a.winner_id);
    let semifinal_b = reload_match(&test.db, fixture.semifinal_b_id).await;
    assert_eq!("completed", semifinal_b.status);
    assert_eq!(Some(fixture.pairs[2].id), semifinal_b.winner_id);

    test.cleanup().await;
}

#[tokio::test]
async fn multi_level_correction_reverses_transitive_chain_and_preserves_sibling_slots() {
    let test = TestDb::new().await;
    let fixture = multi_level_fixture(&test).await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.quarterfinal_a1_id,
        fixture.pairs[0].id,
        21,
        9,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.quarterfinal_a2_id,
        fixture.pairs[2].id,
        21,
        10,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.quarterfinal_b1_id,
        fixture.pairs[4].id,
        21,
        11,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.quarterfinal_b2_id,
        fixture.pairs[6].id,
        21,
        12,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_a_id,
        fixture.pairs[0].id,
        21,
        13,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_b_id,
        fixture.pairs[4].id,
        21,
        14,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.final_id,
        fixture.pairs[0].id,
        21,
        15,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.third_place_id,
        fixture.pairs[2].id,
        21,
        16,
    )
    .await;

    correct_score_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.quarterfinal_a1_id,
        fixture.pairs[1].id,
        21,
        18,
    )
    .await;

    let source = reload_match(&test.db, fixture.quarterfinal_a1_id).await;
    assert_eq!(Some(fixture.pairs[1].id), source.winner_id);
    assert_eq!(Some(fixture.pairs[0].id), source.loser_id);

    let semifinal_a = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!(Some(fixture.pairs[1].id), semifinal_a.pair_a_id);
    assert_eq!(Some(fixture.pairs[2].id), semifinal_a.pair_b_id);
    assert_pending_result_cleared(&semifinal_a);

    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(None, final_match.pair_a_id);
    assert_eq!(Some(fixture.pairs[4].id), final_match.pair_b_id);
    assert_pending_result_cleared(&final_match);

    let third_place = reload_match(&test.db, fixture.third_place_id).await;
    assert_eq!(None, third_place.pair_a_id);
    assert_eq!(Some(fixture.pairs[6].id), third_place.pair_b_id);
    assert_pending_result_cleared(&third_place);

    let semifinal_b = reload_match(&test.db, fixture.semifinal_b_id).await;
    assert_eq!("completed", semifinal_b.status);
    assert_eq!(Some(fixture.pairs[4].id), semifinal_b.winner_id);
    assert_eq!(Some(fixture.pairs[6].id), semifinal_b.loser_id);
    let quarterfinal_a2 = reload_match(&test.db, fixture.quarterfinal_a2_id).await;
    assert_eq!("completed", quarterfinal_a2.status);
    assert_eq!(Some(fixture.pairs[2].id), quarterfinal_a2.winner_id);

    test.cleanup().await;
}

#[tokio::test]
async fn group_correction_recomputes_exact_standings_and_invalidates_rankings_repeatedly() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let group = fixtures.group(tournament.id).await;
    let pair_a = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let pair_b = insert_pair(&mut fixtures, tournament.id, community.id).await;
    fixtures.group_member(group.id, pair_a.id).await;
    fixtures.group_member(group.id, pair_b.id).await;
    let match_ = fixtures
        .match_(tournament.id, round.id, Some(pair_a.id), Some(pair_b.id))
        .await;
    let ranking = fixtures
        .second_place_ranking(tournament.id, pair_b.id, group.id)
        .await;

    complete_match_success(&test, tournament.id, &token, match_.id, pair_a.id, 21, 10).await;
    correct_score_success(&test, tournament.id, &token, match_.id, pair_b.id, 21, 19).await;

    let pair_a_standing = standing_row(&test.db, group.id, pair_a.id).await;
    let pair_b_standing = standing_row(&test.db, group.id, pair_b.id).await;
    assert_eq!(
        (1, 0, 1, 19, 21),
        (
            pair_a_standing.matches_played,
            pair_a_standing.wins,
            pair_a_standing.losses,
            pair_a_standing.pf,
            pair_a_standing.pa
        )
    );
    assert_eq!(
        (1, 1, 0, 21, 19),
        (
            pair_b_standing.matches_played,
            pair_b_standing.wins,
            pair_b_standing.losses,
            pair_b_standing.pf,
            pair_b_standing.pa
        )
    );

    correct_score_success(&test, tournament.id, &token, match_.id, pair_b.id, 21, 15).await;
    let pair_a_standing = standing_row(&test.db, group.id, pair_a.id).await;
    let pair_b_standing = standing_row(&test.db, group.id, pair_b.id).await;
    assert_eq!(
        (1, 0, 1, 15, 21),
        (
            pair_a_standing.matches_played,
            pair_a_standing.wins,
            pair_a_standing.losses,
            pair_a_standing.pf,
            pair_a_standing.pa
        )
    );
    assert_eq!(
        (1, 1, 0, 21, 15),
        (
            pair_b_standing.matches_played,
            pair_b_standing.wins,
            pair_b_standing.losses,
            pair_b_standing.pf,
            pair_b_standing.pa
        )
    );
    assert_eq!(Some(2), pair_a_standing.position);
    assert_eq!(Some(1), pair_b_standing.position);

    let ranking = second_place_ranking::Entity::find_by_id(ranking.id)
        .one(&test.db)
        .await
        .expect("failed to reload second-place ranking")
        .expect("second-place ranking missing");
    assert_eq!(None, ranking.rank);
    assert_eq!(None, ranking.advancement);

    test.cleanup().await;
}

#[tokio::test]
async fn group_correction_ignores_inconsistent_completed_matches_outside_group() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let admin = fixtures.admin_for_tournament(tournament.id).await;
    let token = bearer_token(admin.id, &admin.email, &["admin"]);
    let phase = fixtures.phase(tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let group = fixtures.group(tournament.id).await;
    let pair_a = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let pair_b = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let outside_pair_a = insert_pair(&mut fixtures, tournament.id, community.id).await;
    let outside_pair_b = insert_pair(&mut fixtures, tournament.id, community.id).await;
    fixtures.group_member(group.id, pair_a.id).await;
    fixtures.group_member(group.id, pair_b.id).await;
    let match_ = fixtures
        .match_(tournament.id, round.id, Some(pair_a.id), Some(pair_b.id))
        .await;
    let unrelated_match = fixtures
        .match_(
            tournament.id,
            round.id,
            Some(outside_pair_a.id),
            Some(outside_pair_b.id),
        )
        .await;
    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(unrelated_match.id),
        status: Set("completed".to_string()),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(&test.db)
    .await
    .expect("failed to corrupt unrelated completed match");

    complete_match_success(&test, tournament.id, &token, match_.id, pair_a.id, 21, 10).await;
    correct_score_success(&test, tournament.id, &token, match_.id, pair_b.id, 21, 18).await;

    let pair_a_standing = standing_row(&test.db, group.id, pair_a.id).await;
    let pair_b_standing = standing_row(&test.db, group.id, pair_b.id).await;
    assert_eq!(
        (1, 0, 1, 18, 21),
        (
            pair_a_standing.matches_played,
            pair_a_standing.wins,
            pair_a_standing.losses,
            pair_a_standing.pf,
            pair_a_standing.pa
        )
    );
    assert_eq!(
        (1, 1, 0, 21, 18),
        (
            pair_b_standing.matches_played,
            pair_b_standing.wins,
            pair_b_standing.losses,
            pair_b_standing.pf,
            pair_b_standing.pa
        )
    );

    test.cleanup().await;
}

#[tokio::test]
async fn inconsistent_downstream_occupant_rejects_without_partial_reversal() {
    let test = TestDb::new().await;
    let fixture = semifinal_fixture(&test).await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_a_id,
        fixture.pairs[0].id,
        21,
        12,
    )
    .await;
    seed_pair_a(&test.db, fixture.final_id, fixture.pairs[4].id).await;

    let (status, body) = correct_score(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_a_id,
        fixture.pairs[1].id,
        21,
        19,
    )
    .await;
    assert_eq!(
        StatusCode::CONFLICT,
        status,
        "inconsistent occupant unexpectedly corrected: {body}"
    );

    let source = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!(Some(fixture.pairs[0].id), source.winner_id);
    assert_eq!(Some(fixture.pairs[1].id), source.loser_id);
    assert_eq!(Some(21), source.winner_score);
    assert_eq!(Some(12), source.loser_score);
    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(Some(fixture.pairs[4].id), final_match.pair_a_id);
    let third_place = reload_match(&test.db, fixture.third_place_id).await;
    assert_eq!(Some(fixture.pairs[1].id), third_place.pair_a_id);

    test.cleanup().await;
}

#[tokio::test]
async fn concurrent_correction_and_downstream_completion_leave_consistent_reset_state() {
    let test = TestDb::new().await;
    let fixture = semifinal_fixture(&test).await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_a_id,
        fixture.pairs[0].id,
        21,
        12,
    )
    .await;
    complete_match_success(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.semifinal_b_id,
        fixture.pairs[2].id,
        21,
        13,
    )
    .await;
    start_match(
        &test,
        fixture.tournament_id,
        &fixture.token,
        fixture.final_id,
    )
    .await;

    let ((correction_status, correction_body), (completion_status, completion_body)) = tokio::join!(
        correct_score(
            &test,
            fixture.tournament_id,
            &fixture.token,
            fixture.semifinal_a_id,
            fixture.pairs[0].id,
            21,
            18,
        ),
        complete_match(
            &test,
            fixture.tournament_id,
            &fixture.token,
            fixture.final_id,
            fixture.pairs[0].id,
            21,
            9,
        ),
    );
    assert_eq!(
        StatusCode::OK,
        correction_status,
        "concurrent correction failed: {correction_body}"
    );
    assert!(
        matches!(
            completion_status,
            StatusCode::OK | StatusCode::BAD_REQUEST | StatusCode::CONFLICT
        ),
        "unexpected concurrent completion outcome {completion_status}: {completion_body}"
    );

    let final_match = reload_match(&test.db, fixture.final_id).await;
    assert_eq!(Some(fixture.pairs[0].id), final_match.pair_a_id);
    assert_eq!(Some(fixture.pairs[2].id), final_match.pair_b_id);
    assert_pending_result_cleared(&final_match);
    let source = reload_match(&test.db, fixture.semifinal_a_id).await;
    assert_eq!(Some(18), source.loser_score);

    test.cleanup().await;
}
