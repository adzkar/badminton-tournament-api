mod common;

use axum::http::{Method, StatusCode};
use badminton_tournament_api::infrastructure::database::entities::transaction;
use chrono::{Duration, NaiveDate, Utc};
use common::auth::{bearer_token, call_app};
use common::builders::FixtureBuilder;
use common::test_db::TestDb;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, IntoActiveModel,
    PaginatorTrait, QueryFilter, Set, Statement,
};
use serde_json::json;
use uuid::Uuid;

async fn insert_transaction_row(
    test: &TestDb,
    tournament_id: Uuid,
    player_id: Uuid,
    created_by: Uuid,
    transaction_type: i16,
    payment_method: &str,
    amount: i32,
) -> Result<transaction::Model, sea_orm::DbErr> {
    transaction::ActiveModel {
        id: Set(Uuid::new_v4()),
        tournament_id: Set(tournament_id),
        player_id: Set(player_id),
        transaction_type: Set(transaction_type),
        payment_method: Set(payment_method.to_string()),
        amount: Set(amount),
        notes: Set(None),
        transacted_at: Set(NaiveDate::from_ymd_opt(2026, 1, 2).expect("valid date")),
        created_by: Set(created_by),
        created_at: Set(Utc::now().into()),
        updated_at: Set(Utc::now().into()),
        deleted_at: Set(None),
        prize_rank_id: Set(None),
    }
    .insert(&test.db)
    .await
}

async fn transaction_count(test: &TestDb, tournament_id: Uuid) -> u64 {
    transaction::Entity::find()
        .filter(transaction::Column::TournamentId.eq(tournament_id))
        .count(&test.db)
        .await
        .expect("failed to count transactions")
}

#[tokio::test]
async fn migration_enforces_transaction_reference_shape_and_baseline_checks() {
    let test = TestDb::new().await;

    let column = test
        .db
        .query_one(Statement::from_string(
            DbBackend::Postgres,
            "SELECT data_type, udt_name FROM information_schema.columns \
             WHERE table_schema = current_schema() \
               AND table_name = 'transaction' \
               AND column_name = 'transaction_type'",
        ))
        .await
        .expect("failed to inspect transaction_type column")
        .expect("transaction_type column missing");
    let data_type: String = column
        .try_get("", "data_type")
        .expect("failed to decode data type");
    assert_eq!("smallint", data_type);

    let rows = test
        .db
        .query_all(Statement::from_string(
            DbBackend::Postgres,
            "SELECT con.conname \
             FROM pg_constraint con \
             JOIN pg_class cls ON cls.oid = con.conrelid \
             JOIN pg_namespace nsp ON nsp.oid = cls.relnamespace \
             WHERE nsp.nspname = current_schema() AND cls.relname = 'transaction'",
        ))
        .await
        .expect("failed to inspect transaction constraints");
    let constraint_names: Vec<String> = rows
        .iter()
        .map(|row| {
            row.try_get("", "conname")
                .expect("failed to decode constraint")
        })
        .collect();

    for expected in [
        "fk_transaction_transaction_type",
        "ck_transaction_payment_method",
        "ck_transaction_amount_nonzero",
        "ck_transaction_type_sign",
    ] {
        assert!(
            constraint_names.iter().any(|name| name == expected),
            "missing constraint {expected}; found {constraint_names:?}"
        );
    }

    for (index_name, column_list) in [
        (
            "idx_transaction_live_tournament_date",
            "(tournament_id, transacted_at, created_at, id)",
        ),
        (
            "idx_transaction_live_player_date",
            "(tournament_id, player_id, transacted_at, created_at, id)",
        ),
        (
            "idx_transaction_live_type_date",
            "(tournament_id, transaction_type, transacted_at, created_at, id)",
        ),
    ] {
        let row = test
            .db
            .query_one(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT indexdef FROM pg_indexes \
                 WHERE schemaname = current_schema() \
                   AND tablename = 'transaction' \
                   AND indexname = $1",
                vec![index_name.into()],
            ))
            .await
            .expect("failed to inspect transaction index")
            .unwrap_or_else(|| panic!("missing index {index_name}"));
        let index_definition: String = row
            .try_get("", "indexdef")
            .expect("failed to decode index definition");
        assert!(
            index_definition.contains(column_list),
            "index {index_name} does not include deterministic id ordering: {index_definition}"
        );
        assert!(
            index_definition.contains("WHERE (deleted_at IS NULL)"),
            "index {index_name} lost its live-row partial filter: {index_definition}"
        );
    }

    test.cleanup().await;
}

