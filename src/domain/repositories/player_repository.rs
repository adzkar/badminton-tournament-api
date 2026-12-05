use crate::domain::models::player::Player;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct PlayerListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub tournament_id: Option<Uuid>,
    pub community_id: Option<Uuid>,
}

#[async_trait]
pub trait PlayerRepository: Send + Sync {
    async fn list(&self, params: PlayerListParams) -> Result<Vec<Player>, AppError>;
    /// Return every live player in a tournament community without applying list pagination.
    async fn list_all_for_community(
        &self,
        tournament_id: Uuid,
        community_id: Uuid,
    ) -> Result<Vec<Player>, AppError>;
    /// Return identifiers for every live player in a tournament community without list pagination.
    async fn list_ids_for_community(
        &self,
        tournament_id: Uuid,
        community_id: Uuid,
    ) -> Result<Vec<Uuid>, AppError>;
    async fn count(
        &self,
        search: Option<&str>,
        community_id: Option<Uuid>,
        tournament_id: Option<Uuid>,
        include_deleted: bool,
    ) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Player, AppError>;
    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Player, AppError>;
    async fn find_by_ids(&self, ids: Vec<Uuid>) -> Result<Vec<Player>, AppError>;
    async fn create(
        &self,
        tournament_id: Uuid,
        community_id: Uuid,
        name: String,
        phone: Option<String>,
    ) -> Result<Player, AppError>;
    async fn update(
        &self,
        id: Uuid,
        community_id: Option<Uuid>,
        name: Option<String>,
        phone: Option<String>,
    ) -> Result<Player, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<Player, AppError>;
    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError>;
}
