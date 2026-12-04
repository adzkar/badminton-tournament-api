mod common;

use badminton_tournament_api::domain::models::second_place_ranking::{
    Advancement, SecondPlaceRanking,
};
use badminton_tournament_api::domain::repositories::group_repository::GroupRepository;
use badminton_tournament_api::domain::repositories::second_place_ranking_repository::SecondPlaceRankingRepository;
use badminton_tournament_api::infrastructure::database::entities::{
    group_members, groups, second_place_ranking,
};
use badminton_tournament_api::infrastructure::database::sea_group_repository::SeaGroupRepository;
use badminton_tournament_api::infrastructure::database::sea_second_place_ranking_repository::SeaSecondPlaceRankingRepository;
use chrono::Utc;
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, DbBackend, EntityTrait, PaginatorTrait,
    QueryFilter, Statement,
};
use std::sync::Arc;
use uuid::Uuid;

async fn execute(db: &DatabaseConnection, sql: &str) {
    db.execute(Statement::from_string(DbBackend::Postgres, sql))
        .await
        .expect("failed to execute trigger-management SQL");
}

async fn install_second_group_member_failure(db: &DatabaseConnection) {
    execute(
        db,
        "CREATE OR REPLACE FUNCTION fail_ws02_second_group_member() RETURNS trigger AS $$ DECLARE member_count integer; BEGIN SELECT count(*) INTO member_count FROM group_members WHERE group_id = NEW.group_id; IF member_count >= 1 THEN RAISE EXCEPTION 'forced second group member failure'; END IF; RETURN NEW; END; $$ LANGUAGE plpgsql",
    )
    .await;
    execute(
        db,
        "CREATE TRIGGER ws02_fail_second_group_member BEFORE INSERT ON group_members FOR EACH ROW EXECUTE FUNCTION fail_ws02_second_group_member()",
    )
    .await;
}

async fn drop_second_group_member_failure(db: &DatabaseConnection) {
    execute(
        db,
        "DROP TRIGGER IF EXISTS ws02_fail_second_group_member ON group_members",
    )
    .await;
    execute(
        db,
        "DROP FUNCTION IF EXISTS fail_ws02_second_group_member()",
    )
    .await;
}

async fn install_group_member_insert_failure(db: &DatabaseConnection) {
    execute(
        db,
        "CREATE OR REPLACE FUNCTION fail_ws02_group_member_insert() RETURNS trigger AS $$ BEGIN RAISE EXCEPTION 'forced group member failure'; END; $$ LANGUAGE plpgsql",
    )
    .await;
    execute(
        db,
        "CREATE TRIGGER ws02_fail_group_member_insert BEFORE INSERT ON group_members FOR EACH ROW EXECUTE FUNCTION fail_ws02_group_member_insert()",
    )
    .await;
}

async fn drop_group_member_insert_failure(db: &DatabaseConnection) {
    execute(
        db,
        "DROP TRIGGER IF EXISTS ws02_fail_group_member_insert ON group_members",
    )
    .await;
    execute(
        db,
        "DROP FUNCTION IF EXISTS fail_ws02_group_member_insert()",
    )
    .await;
}

async fn install_second_ranking_failure(db: &DatabaseConnection) {
    execute(
        db,
        "CREATE OR REPLACE FUNCTION fail_ws02_second_ranking() RETURNS trigger AS $$ DECLARE ranking_count integer; BEGIN SELECT count(*) INTO ranking_count FROM second_place_ranking WHERE tournament_id = NEW.tournament_id; IF ranking_count >= 1 THEN RAISE EXCEPTION 'forced second ranking failure'; END IF; RETURN NEW; END; $$ LANGUAGE plpgsql",
    )
    .await;
    execute(
        db,
        "CREATE TRIGGER ws02_fail_second_ranking BEFORE INSERT ON second_place_ranking FOR EACH ROW EXECUTE FUNCTION fail_ws02_second_ranking()",
    )
    .await;
}

async fn drop_second_ranking_failure(db: &DatabaseConnection) {
    execute(
        db,
        "DROP TRIGGER IF EXISTS ws02_fail_second_ranking ON second_place_ranking",
    )
    .await;
    execute(db, "DROP FUNCTION IF EXISTS fail_ws02_second_ranking()").await;
}

async fn member_count(db: &DatabaseConnection, group_id: Uuid, pair_id: Uuid) -> u64 {
    group_members::Entity::find()
        .filter(group_members::Column::GroupId.eq(group_id))
        .filter(group_members::Column::PairId.eq(pair_id))
        .count(db)
        .await
        .expect("failed to count group members")
}

