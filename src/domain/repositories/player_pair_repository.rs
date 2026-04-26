use crate::domain::models::player_pair::PlayerPair;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct PlayerPairListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub tournament_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

#[async_trait]
pub trait PlayerPairRepository: Send + Sync {
    async fn list(&self, params: PlayerPairListParams) -> Result<Vec<PlayerPair>, AppError>;
    async fn count(
        &self,
        search: Option<&str>,
        tournament_id: Option<Uuid>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<PlayerPair, AppError>;
    async fn create(
        &self,
        tournament_id: Uuid,
        player1_id: Uuid,
        player2_id: Uuid,
        status: String,
        notes: Option<String>,
    ) -> Result<PlayerPair, AppError>;
    async fn update(
        &self,
        id: Uuid,
        player1_id: Option<Uuid>,
        player2_id: Option<Uuid>,
        status: Option<String>,
        notes: Option<String>,
    ) -> Result<PlayerPair, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<PlayerPair, AppError>;
}
