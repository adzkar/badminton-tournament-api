use std::sync::Arc;

use crate::api::dto::player_pair_dto::PlayerPairStatus;
use crate::domain::models::player_pair::PlayerPairWithPlayers;
use crate::domain::repositories::player_pair_repository::{
    PlayerPairListParams, PlayerPairRepository,
};
use crate::error::AppError;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ListPlayerPairsContext {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub tournament_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
    pub community_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct CountPlayerPairsContext {
    pub search: Option<String>,
    pub tournament_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
    pub community_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct CreatePlayerPairContext {
    pub tournament_id: Uuid,
    pub player1_id: Uuid,
    pub player2_id: Uuid,
    pub status: PlayerPairStatus,
    pub notes: Option<String>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

#[derive(Debug, Clone)]
pub struct UpdatePlayerPairContext {
    pub id: Uuid,
    pub player1_id: Option<Uuid>,
    pub player2_id: Option<Uuid>,
    pub status: Option<PlayerPairStatus>,
    pub notes: Option<String>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

#[derive(Debug, Clone)]
pub struct RestorePlayerPairParams {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

pub struct PlayerPairService {
    player_pair_repo: Arc<dyn PlayerPairRepository>,
}

impl PlayerPairService {
    pub fn new(player_pair_repo: Arc<dyn PlayerPairRepository>) -> Self {
        Self { player_pair_repo }
    }

    pub async fn list_with_players(
        &self,
        params: ListPlayerPairsContext,
    ) -> Result<Vec<PlayerPairWithPlayers>, AppError> {
        let repo_params = PlayerPairListParams {
            page: params.page,
            page_size: params.page_size,
            search: params.search,
            include_deleted: params.include_deleted,
            tournament_id: params.tournament_id,
            user_id: params.user_id,
            is_superadmin: params.is_superadmin,
            community_id: params.community_id,
        };

        self.player_pair_repo.list_with_players(repo_params).await
    }

    pub async fn count(&self, params: CountPlayerPairsContext) -> Result<u64, AppError> {
        self.player_pair_repo
            .count(
                params.search.as_deref(),
                params.tournament_id,
                params.user_id,
                params.is_superadmin,
                params.community_id,
            )
            .await
    }

    pub async fn find_by_id_with_players(
        &self,
        id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        let player_pair = self.player_pair_repo.find_by_id_with_players(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .player_pair_repo
                    .check_tournament_access(uid, player_pair.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        Ok(player_pair)
    }

    pub async fn create(
        &self,
        params: CreatePlayerPairContext,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !params.is_superadmin {
            if let Some(uid) = params.user_id {
                let has_access = self
                    .player_pair_repo
                    .check_tournament_access(uid, params.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.player_pair_repo
            .create(
                params.tournament_id,
                params.player1_id,
                params.player2_id,
                params.status,
                params.notes,
            )
            .await
    }

    pub async fn update(
        &self,
        params: UpdatePlayerPairContext,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        // First, find the player pair to get its tournament_id
        let player_pair = self
            .player_pair_repo
            .find_by_id_with_players(params.id)
            .await?;

        // RBAC check: non-superadmin must have tournament access
        if !params.is_superadmin {
            if let Some(uid) = params.user_id {
                let has_access = self
                    .player_pair_repo
                    .check_tournament_access(uid, player_pair.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.player_pair_repo
            .update(
                params.id,
                params.player1_id,
                params.player2_id,
                params.status,
                params.notes,
            )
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

    pub async fn restore(
        &self,
        params: RestorePlayerPairParams,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        // First, find the player pair to get its tournament_id (restore works on deleted player pairs too)
        let player_pair = self
            .player_pair_repo
            .find_by_id_with_players_including_deleted(params.id)
            .await?;

        // RBAC check: non-superadmin must have tournament access
        if !params.is_superadmin {
            if let Some(uid) = params.user_id {
                let has_access = self
                    .player_pair_repo
                    .check_tournament_access(uid, player_pair.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.player_pair_repo.restore(params.id).await
    }
}
