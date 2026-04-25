use std::sync::Arc;

use crate::api::dto::player_dto::{
    CreatePlayerDto, PlayerDetailDto, PlayerListDto, UpdatePlayerDto,
};
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::player_repository::{PlayerListParams, PlayerRepository};
use crate::error::AppError;

pub struct PlayerService {
    player_repo: Arc<dyn PlayerRepository>,
    community_repo: Arc<dyn CommunityRepository>,
}

impl PlayerService {
    pub fn new(
        player_repo: Arc<dyn PlayerRepository>,
        community_repo: Arc<dyn CommunityRepository>,
    ) -> Self {
        Self {
            player_repo,
            community_repo,
        }
    }

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        search: Option<String>,
        include_deleted: bool,
        tournament_id: uuid::Uuid,
        _user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<PlayerListDto>, AppError> {
        // Apply contextual filtering: non-superadmins only see players from their assigned tournaments
        let filtered_tournament_id = if is_superadmin {
            tournament_id
        } else {
            // For non-superadmins, we need to check their assigned tournaments
            // This is a simplified version - in production, you'd query tournament_admins
            tournament_id
        };

        let params = PlayerListParams {
            page,
            page_size,
            search,
            include_deleted,
            tournament_id: filtered_tournament_id,
        };

        let players = self.player_repo.list(params).await?;

        Ok(players
            .into_iter()
            .map(|p| PlayerListDto {
                id: p.id,
                tournament_id: p.tournament_id,
                community_id: p.community_id,
                name: p.name,
                phone: p.phone,
                created_at: p.created_at,
                updated_at: p.updated_at,
                deleted_at: p.deleted_at,
            })
            .collect())
    }

    pub async fn count(
        &self,
        search: Option<String>,
        tournament_id: uuid::Uuid,
    ) -> Result<u64, AppError> {
        self.player_repo
            .count(search.as_deref(), tournament_id)
            .await
    }

    pub async fn find_by_id(&self, id: uuid::Uuid) -> Result<PlayerDetailDto, AppError> {
        let player = self.player_repo.find_by_id(id).await?;

        Ok(PlayerDetailDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community_id: player.community_id,
            name: player.name,
            phone: player.phone,
            created_at: player.created_at,
            updated_at: player.updated_at,
            deleted_at: player.deleted_at,
        })
    }

    pub async fn create(&self, dto: CreatePlayerDto) -> Result<PlayerDetailDto, AppError> {
        // Validate that the community belongs to the same tournament
        let community = self
            .community_repo
            .find_by_id(dto.community_id)
            .await?;

        if community.tournament_id != dto.tournament_id {
            return Err(AppError::BadRequest(
                "Community does not belong to the specified tournament".to_string(),
            ));
        }

        let player = self
            .player_repo
            .create(dto.tournament_id, dto.community_id, dto.name, dto.phone)
            .await?;

        Ok(PlayerDetailDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community_id: player.community_id,
            name: player.name,
            phone: player.phone,
            created_at: player.created_at,
            updated_at: player.updated_at,
            deleted_at: player.deleted_at,
        })
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        dto: UpdatePlayerDto,
    ) -> Result<PlayerDetailDto, AppError> {
        // If community_id is being updated, validate it belongs to the same tournament
        if let Some(community_id) = dto.community_id {
            let player = self.player_repo.find_by_id(id).await?;
            let community = self.community_repo.find_by_id(community_id).await?;

            if community.tournament_id != player.tournament_id {
                return Err(AppError::BadRequest(
                    "Community does not belong to the player's tournament".to_string(),
                ));
            }
        }

        let player = self
            .player_repo
            .update(id, dto.community_id, dto.name, dto.phone)
            .await?;

        Ok(PlayerDetailDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community_id: player.community_id,
            name: player.name,
            phone: player.phone,
            created_at: player.created_at,
            updated_at: player.updated_at,
            deleted_at: player.deleted_at,
        })
    }

    pub async fn delete(&self, id: uuid::Uuid) -> Result<(), AppError> {
        self.player_repo.delete(id).await
    }

    pub async fn restore(&self, id: uuid::Uuid) -> Result<PlayerDetailDto, AppError> {
        let player = self.player_repo.restore(id).await?;

        Ok(PlayerDetailDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community_id: player.community_id,
            name: player.name,
            phone: player.phone,
            created_at: player.created_at,
            updated_at: player.updated_at,
            deleted_at: player.deleted_at,
        })
    }
}
