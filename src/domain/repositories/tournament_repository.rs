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

#[derive(Clone)]
pub struct TournamentCreateParams {
    pub name: String,
    pub started_at: Option<chrono::NaiveDate>,
    pub ended_at: Option<chrono::NaiveDate>,
    pub registration_fee: i32,
    pub shuttle_deposit: i32,
    pub shuttle_price: i32,
    pub status: String,
    pub created_by: Option<Uuid>,
}

#[derive(Clone)]
pub struct TournamentUpdateParams {
    pub id: Uuid,
    pub name: Option<String>,
    pub started_at: Option<Option<chrono::NaiveDate>>,
    pub ended_at: Option<Option<chrono::NaiveDate>>,
    pub registration_fee: Option<i32>,
    pub shuttle_deposit: Option<i32>,
    pub shuttle_price: Option<i32>,
    pub status: Option<String>,
}

#[async_trait]
pub trait TournamentRepository: Send + Sync {
    async fn list(&self, params: TournamentListParams) -> Result<Vec<Tournament>, AppError>;
    async fn count(
        &self,
        search: Option<&str>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Tournament, AppError>;
    async fn create(&self, params: TournamentCreateParams) -> Result<Tournament, AppError>;
    async fn update(&self, params: TournamentUpdateParams) -> Result<Tournament, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<Tournament, AppError>;
}