#[tokio::test]
async fn database_rejects_invalid_transaction_rows_and_accepts_valid_signed_rows() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let shuttle_deposit_type = fixtures.transaction_type_id("shuttle_deposit").await;
    let refund_type = fixtures.transaction_type_id("refund").await;
    let prize_payout_type = fixtures.transaction_type_id("prize_payout").await;
    let other_type = fixtures.transaction_type_id("other").await;

    for (transaction_type, payment_method, amount, label) in [
        (99, "cash", 100, "invalid transaction type"),
        (registration_type, "cash", 0, "zero amount"),
        (registration_type, "card", 100, "invalid payment method"),
        (registration_type, "cash", -100, "wrong sign"),
    ] {
        let result = insert_transaction_row(
            &test,
            fixture.tournament.id,
            fixture.player1.id,
            superadmin.id,
            transaction_type,
            payment_method,
            amount,
        )
        .await;
        assert!(result.is_err(), "database accepted {label}");
    }

    for (transaction_type, amount, label) in [
        (registration_type, 100, "positive registration fee"),
        (shuttle_deposit_type, 100, "positive shuttle deposit"),
        (refund_type, -100, "negative refund"),
        (prize_payout_type, -100, "negative prize payout"),
        (other_type, 100, "positive legacy other"),
        (other_type, -100, "negative legacy other"),
    ] {
        insert_transaction_row(
            &test,
            fixture.tournament.id,
            fixture.player1.id,
            superadmin.id,
            transaction_type,
            "cash",
            amount,
        )
        .await
        .unwrap_or_else(|error| panic!("database rejected {label}: {error}"));
    }

    test.cleanup().await;
}

#[tokio::test]
async fn application_rejects_invalid_type_zero_amount_and_type_sign_conflicts() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let uri = format!("/tournaments/{}/transactions", fixture.tournament.id);

    for (transaction_type, amount, label) in [
        (99, 100, "invalid transaction type"),
        (registration_type, 0, "zero amount"),
        (registration_type, -100, "wrong sign"),
    ] {
        let before = transaction_count(&test, fixture.tournament.id).await;
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &uri,
            Some(&token),
            Some(json!({
                "player_id": fixture.player1.id,
                "transaction_type": transaction_type,
                "payment_method": "cash",
                "amount": amount,
                "transacted_at": "2026-01-02"
            })),
        )
        .await;
        assert_eq!(StatusCode::BAD_REQUEST, status, "{label}: {body}");
        assert_eq!(
            before,
            transaction_count(&test, fixture.tournament.id).await,
            "{label} mutated the ledger"
        );
    }

    test.cleanup().await;
}

