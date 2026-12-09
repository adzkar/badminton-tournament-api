use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait,
    FromQueryResult, IntoActiveModel, Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
    Set, Statement,
};
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::transaction::{transaction_amount_sign_valid, Transaction};
use crate::domain::pagination;
use crate::domain::repositories::transaction_repository::{
    TransactionCreateParams, TransactionListParams, TransactionRepository, TransactionUpdateParams,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::{players, transaction};
use crate::infrastructure::database::search_filters::ilike_contains;

#[derive(Debug, FromQueryResult)]
struct RunningBalanceRow {
    id: Uuid,
    running_balance: i64,
}

#[derive(Debug, FromQueryResult)]
struct PlayerTypeAmountRow {
    player_id: Uuid,
    transaction_type: i16,
    total_amount: i64,
}

fn uuid_array_value(ids: &[Uuid]) -> sea_orm::Value {
    let id_array: Vec<sea_orm::Value> = ids.iter().map(|id| (*id).into()).collect();
    sea_orm::Value::Array(
        sea_orm::sea_query::ArrayType::Uuid,
        Some(Box::new(id_array)),
    )
}

/// Positive live ledger totals per player and transaction type. Shared by
/// billing reads and the in-transaction prize payout (ADR-0014).
pub(crate) async fn sum_positive_amounts_by_player_and_type(
    connection: &impl ConnectionTrait,
    player_ids: &[Uuid],
    tournament_id: Uuid,
) -> Result<HashMap<Uuid, HashMap<i16, i64>>, AppError> {
    if player_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let sql = "
        SELECT player_id, transaction_type, SUM(amount)::BIGINT AS total_amount
        FROM transaction
        WHERE tournament_id = $1
          AND player_id = ANY($2)
          AND deleted_at IS NULL
          AND amount > 0
        GROUP BY player_id, transaction_type
    ";
    let stmt = Statement::from_sql_and_values(
        sea_orm::DatabaseBackend::Postgres,
        sql,
        vec![tournament_id.into(), uuid_array_value(player_ids)],
    );
    let rows = PlayerTypeAmountRow::find_by_statement(stmt)
        .all(connection)
        .await
        .map_err(AppError::from_db_err)?;

    let mut totals: HashMap<Uuid, HashMap<i16, i64>> = HashMap::new();
    for row in rows {
        totals
            .entry(row.player_id)
            .or_default()
            .insert(row.transaction_type, row.total_amount);
    }
    Ok(totals)
}

pub struct SeaTransactionRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaTransactionRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn to_domain(model: transaction::Model) -> Transaction {
        Transaction {
            id: model.id,
            tournament_id: model.tournament_id,
            player_id: model.player_id,
            transaction_type: model.transaction_type,
            payment_method: model.payment_method,
            amount: model.amount,
            notes: model.notes,
            transacted_at: model.transacted_at,
            created_by: model.created_by,
            created_at: model.created_at.to_utc(),
            updated_at: model.updated_at.to_utc(),
            deleted_at: model.deleted_at.map(|dt| dt.to_utc()),
            prize_rank_id: model.prize_rank_id,
        }
    }
}

