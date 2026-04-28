use crate::api::dto::player_pair_dto::PlayerPairStatus;
use crate::domain::models::player_pair::PlayerPairWithPlayers;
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
    pub community_id: Option<Uuid>,
}

#[async_trait]
pub trait PlayerPairRepository: Send + Sync {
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
        community_id: Option<Uuid>,
    ) -> Result<u64, AppError>;
    async fn find_by_id_with_players(&self, id: Uuid) -> Result<PlayerPairWithPlayers, AppError>;
    async fn find_by_id_with_players_with_access(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<PlayerPairWithPlayers, AppError>;
    async fn find_by_id_with_players_including_deleted(
        &self,
        id: Uuid,
    ) -> Result<PlayerPairWithPlayers, AppError>;
    async fn create(
        &self,
        tournament_id: Uuid,
        player1_id: Uuid,
        player2_id: Uuid,
        status: PlayerPairStatus,
        notes: Option<String>,
    ) -> Result<PlayerPairWithPlayers, AppError>;
    async fn update(
        &self,
        id: Uuid,
        player1_id: Option<Uuid>,
        player2_id: Option<Uuid>,
        status: Option<PlayerPairStatus>,
        notes: Option<String>,
    ) -> Result<PlayerPairWithPlayers, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<PlayerPairWithPlayers, AppError>;
    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError>;
    async fn check_pairs_belong_to_tournament(
        &self,
        pair_ids: &[Uuid],
        tournament_id: Uuid,
    ) -> Result<bool, AppError>;
}
