use std::sync::Arc;

use crate::api::dto::player_pair_dto::PlayerPairStatus;
use crate::domain::models::player_pair::PlayerPairWithPlayers;
use crate::domain::repositories::player_pair_repository::{
    PlayerPairListParams, PlayerPairRepository,
};
use crate::domain::repositories::player_repository::PlayerRepository;
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};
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
    pub include_deleted: bool,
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
    pub tournament_id: Uuid,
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
    pub tournament_id: Uuid,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

pub struct PlayerPairService {
    player_pair_repo: Arc<dyn PlayerPairRepository>,
    player_repo: Arc<dyn PlayerRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl PlayerPairService {
    pub fn new(
        player_pair_repo: Arc<dyn PlayerPairRepository>,
        player_repo: Arc<dyn PlayerRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            player_pair_repo,
            player_repo,
            access_policy,
        }
    }

    fn actor(user_id: Option<Uuid>, is_superadmin: bool) -> TournamentActor {
        TournamentActor {
            user_id,
            is_superadmin,
        }
    }

    /// List active player pairs for the intentional public viewer surface.
    pub async fn list_public_with_players(
        &self,
        tournament_id: Uuid,
        page: u64,
        page_size: u64,
        search: Option<String>,
        community_id: Option<Uuid>,
    ) -> Result<Vec<PlayerPairWithPlayers>, AppError> {
        self.player_pair_repo
            .list_with_players(PlayerPairListParams {
                page,
                page_size,
                search,
                include_deleted: false,
                exclude_deleted_related: true,
                tournament_id: Some(tournament_id),
                community_id,
            })
            .await
    }

    /// Count active player pairs for the intentional public viewer surface.
    pub async fn count_public(
        &self,
        tournament_id: Uuid,
        search: Option<&str>,
        community_id: Option<Uuid>,
    ) -> Result<u64, AppError> {
        self.player_pair_repo
            .count(search, Some(tournament_id), community_id, false, true)
            .await
    }

    async fn validate_player_belongs_to_tournament(
        &self,
        player_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<(), AppError> {
        let player = self.player_repo.find_by_id(player_id).await?;
        if player.tournament_id != tournament_id {
            return Err(AppError::BadRequest(
                "Player does not belong to this tournament".to_string(),
            ));
        }
        Ok(())
    }

    async fn authorize_pair_tournament(
        &self,
        id: Uuid,
        tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Uuid, AppError> {
        self.access_policy
            .require_access(Self::actor(user_id, is_superadmin), tournament_id)
            .await?;

        let pair_tournament_id = self
            .player_pair_repo
            .find_tournament_id_by_id_including_deleted(id)
            .await?;
        if pair_tournament_id != tournament_id {
            return Err(AppError::PlayerPairNotFound(id));
        }
        Ok(pair_tournament_id)
    }

    pub async fn list_with_players(
        &self,
        params: ListPlayerPairsContext,
    ) -> Result<Vec<PlayerPairWithPlayers>, AppError> {
        let actor = Self::actor(params.user_id, params.is_superadmin);
        if let Some(tournament_id) = params.tournament_id {
            self.access_policy
                .require_access(actor, tournament_id)
                .await?;
        } else if !params.is_superadmin {
            return Err(AppError::Forbidden);
        }

        let repo_params = PlayerPairListParams {
            page: params.page,
            page_size: params.page_size,
            search: params.search,
            include_deleted: params.include_deleted,
            exclude_deleted_related: false,
            tournament_id: params.tournament_id,
            community_id: params.community_id,
        };

        self.player_pair_repo.list_with_players(repo_params).await
    }

    pub async fn count(&self, params: CountPlayerPairsContext) -> Result<u64, AppError> {
        let actor = Self::actor(params.user_id, params.is_superadmin);
        if let Some(tournament_id) = params.tournament_id {
            self.access_policy
                .require_access(actor, tournament_id)
                .await?;
        } else if !params.is_superadmin {
            return Err(AppError::Forbidden);
        }

        self.player_pair_repo
            .count(
                params.search.as_deref(),
                params.tournament_id,
                params.community_id,
                params.include_deleted,
                false,
            )
            .await
    }

    pub async fn find_by_id_with_players(
        &self,
        id: uuid::Uuid,
        tournament_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        self.access_policy
            .require_access(Self::actor(user_id, is_superadmin), tournament_id)
            .await?;

        let player_pair = self
            .player_pair_repo
            .find_by_id_with_players_including_deleted(id)
            .await?;
        if player_pair.tournament_id != tournament_id || player_pair.deleted_at.is_some() {
            return Err(AppError::PlayerPairNotFound(id));
        }
        Ok(player_pair)
    }

    pub async fn create(
        &self,
        params: CreatePlayerPairContext,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        self.access_policy
            .require_access(
                Self::actor(params.user_id, params.is_superadmin),
                params.tournament_id,
            )
            .await?;

        self.validate_player_belongs_to_tournament(params.player1_id, params.tournament_id)
            .await?;
        self.validate_player_belongs_to_tournament(params.player2_id, params.tournament_id)
            .await?;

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
        let pair_tournament_id = self
            .authorize_pair_tournament(
                params.id,
                params.tournament_id,
                params.user_id,
                params.is_superadmin,
            )
            .await?;

        if let Some(player1_id) = params.player1_id {
            self.validate_player_belongs_to_tournament(player1_id, pair_tournament_id)
                .await?;
        }
        if let Some(player2_id) = params.player2_id {
            self.validate_player_belongs_to_tournament(player2_id, pair_tournament_id)
                .await?;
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
        tournament_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        self.authorize_pair_tournament(id, tournament_id, user_id, is_superadmin)
            .await?;

        self.player_pair_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        params: RestorePlayerPairParams,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        self.authorize_pair_tournament(
            params.id,
            params.tournament_id,
            params.user_id,
            params.is_superadmin,
        )
        .await?;

        self.player_pair_repo.restore(params.id).await
    }
}