fn ranking(tournament_id: Uuid, pair_id: Uuid, group_id: Uuid, rank: i16) -> SecondPlaceRanking {
    SecondPlaceRanking {
        id: Uuid::new_v4(),
        tournament_id,
        pair_id,
        group_id,
        rank: Some(rank),
        advancement: Some(Advancement::DirectKnockout),
        updated_at: Utc::now(),
    }
}

#[tokio::test]
async fn group_creation_rolls_back_group_and_members_when_a_member_insert_fails() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let player1 = fixtures.player(tournament.id, community.id).await;
    let player2 = fixtures.player(tournament.id, community.id).await;
    let player3 = fixtures.player(tournament.id, community.id).await;
    let player4 = fixtures.player(tournament.id, community.id).await;
    let pair1 = fixtures
        .player_pair(tournament.id, player1.id, player2.id)
        .await;
    let pair2 = fixtures
        .player_pair(tournament.id, player3.id, player4.id)
        .await;
    let repository = SeaGroupRepository::new(Arc::new(test.db.clone()));
    install_second_group_member_failure(&test.db).await;

    let result = repository
        .create_with_members(
            tournament.id,
            "Atomic".to_string(),
            vec![pair1.id, pair2.id],
        )
        .await;

    assert!(
        result.is_err(),
        "forced second member insert unexpectedly succeeded"
    );
    let group_count = groups::Entity::find()
        .filter(groups::Column::Name.eq("Atomic"))
        .count(&test.db)
        .await
        .expect("failed to count rolled-back groups");
    assert_eq!(0, group_count, "failed member insert left a partial group");
    let member_rows = group_members::Entity::find()
        .count(&test.db)
        .await
        .expect("failed to count rolled-back members");
    assert_eq!(0, member_rows, "failed member insert left partial members");

    drop_second_group_member_failure(&test.db).await;
    test.cleanup().await;
}

#[tokio::test]
async fn group_member_replacement_rolls_back_and_preserves_existing_members() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let player1 = fixtures.player(tournament.id, community.id).await;
    let player2 = fixtures.player(tournament.id, community.id).await;
    let player3 = fixtures.player(tournament.id, community.id).await;
    let player4 = fixtures.player(tournament.id, community.id).await;
    let pair1 = fixtures
        .player_pair(tournament.id, player1.id, player2.id)
        .await;
    let pair2 = fixtures
        .player_pair(tournament.id, player3.id, player4.id)
        .await;
    let group = fixtures.group(tournament.id).await;
    fixtures.group_member(group.id, pair1.id).await;
    let repository = SeaGroupRepository::new(Arc::new(test.db.clone()));
    install_group_member_insert_failure(&test.db).await;

    let result = repository
        .update_with_members(
            group.id,
            Some("RolledBack".to_string()),
            Some(vec![pair2.id]),
        )
        .await;

    assert!(
        result.is_err(),
        "forced replacement insert unexpectedly succeeded"
    );
    let persisted_group = groups::Entity::find_by_id(group.id)
        .one(&test.db)
        .await
        .expect("failed to reload group")
        .expect("group missing");
    assert_eq!(
        group.name, persisted_group.name,
        "failed member replacement left a partial group-name update"
    );
    assert_eq!(
        1,
        member_count(&test.db, group.id, pair1.id).await,
        "failed replacement removed the original member"
    );
    assert_eq!(
        0,
        member_count(&test.db, group.id, pair2.id).await,
        "failed replacement left the new member"
    );

    drop_group_member_insert_failure(&test.db).await;
    test.cleanup().await;
}

