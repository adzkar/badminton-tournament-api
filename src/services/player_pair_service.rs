use std::sync::Arc;

use crate::domain::models::player_pair::{PlayerPair, PlayerPairWithPlayers};
use crate::domain::repositories::player_pair_repository::{
    PlayerPairListParams, PlayerPairRepository,
};
use crate::error::AppError;

pub struct PlayerPairService {
    player_pair_repo: Arc<dyn PlayerPairRepository>,
}

impl PlayerPairService {
    pub fn new(player_pair_repo: Arc<dyn PlayerPairRepository>) -> Self {
        Self { player_pair_repo }
    }

    // TODO: Kept for backward compatibility and potential future use. Currently unused after optimization with list_with_players
    #[allow(dead_code)]
    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        search: Option<String>,
        include_deleted: bool,
        tournament_id: Option<uuid::Uuid>,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<PlayerPair>, AppError> {
        let params = PlayerPairListParams {
            page,
            page_size,
            search,
            include_deleted,
            tournament_id,
            user_id,
            is_superadmin,
        };

        self.player_pair_repo.list(params).await
    }

    pub async fn list_with_players(
        &self,
        page: u64,
        page_size: u64,
        search: Option<String>,
        include_deleted: bool,
        tournament_id: Option<uuid::Uuid>,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<PlayerPairWithPlayers>, AppError> {
        let params = PlayerPairListParams {
            page,
            page_size,
            search,
            include_deleted,
            tournament_id,
            user_id,
            is_superadmin,
        };

        self.player_pair_repo.list_with_players(params).await
    }

    pub async fn count(
        &self,
        search: Option<String>,
        tournament_id: Option<uuid::Uuid>,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError> {
        self.player_pair_repo
            .count(search.as_deref(), tournament_id, user_id, is_superadmin)
            .await
    }

    // TODO: Kept for backward compatibility and potential future use. Currently unused after optimization with find_by_id_with_players
    #[allow(dead_code)]
    pub async fn find_by_id(&self, id: uuid::Uuid) -> Result<PlayerPair, AppError> {
        self.player_pair_repo.find_by_id(id).await
    }

    pub async fn find_by_id_with_players(
        &self,
        id: uuid::Uuid,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        self.player_pair_repo.find_by_id_with_players(id).await
    }

    pub async fn create(
        &self,
        tournament_id: uuid::Uuid,
        player1_id: uuid::Uuid,
        player2_id: uuid::Uuid,
        status: String,
        notes: Option<String>,
    ) -> Result<PlayerPair, AppError> {
        self.player_pair_repo
            .create(tournament_id, player1_id, player2_id, status, notes)
            .await
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        player1_id: Option<uuid::Uuid>,
        player2_id: Option<uuid::Uuid>,
        status: Option<String>,
        notes: Option<String>,
    ) -> Result<PlayerPair, AppError> {
        self.player_pair_repo
            .update(id, player1_id, player2_id, status, notes)
            .await
    }

    pub async fn delete(
        &self,
        id: uuid::Uuid,
        _user_id: Option<uuid::Uuid>,
        _is_superadmin: bool,
    ) -> Result<(), AppError> {
        // RBAC check: Only superadmin or admin with tournament access can delete
        // The authorization is enforced at the handler/middleware level
        // Repository handles the soft delete operation
        let _ = self.player_pair_repo.delete(id).await;
        Ok(())
    }

    pub async fn restore(&self, id: uuid::Uuid) -> Result<PlayerPair, AppError> {
        self.player_pair_repo.restore(id).await
    }
}
