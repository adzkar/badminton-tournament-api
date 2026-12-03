use crate::domain::models::court::Court;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct CourtListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub tournament_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

#[async_trait]
pub trait CourtRepository: Send + Sync {
    async fn list(&self, params: CourtListParams) -> Result<Vec<Court>, AppError>;
    async fn count(
        &self,
        search: Option<&str>,
        tournament_id: Option<Uuid>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Court, AppError>;
    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Court, AppError>;
    async fn create(&self, tournament_id: Uuid, name: String) -> Result<Court, AppError>;
    async fn update(&self, id: Uuid, name: Option<String>) -> Result<Court, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<Court, AppError>;
    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError>;
}
