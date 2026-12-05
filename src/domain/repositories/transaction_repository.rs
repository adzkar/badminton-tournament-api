use crate::domain::models::transaction::Transaction;
use crate::error::AppError;
use async_trait::async_trait;
use chrono::NaiveDate;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Clone)]
pub struct TransactionListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub tournament_id: Uuid,
    pub player_id: Option<Uuid>,
    pub community_id: Option<Uuid>,
    pub transaction_type: Option<i32>,
}

#[derive(Clone)]
pub struct TransactionCreateParams {
    pub tournament_id: Uuid,
    pub player_id: Uuid,
    pub transaction_type: i16,
    pub payment_method: String,
    pub amount: i32,
    pub notes: Option<String>,
    pub transacted_at: NaiveDate,
    pub created_by: Uuid,
}

#[derive(Clone)]
pub struct TransactionUpdateParams {
    pub player_id: Option<Uuid>,
    pub transaction_type: Option<i16>,
    pub payment_method: Option<String>,
    pub amount: Option<i32>,
    pub notes: Option<String>,
    pub transacted_at: Option<NaiveDate>,
}

#[async_trait]
pub trait TransactionRepository: Send + Sync {
    async fn list(&self, params: TransactionListParams) -> Result<Vec<Transaction>, AppError>;
    async fn count(
        &self,
        tournament_id: Uuid,
        search: Option<&str>,
        player_id: Option<Uuid>,
        community_id: Option<Uuid>,
        transaction_type: Option<i32>,
        include_deleted: bool,
    ) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Transaction, AppError>;
    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Transaction, AppError>;
    async fn create(&self, params: TransactionCreateParams) -> Result<Transaction, AppError>;
    async fn update(
        &self,
        id: Uuid,
        params: TransactionUpdateParams,
    ) -> Result<Transaction, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<Transaction, AppError>;
    async fn list_by_player_ids(
        &self,
        player_ids: &[Uuid],
        tournament_id: Uuid,
    ) -> Result<Vec<Transaction>, AppError>;
    /// Sum positive transaction amounts for a batch of players, grouped by player and transaction type.
    async fn sum_positive_amounts_by_player_and_type(
        &self,
        player_ids: &[Uuid],
        tournament_id: Uuid,
    ) -> Result<HashMap<Uuid, HashMap<i16, i64>>, AppError>;
    async fn find_running_balance(&self, id: Uuid, tournament_id: Uuid) -> Result<i64, AppError>;
    async fn find_running_balances_for_ids(
        &self,
        ids: &[Uuid],
        tournament_id: Uuid,
    ) -> Result<HashMap<Uuid, i64>, AppError>;
}
