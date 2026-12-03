use crate::domain::models::community::Community;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct CommunityListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub tournament_id: Option<Uuid>,
}

#[async_trait]
pub trait CommunityRepository: Send + Sync {
    async fn list(&self, params: CommunityListParams) -> Result<Vec<Community>, AppError>;
    async fn count(
        &self,
        search: Option<&str>,
        tournament_id: Option<Uuid>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Community, AppError>;
    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Community, AppError>;
    async fn find_by_ids(&self, ids: Vec<Uuid>) -> Result<Vec<Community>, AppError>;
    async fn create(&self, tournament_id: Uuid, name: String) -> Result<Community, AppError>;
    async fn update(&self, id: Uuid, name: Option<String>) -> Result<Community, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<Community, AppError>;
    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError>;
}