#[async_trait]
impl TransactionRepository for SeaTransactionRepository {
    async fn list(&self, params: TransactionListParams) -> Result<Vec<Transaction>, AppError> {
        let (page, page_size) = pagination::normalize(params.page, params.page_size);

        let mut query = transaction::Entity::find();

        // Apply tournament filter (required)
        query = query.filter(transaction::Column::TournamentId.eq(params.tournament_id));

        // Apply player filter (optional)
        if let Some(player_id) = params.player_id {
            query = query.filter(transaction::Column::PlayerId.eq(player_id));
        }

        // Apply community filter (optional) - need to join with players
        if let Some(community_id) = params.community_id {
            let player_ids = crate::infrastructure::database::entities::players::Entity::find()
                .filter(
                    crate::infrastructure::database::entities::players::Column::CommunityId
                        .eq(community_id),
                )
                .select_only()
                .column(crate::infrastructure::database::entities::players::Column::Id)
                .into_tuple::<Uuid>()
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            if !player_ids.is_empty() {
                query = query.filter(transaction::Column::PlayerId.is_in(player_ids));
            } else {
                // If no players in this community, return empty result
                return Ok(vec![]);
            }
        }

        // Apply transaction type filter (optional)
        if let Some(transaction_type) = params.transaction_type {
            query = query.filter(transaction::Column::TransactionType.eq(transaction_type));
        }

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(transaction::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive on notes OR player name)
        if let Some(search) = &params.search {
            // Find player IDs matching the search name within this tournament
            let matching_player_ids: Vec<Uuid> = players::Entity::find()
                .filter(ilike_contains(
                    (players::Entity, players::Column::Name),
                    search,
                ))
                .filter(players::Column::TournamentId.eq(params.tournament_id))
                .select_only()
                .column(players::Column::Id)
                .into_tuple::<Uuid>()
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            let notes_match =
                ilike_contains((transaction::Entity, transaction::Column::Notes), search);
            if !matching_player_ids.is_empty() {
                query = query.filter(
                    Condition::any()
                        .add(transaction::Column::PlayerId.is_in(matching_player_ids))
                        .add(notes_match),
                );
            } else {
                query = query.filter(notes_match);
            }
        }

        let results = query
            .order_by(transaction::Column::TransactedAt, Order::Asc)
            .order_by(transaction::Column::CreatedAt, Order::Asc)
            .order_by(transaction::Column::Id, Order::Asc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn count(
        &self,
        tournament_id: Uuid,
        search: Option<&str>,
        player_id: Option<Uuid>,
        community_id: Option<Uuid>,
        transaction_type: Option<i32>,
        include_deleted: bool,
    ) -> Result<u64, AppError> {
        let mut query = transaction::Entity::find();

        // Apply tournament filter (required)
        query = query.filter(transaction::Column::TournamentId.eq(tournament_id));

        // Apply player filter (optional)
        if let Some(player_id) = player_id {
            query = query.filter(transaction::Column::PlayerId.eq(player_id));
        }

        // Apply community filter (optional) - need to join with players
        if let Some(community_id) = community_id {
            let player_ids = crate::infrastructure::database::entities::players::Entity::find()
                .filter(
                    crate::infrastructure::database::entities::players::Column::CommunityId
                        .eq(community_id),
                )
                .select_only()
                .column(crate::infrastructure::database::entities::players::Column::Id)
                .into_tuple::<Uuid>()
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            if !player_ids.is_empty() {
                query = query.filter(transaction::Column::PlayerId.is_in(player_ids));
            } else {
                // If no players in this community, return 0 count
                return Ok(0);
            }
        }

        // Apply transaction type filter (optional)
        if let Some(transaction_type) = transaction_type {
            query = query.filter(transaction::Column::TransactionType.eq(transaction_type));
        }

        // Apply soft delete filter consistently with list behavior
        if !include_deleted {
            query = query.filter(transaction::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive on notes OR player name)
        if let Some(search) = search {
            // Find player IDs matching the search name within this tournament
            let matching_player_ids: Vec<Uuid> = players::Entity::find()
                .filter(ilike_contains(
                    (players::Entity, players::Column::Name),
                    search,
                ))
                .filter(players::Column::TournamentId.eq(tournament_id))
                .select_only()
                .column(players::Column::Id)
                .into_tuple::<Uuid>()
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            let notes_match =
                ilike_contains((transaction::Entity, transaction::Column::Notes), search);
            if !matching_player_ids.is_empty() {
                query = query.filter(
                    Condition::any()
                        .add(transaction::Column::PlayerId.is_in(matching_player_ids))
                        .add(notes_match),
                );
            } else {
                query = query.filter(notes_match);
            }
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Transaction, AppError> {
        let result = transaction::Entity::find_by_id(id)
            .filter(transaction::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::TransactionNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Transaction, AppError> {
        let result = transaction::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::TransactionNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn create(&self, params: TransactionCreateParams) -> Result<Transaction, AppError> {
        if params.payment_method.trim().is_empty() {
            return Err(AppError::TransactionEmptyRequiredField("payment_method"));
        }

        if params.amount == 0 {
            return Err(AppError::TransactionAmountZero);
        }
        if !transaction_amount_sign_valid(params.transaction_type, params.amount) {
            return Err(AppError::TransactionInvalidAmountForType {
                transaction_type: params.transaction_type,
                amount: params.amount,
            });
        }

        let new_transaction = transaction::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(params.tournament_id),
            player_id: Set(params.player_id),
            transaction_type: Set(params.transaction_type),
            payment_method: Set(params.payment_method),
            amount: Set(params.amount),
            notes: Set(params.notes),
            transacted_at: Set(params.transacted_at),
            created_by: Set(params.created_by),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
            prize_rank_id: Set(None),
        };

        let result = new_transaction
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn update(
        &self,
        id: Uuid,
        params: TransactionUpdateParams,
    ) -> Result<Transaction, AppError> {
        // Find the transaction first to check if it exists and is not deleted
        let transaction_model = transaction::Entity::find_by_id(id)
            .filter(transaction::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TransactionNotFound(id))?;

        let effective_transaction_type = params
            .transaction_type
            .unwrap_or(transaction_model.transaction_type);
        let effective_amount = params.amount.unwrap_or(transaction_model.amount);
        if effective_amount == 0 {
            return Err(AppError::TransactionAmountZero);
        }
        if !transaction_amount_sign_valid(effective_transaction_type, effective_amount) {
            return Err(AppError::TransactionInvalidAmountForType {
                transaction_type: effective_transaction_type,
                amount: effective_amount,
            });
        }

        let mut transaction_active: transaction::ActiveModel =
            transaction_model.into_active_model();

        if let Some(player_id) = params.player_id {
            transaction_active.player_id = Set(player_id);
        }
        if let Some(transaction_type) = params.transaction_type {
            transaction_active.transaction_type = Set(transaction_type);
        }
        if let Some(payment_method) = params.payment_method {
            if payment_method.trim().is_empty() {
                return Err(AppError::TransactionEmptyRequiredField("payment_method"));
            }
            transaction_active.payment_method = Set(payment_method);
        }
        if let Some(amount) = params.amount {
            if amount == 0 {
                return Err(AppError::TransactionAmountZero);
            }
            transaction_active.amount = Set(amount);
        }
        if let Some(notes) = params.notes {
            transaction_active.notes = Set(Some(notes));
        }
        if let Some(transacted_at) = params.transacted_at {
            transaction_active.transacted_at = Set(transacted_at);
        }
        transaction_active.updated_at = Set(Utc::now().into());

        let result = transaction_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn find_running_balance(&self, id: Uuid, tournament_id: Uuid) -> Result<i64, AppError> {
        let sql = "
            SELECT id, running_balance FROM (
                SELECT
                    id,
                    SUM(amount) OVER (
                        PARTITION BY tournament_id
                        ORDER BY transacted_at ASC, created_at ASC, id ASC
                        ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW
                    )::BIGINT AS running_balance
                FROM transaction
                WHERE tournament_id = $1
                  AND deleted_at IS NULL
            ) sub
            WHERE id = $2
        ";

        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            sql,
            vec![tournament_id.into(), id.into()],
        );

        let row = RunningBalanceRow::find_by_statement(stmt)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TransactionNotFound(id))?;

        Ok(row.running_balance)
    }

    async fn find_running_balances_for_ids(
        &self,
        ids: &[Uuid],
        tournament_id: Uuid,
    ) -> Result<HashMap<Uuid, i64>, AppError> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }

        let sql = "
            SELECT id, running_balance FROM (
                SELECT
                    id,
                    SUM(amount) OVER (
                        PARTITION BY tournament_id
                        ORDER BY transacted_at ASC, created_at ASC, id ASC
                        ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW
                    )::BIGINT AS running_balance
                FROM transaction
                WHERE tournament_id = $1
                  AND deleted_at IS NULL
            ) sub
            WHERE id = ANY($2)
        ";

        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            sql,
            vec![tournament_id.into(), uuid_array_value(ids)],
        );

        let rows = RunningBalanceRow::find_by_statement(stmt)
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(rows
            .into_iter()
            .map(|r| (r.id, r.running_balance))
            .collect())
    }

    async fn list_by_player_ids(
        &self,
        player_ids: &[Uuid],
        tournament_id: Uuid,
    ) -> Result<Vec<Transaction>, AppError> {
        if player_ids.is_empty() {
            return Ok(vec![]);
        }

        let results = transaction::Entity::find()
            .filter(transaction::Column::TournamentId.eq(tournament_id))
            .filter(transaction::Column::PlayerId.is_in(player_ids.to_vec()))
            .filter(transaction::Column::DeletedAt.is_null())
            .order_by(transaction::Column::TransactedAt, Order::Asc)
            .order_by(transaction::Column::CreatedAt, Order::Asc)
            .order_by(transaction::Column::Id, Order::Asc)
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn sum_positive_amounts_by_player_and_type(
        &self,
        player_ids: &[Uuid],
        tournament_id: Uuid,
    ) -> Result<HashMap<Uuid, HashMap<i16, i64>>, AppError> {
        sum_positive_amounts_by_player_and_type(self.db.as_ref(), player_ids, tournament_id).await
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        // Check if transaction exists and is not already deleted
        let transaction_model = transaction::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TransactionNotFound(id))?;

        if transaction_model.deleted_at.is_some() {
            return Err(AppError::TransactionAlreadyDeleted(id));
        }

        let mut transaction_active: transaction::ActiveModel =
            transaction_model.into_active_model();
        transaction_active.deleted_at = Set(Some(Utc::now().into()));
        transaction_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<Transaction, AppError> {
        let transaction_model = transaction::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TransactionNotFound(id))?;

        if transaction_model.deleted_at.is_none() {
            return Err(AppError::TransactionNotDeleted(id));
        }

        let mut transaction_active: transaction::ActiveModel =
            transaction_model.into_active_model();
        transaction_active.deleted_at = Set(None);
        transaction_active.updated_at = Set(Utc::now().into());
        let result = transaction_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }
}
