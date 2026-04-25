use crate::domain::models::tournament::Tournament;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct TournamentListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

#[async_trait]
pub trait TournamentRepository: Send + Sync {
    async fn list(&self, params: TournamentListParams) -> Result<Vec<Tournament>, AppError>;
    async fn count(&self, search: Option<&str>) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Tournament, AppError>;
    async fn create(
        &self,
        name: String,
        started_at: Option<chrono::NaiveDate>,
        ended_at: Option<chrono::NaiveDate>,
        registration_fee: i32,
        shuttle_deposit: i32,
        shuttle_price: i32,
        status: String,
        created_by: Option<Uuid>,
    ) -> Result<Tournament, AppError>;
    async fn update(
        &self,
        id: Uuid,
        name: Option<String>,
        started_at: Option<Option<chrono::NaiveDate>>,
        ended_at: Option<Option<chrono::NaiveDate>>,
        registration_fee: Option<i32>,
        shuttle_deposit: Option<i32>,
        shuttle_price: Option<i32>,
        status: Option<String>,
    ) -> Result<Tournament, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<Tournament, AppError>;
}
