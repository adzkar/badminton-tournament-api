mod common;

use badminton_tournament_api::domain::repositories::group_standing_repository::{
    GroupStandingRepository, MatchStandingResult, StandingPositionUpdate,
};
use badminton_tournament_api::error::AppError;
use badminton_tournament_api::infrastructure::database::entities::group_standing;
use badminton_tournament_api::infrastructure::database::sea_group_standing_repository::SeaGroupStandingRepository;
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use std::sync::Arc;
use uuid::Uuid;

async fn standing(
    db: &DatabaseConnection,
    group_id: Uuid,
    pair_id: Uuid,
) -> Option<group_standing::Model> {
    group_standing::Entity::find()
        .filter(group_standing::Column::GroupId.eq(group_id))
        .filter(group_standing::Column::PairId.eq(pair_id))
        .one(db)
        .await
        .expect("failed to load group standing")
}

struct PairFixture {
    winner_pair_id: Uuid,
    loser_pair_id: Uuid,
    group_id: Uuid,
}

async fn pair_fixture(test: &TestDb) -> PairFixture {
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let group = fixtures.group(tournament.id).await;
    let player1 = fixtures.player(tournament.id, community.id).await;
    let player2 = fixtures.player(tournament.id, community.id).await;
    let player3 = fixtures.player(tournament.id, community.id).await;
    let player4 = fixtures.player(tournament.id, community.id).await;
    let winner_pair = fixtures
        .player_pair(tournament.id, player1.id, player2.id)
        .await;
    let loser_pair = fixtures
        .player_pair(tournament.id, player3.id, player4.id)
        .await;
    PairFixture {
        winner_pair_id: winner_pair.id,
        loser_pair_id: loser_pair.id,
        group_id: group.id,
    }
}

fn result(fixture: &PairFixture) -> MatchStandingResult {
    MatchStandingResult {
        group_id: fixture.group_id,
        winner_pair_id: fixture.winner_pair_id,
        loser_pair_id: fixture.loser_pair_id,
        winner_score: 21,
        loser_score: 12,
    }
}

fn assert_group_standing_not_found(error: AppError, group_id: Uuid, pair_id: Uuid) {
    match error {
        AppError::GroupStandingNotFound {
            group_id: actual_group_id,
            pair_id: actual_pair_id,
        } => {
            assert_eq!(group_id, actual_group_id);
            assert_eq!(pair_id, actual_pair_id);
        }
        other => panic!("expected group standing not found, got {other:?}"),
    }
}

#[tokio::test]
async fn match_result_and_reverse_update_both_standings_together() {
    let test = TestDb::new().await;
    let fixture = pair_fixture(&test).await;
    let repository = SeaGroupStandingRepository::new(Arc::new(test.db.clone()));

    repository
        .apply_match_result(result(&fixture))
        .await
        .expect("failed to apply match result");
    let winner = standing(&test.db, fixture.group_id, fixture.winner_pair_id)
        .await
        .expect("winner standing missing");
    let loser = standing(&test.db, fixture.group_id, fixture.loser_pair_id)
        .await
        .expect("loser standing missing");
    assert_eq!(
        (1, 1, 0, 21, 12, 9),
        (
            winner.matches_played,
            winner.wins,
            winner.losses,
            winner.pf,
            winner.pa,
            winner.pd
        )
    );
    assert_eq!(
        (1, 0, 1, 12, 21, -9),
        (
            loser.matches_played,
            loser.wins,
            loser.losses,
            loser.pf,
            loser.pa,
            loser.pd
        )
    );

    repository
        .reverse_match_result(result(&fixture))
        .await
        .expect("failed to reverse match result");
    let winner = standing(&test.db, fixture.group_id, fixture.winner_pair_id)
        .await
        .expect("winner standing missing after reverse");
    let loser = standing(&test.db, fixture.group_id, fixture.loser_pair_id)
        .await
        .expect("loser standing missing after reverse");
    assert_eq!(
        (0, 0, 0, 0, 0, 0),
        (
            winner.matches_played,
            winner.wins,
            winner.losses,
            winner.pf,
            winner.pa,
            winner.pd
        )
    );
    assert_eq!(
        (0, 0, 0, 0, 0, 0),
        (
            loser.matches_played,
            loser.wins,
            loser.losses,
            loser.pf,
            loser.pa,
            loser.pd
        )
    );

    test.cleanup().await;
}