#[tokio::test]
async fn successful_group_operations_create_and_replace_all_members_together() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let player1 = fixtures.player(tournament.id, community.id).await;
    let player2 = fixtures.player(tournament.id, community.id).await;
    let player3 = fixtures.player(tournament.id, community.id).await;
    let player4 = fixtures.player(tournament.id, community.id).await;
    let player5 = fixtures.player(tournament.id, community.id).await;
    let player6 = fixtures.player(tournament.id, community.id).await;
    let pair1 = fixtures
        .player_pair(tournament.id, player1.id, player2.id)
        .await;
    let pair2 = fixtures
        .player_pair(tournament.id, player3.id, player4.id)
        .await;
    let pair3 = fixtures
        .player_pair(tournament.id, player5.id, player6.id)
        .await;
    let repository = SeaGroupRepository::new(Arc::new(test.db.clone()));

    let group = repository
        .create_with_members(
            tournament.id,
            "Success".to_string(),
            vec![pair1.id, pair2.id],
        )
        .await
        .expect("atomic group creation failed");
    assert_eq!(2, {
        group_members::Entity::find()
            .filter(group_members::Column::GroupId.eq(group.id))
            .count(&test.db)
            .await
            .expect("failed to count created members")
    });

    repository
        .update_with_members(group.id, Some("Replaced".to_string()), Some(vec![pair3.id]))
        .await
        .expect("atomic member replacement failed");
    assert_eq!(0, member_count(&test.db, group.id, pair1.id).await);
    assert_eq!(0, member_count(&test.db, group.id, pair2.id).await);
    assert_eq!(1, member_count(&test.db, group.id, pair3.id).await);

    test.cleanup().await;
}

#[tokio::test]
async fn second_place_replacement_rolls_back_and_preserves_existing_rankings() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let group = fixtures.group(tournament.id).await;
    let player1 = fixtures.player(tournament.id, community.id).await;
    let player2 = fixtures.player(tournament.id, community.id).await;
    let player3 = fixtures.player(tournament.id, community.id).await;
    let player4 = fixtures.player(tournament.id, community.id).await;
    let player5 = fixtures.player(tournament.id, community.id).await;
    let player6 = fixtures.player(tournament.id, community.id).await;
    let pair1 = fixtures
        .player_pair(tournament.id, player1.id, player2.id)
        .await;
    let pair2 = fixtures
        .player_pair(tournament.id, player3.id, player4.id)
        .await;
    let pair3 = fixtures
        .player_pair(tournament.id, player5.id, player6.id)
        .await;
    let repository = SeaSecondPlaceRankingRepository::new(Arc::new(test.db.clone()));
    repository
        .replace_tournament(
            tournament.id,
            vec![ranking(tournament.id, pair1.id, group.id, 1)],
        )
        .await
        .expect("initial ranking replacement failed");
    install_second_ranking_failure(&test.db).await;

    let result = repository
        .replace_tournament(
            tournament.id,
            vec![
                ranking(tournament.id, pair2.id, group.id, 1),
                ranking(tournament.id, pair3.id, group.id, 2),
            ],
        )
        .await;

    assert!(
        result.is_err(),
        "forced second ranking insert unexpectedly succeeded"
    );
    let persisted = second_place_ranking::Entity::find()
        .filter(second_place_ranking::Column::TournamentId.eq(tournament.id))
        .all(&test.db)
        .await
        .expect("failed to reload rankings");
    assert_eq!(
        1,
        persisted.len(),
        "failed replacement did not preserve exactly one original ranking"
    );
    assert_eq!(
        pair1.id, persisted[0].pair_id,
        "failed replacement removed the original ranking"
    );

    drop_second_ranking_failure(&test.db).await;
    test.cleanup().await;
}

#[tokio::test]
async fn successful_second_place_replacement_replaces_all_rows_together() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let tournament = fixtures.tournament(None).await;
    let community = fixtures.community(tournament.id).await;
    let group = fixtures.group(tournament.id).await;
    let player1 = fixtures.player(tournament.id, community.id).await;
    let player2 = fixtures.player(tournament.id, community.id).await;
    let player3 = fixtures.player(tournament.id, community.id).await;
    let player4 = fixtures.player(tournament.id, community.id).await;
    let pair1 = fixtures
        .player_pair(tournament.id, player1.id, player2.id)
        .await;
    let pair2 = fixtures
        .player_pair(tournament.id, player3.id, player4.id)
        .await;
    let repository = SeaSecondPlaceRankingRepository::new(Arc::new(test.db.clone()));

    let created = repository
        .replace_tournament(
            tournament.id,
            vec![
                ranking(tournament.id, pair1.id, group.id, 1),
                ranking(tournament.id, pair2.id, group.id, 2),
            ],
        )
        .await
        .expect("atomic ranking replacement failed");

    assert_eq!(2, created.len());
    let persisted_count = second_place_ranking::Entity::find()
        .filter(second_place_ranking::Column::TournamentId.eq(tournament.id))
        .count(&test.db)
        .await
        .expect("failed to count replacement rankings");
    assert_eq!(2, persisted_count);

    test.cleanup().await;
}