#[tokio::test]
async fn out_of_range_transaction_types_keep_the_documented_wire_contract() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let existing = fixtures
        .transaction(
            fixture.tournament.id,
            fixture.player1.id,
            registration_type,
            superadmin.id,
        )
        .await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let collection_uri = format!("/tournaments/{}/transactions", fixture.tournament.id);

    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &collection_uri,
        Some(&token),
        Some(json!({
            "player_id": fixture.player1.id,
            "transaction_type": 99999,
            "payment_method": "cash",
            "amount": 100,
            "transacted_at": "2026-01-02"
        })),
    )
    .await;
    assert_eq!(StatusCode::BAD_REQUEST, status, "{body}");
    assert_eq!(
        "Invalid transaction type: 99999",
        body["message"]
            .as_str()
            .expect("message should be a string")
    );

    let update_uri = format!("{collection_uri}/{}", existing.id);
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &update_uri,
        Some(&token),
        Some(json!({ "transaction_type": 99999 })),
    )
    .await;
    assert_eq!(StatusCode::BAD_REQUEST, status, "{body}");
    assert_eq!(
        "Invalid transaction type: 99999",
        body["message"]
            .as_str()
            .expect("message should be a string")
    );

    let (status, body) = call_app(
        &test.app,
        Method::GET,
        &format!("{collection_uri}?transaction_type=99999"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(StatusCode::OK, status, "{body}");
    assert_eq!(0, body["data"]["total"].as_i64().expect("numeric total"));
    assert!(body["data"]["items"]
        .as_array()
        .expect("items array")
        .is_empty());

    test.cleanup().await;
}

#[tokio::test]
async fn application_validates_the_final_type_and_amount_pair_on_update() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let refund_type = fixtures.transaction_type_id("refund").await;
    let existing = fixtures
        .transaction(
            fixture.tournament.id,
            fixture.player1.id,
            registration_type,
            superadmin.id,
        )
        .await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let uri = format!(
        "/tournaments/{}/transactions/{}",
        fixture.tournament.id, existing.id
    );

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &uri,
        Some(&token),
        Some(json!({ "transaction_type": refund_type })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "changing a positive registration fee to refund without changing its sign must fail: {body}"
    );

    let persisted = transaction::Entity::find_by_id(existing.id)
        .one(&test.db)
        .await
        .expect("failed to reload transaction")
        .expect("transaction missing");
    assert_eq!(registration_type, persisted.transaction_type);
    assert_eq!(existing.amount, persisted.amount);

    test.cleanup().await;
}

#[tokio::test]
async fn application_validates_transaction_dates_on_create() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let uri = format!("/tournaments/{}/transactions", fixture.tournament.id);

    for (day_offset, label) in [
        (-30, "past date"),
        (0, "current date"),
        (1, "next calendar day"),
    ] {
        let transacted_at = Utc::now().date_naive() + Duration::days(day_offset);
        let before = transaction_count(&test, fixture.tournament.id).await;
        let (status, body) = call_app(
            &test.app,
            Method::POST,
            &uri,
            Some(&token),
            Some(json!({
                "player_id": fixture.player1.id,
                "transaction_type": registration_type,
                "payment_method": "cash",
                "amount": 100,
                "transacted_at": transacted_at.to_string()
            })),
        )
        .await;
        assert_eq!(StatusCode::OK, status, "{label} was rejected: {body}");
        assert_eq!(
            before + 1,
            transaction_count(&test, fixture.tournament.id).await,
            "{label} did not create exactly one transaction"
        );
    }

    let before = transaction_count(&test, fixture.tournament.id).await;
    let invalid_date = Utc::now().date_naive() + Duration::days(30);
    let (status, body) = call_app(
        &test.app,
        Method::POST,
        &uri,
        Some(&token),
        Some(json!({
            "player_id": fixture.player1.id,
            "transaction_type": registration_type,
            "payment_method": "cash",
            "amount": 100,
            "transacted_at": invalid_date.to_string()
        })),
    )
    .await;
    assert_eq!(StatusCode::BAD_REQUEST, status, "{body}");
    assert_eq!(
        "Transaction date cannot be more than one calendar day in the future",
        body["message"]
            .as_str()
            .expect("message should be a string")
    );
    assert_eq!(
        before,
        transaction_count(&test, fixture.tournament.id).await,
        "invalid create mutated the ledger"
    );

    test.cleanup().await;
}

