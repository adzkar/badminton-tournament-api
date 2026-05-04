use async_trait::async_trait;
use chrono::Utc;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, Order,
    PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::transaction::Transaction;
use crate::domain::repositories::transaction_repository::{TransactionListParams, TransactionRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::transaction;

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
        }
    }
}

#[async_trait]
impl TransactionRepository for SeaTransactionRepository {
    async fn list(&self, params: TransactionListParams) -> Result<Vec<Transaction>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);
        let offset = (page - 1) * page_size;

        let mut query = transaction::Entity::find();

        // Apply tournament filter (required)
        query = query.filter(transaction::Column::TournamentId.eq(params.tournament_id));

        // Apply player filter (optional)
        if let Some(player_id) = params.player_id {
            query = query.filter(transaction::Column::PlayerId.eq(player_id));
        }

        // Apply transaction type filter (optional)
        if let Some(transaction_type) = params.transaction_type {
            query = query.filter(transaction::Column::TransactionType.eq(transaction_type));
        }

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(transaction::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive on notes)
        if let Some(search) = &params.search {
            query = query.filter(Expr::cust(format!(
                "notes ILIKE '%{}%'",
                search.replace("'", "''")
            )));
        }

        let results = query
            .order_by(transaction::Column::TransactedAt, Order::Asc)
            .order_by(transaction::Column::CreatedAt, Order::Asc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(offset)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn count(
        &self,
        tournament_id: Uuid,
        search: Option<&str>,
        player_id: Option<Uuid>,
        transaction_type: Option<i32>,
    ) -> Result<u64, AppError> {
        let mut query = transaction::Entity::find();

        // Apply tournament filter (required)
        query = query.filter(transaction::Column::TournamentId.eq(tournament_id));

        // Apply player filter (optional)
        if let Some(player_id) = player_id {
            query = query.filter(transaction::Column::PlayerId.eq(player_id));
        }

        // Apply transaction type filter (optional)
        if let Some(transaction_type) = transaction_type {
            query = query.filter(transaction::Column::TransactionType.eq(transaction_type));
        }

        // Apply soft delete filter (consistent with list default behavior)
        query = query.filter(transaction::Column::DeletedAt.is_null());

        // Apply search filter (case-insensitive on notes)
        if let Some(search) = search {
            query = query.filter(Expr::cust(format!(
                "notes ILIKE '%{}%'",
                search.replace("'", "''")
            )));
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

    async fn create(
        &self,
        tournament_id: Uuid,
        player_id: Uuid,
        transaction_type: i32,
        payment_method: String,
        amount: i32,
        notes: Option<String>,
        transacted_at: chrono::NaiveDate,
        created_by: Uuid,
    ) -> Result<Transaction, AppError> {
        if payment_method.trim().is_empty() {
            return Err(AppError::TransactionEmptyRequiredField("payment_method"));
        }

        if amount == 0 {
            return Err(AppError::TransactionAmountZero);
        }

        let new_transaction = transaction::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            player_id: Set(player_id),
            transaction_type: Set(transaction_type),
            payment_method: Set(payment_method),
            amount: Set(amount),
            notes: Set(notes),
            transacted_at: Set(transacted_at),
            created_by: Set(created_by),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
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
        player_id: Option<Uuid>,
        transaction_type: Option<i32>,
        payment_method: Option<String>,
        amount: Option<i32>,
        notes: Option<String>,
        transacted_at: Option<chrono::NaiveDate>,
    ) -> Result<Transaction, AppError> {
        // Find the transaction first to check if it exists and is not deleted
        let transaction_model = transaction::Entity::find_by_id(id)
            .filter(transaction::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TransactionNotFound(id))?;

        let mut transaction_active: transaction::ActiveModel = transaction_model.into_active_model();

        if let Some(player_id) = player_id {
            transaction_active.player_id = Set(player_id);
        }
        if let Some(transaction_type) = transaction_type {
            transaction_active.transaction_type = Set(transaction_type);
        }
        if let Some(payment_method) = payment_method {
            if payment_method.trim().is_empty() {
                return Err(AppError::TransactionEmptyRequiredField("payment_method"));
            }
            transaction_active.payment_method = Set(payment_method);
        }
        if let Some(amount) = amount {
            if amount == 0 {
                return Err(AppError::TransactionAmountZero);
            }
            transaction_active.amount = Set(amount);
        }
        if let Some(notes) = notes {
            transaction_active.notes = Set(Some(notes));
        }
        if let Some(transacted_at) = transacted_at {
            transaction_active.transacted_at = Set(transacted_at);
        }
        transaction_active.updated_at = Set(Utc::now().into());

        let result = transaction_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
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

        let mut transaction_active: transaction::ActiveModel = transaction_model.into_active_model();
        transaction_active.deleted_at = Set(Some(Utc::now().into()));
        transaction_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }
}
