mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::{
    phase, player_pairs, r#match as match_entity, round, users,
};
use chrono::Utc;
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel,
    PaginatorTrait, QueryFilter, Set,
};
use serde_json::json;
use uuid::Uuid;

fn admin_token(user: &users::Model) -> String {
    bearer_token(user.id, &user.email, &["admin"])
}

async fn reload_match(db: &DatabaseConnection, id: Uuid) -> match_entity::Model {
    match_entity::Entity::find_by_id(id)
        .one(db)
        .await
        .expect("failed to reload match")
        .expect("match missing")
}

async fn set_match_status(db: &DatabaseConnection, id: Uuid, status: &str) {
    match_entity::ActiveModel {
        id: Set(id),
        status: Set(status.to_string()),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to set match status");
}

async fn set_round_sequence(
    db: &DatabaseConnection,
    round: round::Model,
    sequence: i16,
) -> round::Model {
    let mut active = round.into_active_model();
    active.sequence = Set(sequence);
    active
        .update(db)
        .await
        .expect("failed to set round sequence")
}

async fn soft_delete_round(db: &DatabaseConnection, round_id: Uuid) {
    round::ActiveModel {
        id: Set(round_id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to soft-delete round");
}

async fn soft_delete_phase(db: &DatabaseConnection, phase_id: Uuid) {
    phase::ActiveModel {
        id: Set(phase_id),
        deleted_at: Set(Some(Utc::now().into())),
        ..Default::default()
    }
    .update(db)
    .await
    .expect("failed to soft-delete phase");
}

async fn add_second_pair(
    fixtures: &mut FixtureBuilder<'_>,
    tournament_id: Uuid,
    community_id: Uuid,
) -> player_pairs::Model {
    let player3 = fixtures.player(tournament_id, community_id).await;
    let player4 = fixtures.player(tournament_id, community_id).await;
    fixtures
        .player_pair(tournament_id, player3.id, player4.id)
        .await
}

async fn tournament_match_count(db: &DatabaseConnection, tournament_id: Uuid) -> u64 {
    match_entity::Entity::find()
        .filter(match_entity::Column::TournamentId.eq(tournament_id))
        .count(db)
        .await
        .expect("failed to count tournament matches")
}

#[tokio::test]
async fn completion_and_correction_reject_invalid_result_scores() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let second_pair =
        add_second_pair(&mut fixtures, fixture.tournament.id, fixture.community.id).await;
    let match_ = fixtures
        .match_(
            fixture.tournament.id,
            round.id,
            Some(fixture.pair.id),
            Some(second_pair.id),
        )
        .await;
    let admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let token = admin_token(&admin);

    let start_uri = format!(
        "/tournaments/{}/matches/{}/start",
        fixture.tournament.id, match_.id
    );
    let (status, body) = call_app(&test.app, Method::POST, &start_uri, Some(&token), None).await;
    assert_eq!(StatusCode::OK, status, "match start failed: {body}");

    let complete_uri = format!(
        "/tournaments/{}/matches/{}/complete",
        fixture.tournament.id, match_.id
    );
    for (label, winner_score, loser_score) in [
        ("negative winner score", -1, 0),
        ("negative loser score", 21, -1),
        ("tied scores", 21, 21),
        ("inverted scores", 20, 21),
    ] {
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &complete_uri,
            Some(&token),
            Some(json!({
                "winner_id": fixture.pair.id,
                "winner_score": winner_score,
                "loser_score": loser_score,
                "shuttles_used": null
            })),
        )
        .await;
        assert_eq!(
            StatusCode::BAD_REQUEST,
            status,
            "completion accepted {label}: {body}"
        );
        let persisted = reload_match(&test.db, match_.id).await;
        assert_eq!("ongoing", persisted.status);
        assert!(persisted.winner_id.is_none());
        assert!(persisted.winner_score.is_none());
        assert!(persisted.loser_score.is_none());
    }

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &complete_uri,
        Some(&token),
        Some(json!({
            "winner_id": fixture.pair.id,
            "winner_score": 21,
            "loser_score": 19,
            "shuttles_used": null
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "valid completion failed: {body}");
    let persisted = reload_match(&test.db, match_.id).await;
    assert_eq!("completed", persisted.status);
    assert_eq!(Some(21), persisted.winner_score);
    assert_eq!(Some(19), persisted.loser_score);

    let correct_uri = format!(
        "/tournaments/{}/matches/{}/correct-score",
        fixture.tournament.id, match_.id
    );
    for (label, winner_score, loser_score) in [
        ("negative winner score", -1, 0),
        ("negative loser score", 21, -1),
        ("tied scores", 21, 21),
        ("inverted scores", 19, 21),
    ] {
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &correct_uri,
            Some(&token),
            Some(json!({
                "winner_id": fixture.pair.id,
                "winner_score": winner_score,
                "loser_score": loser_score,
                "shuttles_used": null
            })),
        )
        .await;
        assert_eq!(
            StatusCode::BAD_REQUEST,
            status,
            "correction accepted {label}: {body}"
        );
        let persisted = reload_match(&test.db, match_.id).await;
        assert_eq!(Some(21), persisted.winner_score);
        assert_eq!(Some(19), persisted.loser_score);
    }

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &correct_uri,
        Some(&token),
        Some(json!({
            "winner_id": fixture.pair.id,
            "winner_score": 21,
            "loser_score": 18,
            "shuttles_used": null
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "valid correction failed: {body}");
    let persisted = reload_match(&test.db, match_.id).await;
    assert_eq!(Some(21), persisted.winner_score);
    assert_eq!(Some(18), persisted.loser_score);

    test.cleanup().await;
}

#[tokio::test]
async fn seed_walkover_and_correction_reject_cross_tournament_pairs() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let second_pair =
        add_second_pair(&mut fixtures, fixture.tournament.id, fixture.community.id).await;
    let walkover_match = fixtures
        .match_(fixture.tournament.id, round.id, None, None)
        .await;
    let correction_match = fixtures
        .match_(
            fixture.tournament.id,
            round.id,
            Some(fixture.pair.id),
            Some(second_pair.id),
        )
        .await;
    let admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let token = admin_token(&admin);

    let seed_uri = format!(
        "/tournaments/{}/matches/{}/seed",
        fixture.tournament.id, walkover_match.id
    );
    for (label, body) in [
        (
            "cross-tournament pair_a",
            json!({"pair_a_id": other_fixture.pair.id, "pair_b_id": second_pair.id}),
        ),
        (
            "cross-tournament pair_b",
            json!({"pair_a_id": fixture.pair.id, "pair_b_id": other_fixture.pair.id}),
        ),
    ] {
        let (status, response) =
            call_app(&test.app, Method::POST, &seed_uri, Some(&token), Some(body)).await;
        assert_eq!(
            StatusCode::BAD_REQUEST,
            status,
            "seed accepted {label}: {response}"
        );
        let persisted = reload_match(&test.db, walkover_match.id).await;
        assert!(persisted.pair_a_id.is_none());
        assert!(persisted.pair_b_id.is_none());
    }

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &seed_uri,
        Some(&token),
        Some(json!({"pair_a_id": fixture.pair.id, "pair_b_id": second_pair.id})),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "valid seed failed: {body}");

    let walkover_uri = format!(
        "/tournaments/{}/matches/{}/walkover",
        fixture.tournament.id, walkover_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &walkover_uri,
        Some(&token),
        Some(json!({
            "winner_id": other_fixture.pair.id,
            "walkover_reason": "opponent withdrew"
        })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "walkover accepted a cross-tournament winner: {body}"
    );
    let persisted = reload_match(&test.db, walkover_match.id).await;
    assert_eq!("pending", persisted.status);
    assert!(persisted.winner_id.is_none());

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &walkover_uri,
        Some(&token),
        Some(json!({
            "winner_id": fixture.pair.id,
            "walkover_reason": "   "
        })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "walkover accepted a blank reason: {body}"
    );

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &walkover_uri,
        Some(&token),
        Some(json!({
            "winner_id": fixture.pair.id,
            "walkover_reason": "opponent withdrew"
        })),
    )
    .await;
    assert_eq!(StatusCode::OK, status, "valid walkover failed: {body}");
    let persisted = reload_match(&test.db, walkover_match.id).await;
    assert_eq!("walkover", persisted.status);
    assert_eq!(Some(fixture.pair.id), persisted.winner_id);
    assert_eq!(Some(second_pair.id), persisted.loser_id);
    assert_eq!(Some(21), persisted.winner_score);
    assert_eq!(Some(0), persisted.loser_score);
    assert!(persisted.started_at.is_none());
    assert!(persisted.completed_at.is_some());
    assert_eq!(
        Some("opponent withdrew"),
        persisted.walkover_reason.as_deref()
    );

    let start_uri = format!(
        "/tournaments/{}/matches/{}/start",
        fixture.tournament.id, correction_match.id
    );
    let (status, body) = call_app(&test.app, Method::POST, &start_uri, Some(&token), None).await;
    assert_eq!(
        StatusCode::OK,
        status,
        "correction fixture start failed: {body}"
    );
    let complete_uri = format!(
        "/tournaments/{}/matches/{}/complete",
        fixture.tournament.id, correction_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &complete_uri,
        Some(&token),
        Some(json!({
            "winner_id": fixture.pair.id,
            "winner_score": 21,
            "loser_score": 10,
            "shuttles_used": null
        })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "correction fixture completion failed: {body}"
    );

    let correct_uri = format!(
        "/tournaments/{}/matches/{}/correct-score",
        fixture.tournament.id, correction_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &correct_uri,
        Some(&token),
        Some(json!({
            "winner_id": other_fixture.pair.id,
            "winner_score": 21,
            "loser_score": 12,
            "shuttles_used": null
        })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "correction accepted a cross-tournament winner: {body}"
    );
    let persisted = reload_match(&test.db, correction_match.id).await;
    assert_eq!(Some(fixture.pair.id), persisted.winner_id);
    assert_eq!(Some(21), persisted.winner_score);
    assert_eq!(Some(10), persisted.loser_score);

    test.cleanup().await;
}

#[tokio::test]
async fn lifecycle_operations_reject_wrong_states() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    let second_pair =
        add_second_pair(&mut fixtures, fixture.tournament.id, fixture.community.id).await;
    let seeded_match = fixtures
        .match_(
            fixture.tournament.id,
            round.id,
            Some(fixture.pair.id),
            Some(second_pair.id),
        )
        .await;
    let unseeded_match = fixtures
        .match_(fixture.tournament.id, round.id, None, None)
        .await;
    let admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let token = admin_token(&admin);
    let base_uri = format!(
        "/tournaments/{}/matches/{}",
        fixture.tournament.id, seeded_match.id
    );

    let unseeded_start_uri = format!(
        "/tournaments/{}/matches/{}/start",
        fixture.tournament.id, unseeded_match.id
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &unseeded_start_uri,
        Some(&token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "start accepted an unseeded pending match: {body}"
    );

    set_match_status(&test.db, seeded_match.id, "ongoing").await;
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{base_uri}/start"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "start accepted a non-pending match: {body}"
    );

    set_match_status(&test.db, seeded_match.id, "pending").await;
    let result_body = json!({
        "winner_id": fixture.pair.id,
        "winner_score": 21,
        "loser_score": 10,
        "shuttles_used": null
    });
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{base_uri}/complete"),
        Some(&token),
        Some(result_body.clone()),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "complete accepted a pending match: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{base_uri}/correct-score"),
        Some(&token),
        Some(result_body),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "correct-score accepted a pending match: {body}"
    );
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{base_uri}/reset"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "reset accepted a pending match: {body}"
    );

    set_match_status(&test.db, seeded_match.id, "completed").await;
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &format!("{base_uri}/walkover"),
        Some(&token),
        Some(json!({
            "winner_id": fixture.pair.id,
            "walkover_reason": "opponent withdrew"
        })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "walkover accepted a completed match: {body}"
    );

    for terminal_status in ["completed", "walkover"] {
        set_match_status(&test.db, seeded_match.id, terminal_status).await;
        for (method, suffix, body, label) in [
            (
                Method::PATCH,
                "",
                Some(json!({"points_to_win": 21})),
                "update",
            ),
            (
                Method::POST,
                "/seed",
                Some(json!({"pair_a_id": fixture.pair.id})),
                "seed",
            ),
            (Method::DELETE, "/seed/a", None, "unseed"),
        ] {
            let (status, response) = call_app(
                &test.app,
                method,
                &format!("{base_uri}{suffix}"),
                Some(&token),
                body,
            )
            .await;
            assert_eq!(
                StatusCode::BAD_REQUEST,
                status,
                "{label} accepted a {terminal_status} match: {response}"
            );
        }
        let persisted = reload_match(&test.db, seeded_match.id).await;
        assert_eq!(terminal_status, persisted.status);
    }

    set_match_status(&test.db, seeded_match.id, "ongoing").await;
    let (status, body) = call_app(
        &test.app,
        Method::DELETE,
        &format!("{base_uri}/seed/a"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "unseed accepted an ongoing match: {body}"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn match_create_validates_manual_bracket_wiring_contract() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let other_phase = fixtures.phase(other_fixture.tournament.id).await;
    let other_round = fixtures.round(other_phase.id).await;
    let other_match = fixtures
        .match_(other_fixture.tournament.id, other_round.id, None, None)
        .await;
    let second_pair =
        add_second_pair(&mut fixtures, fixture.tournament.id, fixture.community.id).await;
    let group_phase = fixtures.phase(fixture.tournament.id).await;
    let knockout_phase = fixtures.knockout_phase(fixture.tournament.id, 0).await;
    let group_round = fixtures.round(group_phase.id).await;
    let semifinal_round = fixtures.round(knockout_phase.id).await;
    let semifinal_round = set_round_sequence(&test.db, semifinal_round, 1).await;
    let final_round = fixtures.round(knockout_phase.id).await;
    let final_round = set_round_sequence(&test.db, final_round, 2).await;
    let deleted_later_round = fixtures.round(knockout_phase.id).await;
    let deleted_later_round = set_round_sequence(&test.db, deleted_later_round, 3).await;
    soft_delete_round(&test.db, deleted_later_round.id).await;
    let admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let token = admin_token(&admin);
    let create_uri = format!("/tournaments/{}/matches", fixture.tournament.id);

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &create_uri,
        Some(&token),
        Some(json!({"round_id": final_round.id})),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "unwired final match creation failed: {body}"
    );
    let final_match_id = Uuid::parse_str(
        body["data"]["id"]
            .as_str()
            .expect("created final match id must be a string"),
    )
    .expect("created final match id must be a UUID");

    let invalid_creates = [
        (
            "invalid slot value",
            json!({
                "round_id": semifinal_round.id,
                "next_match_id": final_match_id,
                "next_match_slot": "middle"
            }),
        ),
        (
            "next match without slot",
            json!({
                "round_id": semifinal_round.id,
                "next_match_id": final_match_id
            }),
        ),
        (
            "slot without next match",
            json!({
                "round_id": semifinal_round.id,
                "next_match_slot": "pair_a"
            }),
        ),
        (
            "group match wiring",
            json!({
                "round_id": group_round.id,
                "next_match_id": final_match_id,
                "next_match_slot": "pair_a"
            }),
        ),
        (
            "cross-tournament pair_b",
            json!({
                "round_id": final_round.id,
                "pair_b_id": other_fixture.pair.id
            }),
        ),
        (
            "cross-tournament next match",
            json!({
                "round_id": semifinal_round.id,
                "next_match_id": other_match.id,
                "next_match_slot": "pair_a"
            }),
        ),
        (
            "final-round wiring",
            json!({
                "round_id": final_round.id,
                "next_match_id": final_match_id,
                "next_match_slot": "pair_a"
            }),
        ),
        (
            "missing non-final wiring",
            json!({"round_id": semifinal_round.id}),
        ),
    ];

    for (label, body) in invalid_creates {
        let before = tournament_match_count(&test.db, fixture.tournament.id).await;
        let (status, response) = call_app(
            &test.app,
            Method::POST,
            &create_uri,
            Some(&token),
            Some(body),
        )
        .await;
        assert_eq!(
            StatusCode::BAD_REQUEST,
            status,
            "manual creation accepted {label}: {response}"
        );
        assert_eq!(
            before,
            tournament_match_count(&test.db, fixture.tournament.id).await,
            "rejected manual creation persisted a match for {label}"
        );
    }

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &create_uri,
        Some(&token),
        Some(json!({
            "round_id": semifinal_round.id,
            "next_match_id": final_match_id,
            "next_match_slot": "pair_a"
        })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "valid non-final wired match creation failed: {body}"
    );
    assert_eq!(
        Some(final_match_id.to_string()),
        body["data"]["next_match_id"].as_str().map(str::to_string)
    );
    assert_eq!(Some("pair_a"), body["data"]["next_match_slot"].as_str());
    let source_match_id = Uuid::parse_str(
        body["data"]["id"]
            .as_str()
            .expect("created source match id must be a string"),
    )
    .expect("created source match id must be a UUID");

    let source_uri = format!(
        "/tournaments/{}/matches/{}",
        fixture.tournament.id, source_match_id
    );
    let (status, response) = call_app(
        &test.app,
        Method::POST,
        &format!("{source_uri}/seed"),
        Some(&token),
        Some(json!({"pair_a_id": fixture.pair.id, "pair_b_id": second_pair.id})),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "wired source seed failed: {response}"
    );
    let (status, response) = call_app(
        &test.app,
        Method::POST,
        &format!("{source_uri}/start"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "wired source start failed: {response}"
    );
    let (status, response) = call_app(
        &test.app,
        Method::POST,
        &format!("{source_uri}/complete"),
        Some(&token),
        Some(json!({
            "winner_id": fixture.pair.id,
            "winner_score": 21,
            "loser_score": 12,
            "shuttles_used": null
        })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "wired source completion failed: {response}"
    );

    let advanced_final = reload_match(&test.db, final_match_id).await;
    assert_eq!(Some(fixture.pair.id), advanced_final.pair_a_id);
    assert!(advanced_final.pair_b_id.is_none());
    let completed_source = reload_match(&test.db, source_match_id).await;
    assert_eq!("completed", completed_source.status);
    assert_eq!(Some(final_match_id), completed_source.next_match_id);

    test.cleanup().await;
}

#[tokio::test]
async fn match_create_rejects_soft_deleted_round() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(phase.id).await;
    soft_delete_round(&test.db, round.id).await;
    let admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let token = admin_token(&admin);
    let create_uri = format!("/tournaments/{}/matches", fixture.tournament.id);
    let before = tournament_match_count(&test.db, fixture.tournament.id).await;

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &create_uri,
        Some(&token),
        Some(json!({"round_id": round.id})),
    )
    .await;

    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "manual creation accepted a soft-deleted round: {body}"
    );
    assert_eq!(
        before,
        tournament_match_count(&test.db, fixture.tournament.id).await,
        "rejected soft-deleted-round creation persisted a match"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn match_create_and_bracket_generation_reject_soft_deleted_phase() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let group_phase = fixtures.phase(fixture.tournament.id).await;
    let round = fixtures.round(group_phase.id).await;
    let knockout_phase = fixtures.knockout_phase(fixture.tournament.id, 0).await;
    soft_delete_phase(&test.db, group_phase.id).await;
    soft_delete_phase(&test.db, knockout_phase.id).await;
    let admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let token = admin_token(&admin);
    let before = tournament_match_count(&test.db, fixture.tournament.id).await;

    let create_uri = format!("/tournaments/{}/matches", fixture.tournament.id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &create_uri,
        Some(&token),
        Some(json!({"round_id": round.id})),
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "manual creation accepted a round below a soft-deleted phase: {body}"
    );

    let bracket_uri = format!("/tournaments/{}/brackets/generate", fixture.tournament.id);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &bracket_uri,
        Some(&token),
        Some(json!({
            "phase_id": knockout_phase.id,
            "rounds": [{"name": "Final", "sequence": 1, "match_count": 1, "points_to_win": 21}],
            "second_place_slots": 0,
            "include_third_place_match": false
        })),
    )
    .await;
    assert_eq!(
        StatusCode::NOT_FOUND,
        status,
        "bracket generation accepted a soft-deleted phase: {body}"
    );
    assert_eq!(
        before,
        tournament_match_count(&test.db, fixture.tournament.id).await,
        "rejected soft-deleted-phase operations persisted a match"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn bracket_generation_creates_pending_wired_shells_and_rejects_invalid_input() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let group_phase = fixtures.phase(fixture.tournament.id).await;
    let knockout_phase = fixtures.knockout_phase(fixture.tournament.id, 0).await;
    let admin = fixtures.admin_for_tournament(fixture.tournament.id).await;
    let token = admin_token(&admin);
    let bracket_uri = format!("/tournaments/{}/brackets/generate", fixture.tournament.id);

    for (label, body) in [
        (
            "group phase",
            json!({
                "phase_id": group_phase.id,
                "rounds": [{"name": "Final", "sequence": 2, "match_count": 1, "points_to_win": 21}],
                "second_place_slots": 0,
                "include_third_place_match": false
            }),
        ),
        (
            "negative second-place slots",
            json!({
                "phase_id": knockout_phase.id,
                "rounds": [{"name": "Final", "sequence": 2, "match_count": 1, "points_to_win": 21}],
                "second_place_slots": -1,
                "include_third_place_match": false
            }),
        ),
    ] {
        let before = tournament_match_count(&test.db, fixture.tournament.id).await;
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &bracket_uri,
            Some(&token),
            Some(body),
        )
        .await;
        assert_eq!(
            StatusCode::BAD_REQUEST,
            status,
            "bracket generation accepted {label}: {body}"
        );
        assert_eq!(
            before,
            tournament_match_count(&test.db, fixture.tournament.id).await
        );
    }

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &bracket_uri,
        Some(&token),
        Some(json!({
            "phase_id": knockout_phase.id,
            "rounds": [
                {"name": "Semifinal", "sequence": 1, "match_count": 2, "points_to_win": 21},
                {"name": "Final", "sequence": 2, "match_count": 1, "points_to_win": 21}
            ],
            "second_place_slots": 0,
            "include_third_place_match": false
        })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "valid bracket generation failed: {body}"
    );
    assert_eq!(Some(2), body["rounds_created"].as_i64());
    assert_eq!(Some(3), body["matches_created"].as_i64());

    let rounds = body["rounds"]
        .as_array()
        .expect("generated rounds must be an array");
    let final_round = rounds
        .iter()
        .find(|round| round["name"] == "Final")
        .expect("generated bracket missing final round");
    let semifinal_round = rounds
        .iter()
        .find(|round| round["name"] == "Semifinal")
        .expect("generated bracket missing semifinal round");
    let final_matches = final_round["matches"]
        .as_array()
        .expect("final matches must be an array");
    let semifinal_matches = semifinal_round["matches"]
        .as_array()
        .expect("semifinal matches must be an array");
    assert_eq!(1, final_matches.len());
    assert_eq!(2, semifinal_matches.len());

    let final_id = final_matches[0]["id"]
        .as_str()
        .expect("final match id must be a string");
    assert!(final_matches[0]["next_match_id"].is_null());
    assert!(final_matches[0]["next_match_slot"].is_null());
    for (index, semifinal) in semifinal_matches.iter().enumerate() {
        assert_eq!(
            Some(final_id),
            semifinal["next_match_id"].as_str(),
            "semifinal {index} is not wired into the final"
        );
    }
    let slots: Vec<&str> = semifinal_matches
        .iter()
        .filter_map(|semifinal| semifinal["next_match_slot"].as_str())
        .collect();
    assert!(slots.contains(&"pair_a"));
    assert!(slots.contains(&"pair_b"));

    let generated_matches = match_entity::Entity::find()
        .filter(match_entity::Column::TournamentId.eq(fixture.tournament.id))
        .all(&test.db)
        .await
        .expect("failed to load generated matches");
    assert_eq!(3, generated_matches.len());
    assert!(
        generated_matches
            .iter()
            .all(|match_| match_.status.as_str() == "pending"
                && match_.pair_a_id.is_none()
                && match_.pair_b_id.is_none()),
        "generated shells must start pending with empty pair slots: {generated_matches:?}"
    );

    test.cleanup().await;
}