#[tokio::test]
async fn application_validates_effective_transaction_dates_on_update() {
    let test = TestDb::new().await;
    let mut fixtures = FixtureBuilder::new(&test.db);
    let superadmin = fixtures.superadmin().await;
    let fixture = fixtures.tournament_with_pair(Some(superadmin.id)).await;
    let registration_type = fixtures.transaction_type_id("registration_fee").await;
    let existing = fixtures
        .transaction(
            fixture.tournament.id,
            fixture.player1.id,
            registration_type,
            superadmin.id,
        )
        .await;
    let token = bearer_token(superadmin.id, &superadmin.email, &["superadmin"]);
    let uri = format!(
        "/tournaments/{}/transactions/{}",
        fixture.tournament.id, existing.id
    );
    let mut last_valid_date = None;

    for day_offset in [0, 1] {
        let transacted_at = Utc::now().date_naive() + Duration::days(day_offset);
        let (status, body) = call_app(
            &test.app,
            Method::PUT,
            &uri,
            Some(&token),
            Some(json!({ "transacted_at": transacted_at.to_string() })),
        )
        .await;
        assert_eq!(
            StatusCode::OK,
            status,
            "valid update to {transacted_at} was rejected: {body}"
        );

        let persisted = transaction::Entity::find_by_id(existing.id)
            .one(&test.db)
            .await
            .expect("failed to reload transaction")
            .expect("transaction missing");
        assert_eq!(transacted_at, persisted.transacted_at);
        last_valid_date = Some(transacted_at);
    }

    let last_valid_date = last_valid_date.expect("valid update loop should run");
    let invalid_date = Utc::now().date_naive() + Duration::days(30);
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &uri,
        Some(&token),
        Some(json!({ "transacted_at": invalid_date.to_string() })),
    )
    .await;
    assert_eq!(StatusCode::BAD_REQUEST, status, "{body}");
    assert_eq!(
        "Transaction date cannot be more than one calendar day in the future",
        body["message"]
            .as_str()
            .expect("message should be a string")
    );

    let persisted = transaction::Entity::find_by_id(existing.id)
        .one(&test.db)
        .await
        .expect("failed to reload transaction")
        .expect("transaction missing");
    assert_eq!(last_valid_date, persisted.transacted_at);

    let mut legacy_row = persisted.into_active_model();
    legacy_row.transacted_at = Set(invalid_date);
    legacy_row
        .update(&test.db)
        .await
        .expect("failed to seed legacy far-future transaction date");

    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &uri,
        Some(&token),
        Some(json!({ "notes": "legacy row correction" })),
    )
    .await;
    assert_eq!(
        StatusCode::BAD_REQUEST,
        status,
        "partial update that preserves an invalid effective date must fail: {body}"
    );
    assert_eq!(
        "Transaction date cannot be more than one calendar day in the future",
        body["message"]
            .as_str()
            .expect("message should be a string")
    );

    let persisted = transaction::Entity::find_by_id(existing.id)
        .one(&test.db)
        .await
        .expect("failed to reload transaction")
        .expect("transaction missing");
    assert_eq!(invalid_date, persisted.transacted_at);
    assert!(persisted.notes.is_none());

    let correction_date = Utc::now().date_naive();
    let (status, body) = call_app(
        &test.app,
        Method::PUT,
        &uri,
        Some(&token),
        Some(json!({
            "notes": "legacy row correction",
            "transacted_at": correction_date.to_string()
        })),
    )
    .await;
    assert_eq!(
        StatusCode::OK,
        status,
        "correcting the effective date must allow the same partial update: {body}"
    );

    let persisted = transaction::Entity::find_by_id(existing.id)
        .one(&test.db)
        .await
        .expect("failed to reload transaction")
        .expect("transaction missing");
    assert_eq!(correction_date, persisted.transacted_at);
    assert_eq!(Some("legacy row correction"), persisted.notes.as_deref());

    test.cleanup().await;
}
