use crate::domain::models::transaction::Transaction;
use crate::error::AppError;
use async_trait::async_trait;
use chrono::NaiveDate;
use uuid::Uuid;

#[derive(Clone)]
pub struct TransactionListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub tournament_id: Uuid,
    pub player_id: Option<Uuid>,
    pub transaction_type: Option<i32>,
}

#[async_trait]
pub trait TransactionRepository: Send + Sync {
    async fn list(&self, params: TransactionListParams) -> Result<Vec<Transaction>, AppError>;
    async fn count(
        &self,
        tournament_id: Uuid,
        search: Option<&str>,
        player_id: Option<Uuid>,
        transaction_type: Option<i32>,
    ) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Transaction, AppError>;
    async fn create(
        &self,
        tournament_id: Uuid,
        player_id: Uuid,
        transaction_type: i32,
        payment_method: String,
        amount: i32,
        notes: Option<String>,
        transacted_at: NaiveDate,
        created_by: Uuid,
    ) -> Result<Transaction, AppError>;
    async fn update(
        &self,
        id: Uuid,
        player_id: Option<Uuid>,
        transaction_type: Option<i32>,
        payment_method: Option<String>,
        amount: Option<i32>,
        notes: Option<String>,
        transacted_at: Option<NaiveDate>,
    ) -> Result<Transaction, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
}
