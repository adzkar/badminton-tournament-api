use crate::domain::models::player_pair::{PlayerPair, PlayerPairWithPlayers};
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
    // TODO: Kept for backward compatibility and potential future use. Currently unused after optimization with list_with_players
    #[allow(dead_code)]
    async fn list(&self, params: PlayerPairListParams) -> Result<Vec<PlayerPair>, AppError>;
    async fn list_with_players(
        &self,
        params: PlayerPairListParams,
    ) -> Result<Vec<PlayerPairWithPlayers>, AppError>;
    async fn count(
        &self,
        search: Option<&str>,
        tournament_id: Option<Uuid>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError>;
    // TODO: Kept for backward compatibility and potential future use. Currently unused after optimization with find_by_id_with_players
    #[allow(dead_code)]
    async fn find_by_id(&self, id: Uuid) -> Result<PlayerPair, AppError>;
    async fn find_by_id_with_players(&self, id: Uuid) -> Result<PlayerPairWithPlayers, AppError>;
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
    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError>;
}