#[tokio::test]
async fn failed_match_result_update_rolls_back_the_winner_side() {
    let test = TestDb::new().await;
    let fixture = pair_fixture(&test).await;
    let repository = SeaGroupStandingRepository::new(Arc::new(test.db.clone()));
    let mut failed_result = result(&fixture);
    failed_result.loser_pair_id = Uuid::new_v4();

    let result = repository.apply_match_result(failed_result).await;

    assert!(result.is_err(), "missing loser pair was accepted");
    assert!(
        standing(&test.db, fixture.group_id, fixture.winner_pair_id)
            .await
            .is_none(),
        "failed loser update left a partial winner standing"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn missing_standing_row_reports_group_standing_not_found() {
    let test = TestDb::new().await;
    let fixture = pair_fixture(&test).await;
    let repository = SeaGroupStandingRepository::new(Arc::new(test.db.clone()));

    let error = repository
        .update(fixture.group_id, fixture.winner_pair_id, 1, 1, 0, 21, 12, 9)
        .await
        .expect_err("missing standing row accepted for update");
    assert_group_standing_not_found(error, fixture.group_id, fixture.winner_pair_id);

    let error = repository
        .set_position(fixture.group_id, fixture.winner_pair_id, 1, None)
        .await
        .expect_err("missing standing row accepted for position assignment");
    assert_group_standing_not_found(error, fixture.group_id, fixture.winner_pair_id);

    let error = repository
        .clear_position(fixture.group_id, fixture.winner_pair_id)
        .await
        .expect_err("missing standing row accepted for position clearing");
    assert_group_standing_not_found(error, fixture.group_id, fixture.winner_pair_id);

    let error = repository
        .replace_positions(
            fixture.group_id,
            vec![StandingPositionUpdate {
                pair_id: fixture.winner_pair_id,
                position: Some(1),
                tiebreak_method: None,
            }],
        )
        .await
        .expect_err("missing standing row accepted for batch position replacement");
    assert_group_standing_not_found(error, fixture.group_id, fixture.winner_pair_id);

    test.cleanup().await;
}

#[tokio::test]
async fn position_replacement_is_atomic_across_all_rows() {
    let test = TestDb::new().await;
    let fixture = pair_fixture(&test).await;
    let repository = SeaGroupStandingRepository::new(Arc::new(test.db.clone()));
    repository
        .apply_match_result(result(&fixture))
        .await
        .expect("failed to seed standings");

    let failure = repository
        .replace_positions(
            fixture.group_id,
            vec![
                StandingPositionUpdate {
                    pair_id: fixture.winner_pair_id,
                    position: Some(1),
                    tiebreak_method: None,
                },
                StandingPositionUpdate {
                    pair_id: Uuid::new_v4(),
                    position: Some(2),
                    tiebreak_method: None,
                },
            ],
        )
        .await;
    assert!(failure.is_err(), "missing pair position was accepted");
    let winner = standing(&test.db, fixture.group_id, fixture.winner_pair_id)
        .await
        .expect("winner standing missing");
    assert_eq!(
        None, winner.position,
        "failed batch position replacement left a partial update"
    );

    repository
        .replace_positions(
            fixture.group_id,
            vec![
                StandingPositionUpdate {
                    pair_id: fixture.winner_pair_id,
                    position: Some(1),
                    tiebreak_method: None,
                },
                StandingPositionUpdate {
                    pair_id: fixture.loser_pair_id,
                    position: Some(2),
                    tiebreak_method: None,
                },
            ],
        )
        .await
        .expect("valid batch position replacement failed");
    let winner = standing(&test.db, fixture.group_id, fixture.winner_pair_id)
        .await
        .expect("winner standing missing after valid replacement");
    let loser = standing(&test.db, fixture.group_id, fixture.loser_pair_id)
        .await
        .expect("loser standing missing after valid replacement");
    assert_eq!(Some(1), winner.position);
    assert_eq!(Some(2), loser.position);

    test.cleanup().await;
}
