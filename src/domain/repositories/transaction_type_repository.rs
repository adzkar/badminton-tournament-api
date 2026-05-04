use crate::domain::models::transaction_type::TransactionType;
use crate::error::AppError;

#[async_trait::async_trait]
pub trait TransactionTypeRepository: Send + Sync {
    async fn list(
        &self,
        params: TransactionTypeListParams,
    ) -> Result<Vec<TransactionType>, AppError>;
    async fn find_by_id(&self, id: i16) -> Result<TransactionType, AppError>;
    async fn find_by_ids(&self, ids: Vec<i16>) -> Result<Vec<TransactionType>, AppError>;
}

#[derive(Clone)]
pub struct TransactionTypeListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
}
