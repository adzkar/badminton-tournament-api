use std::sync::Arc;

use crate::api::dto::player_dto::{CreatePlayerDto, PlayerDto, UpdatePlayerDto};
use crate::api::dto::player_registration_dto::RegistrationStatusDto;
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::player_registration_repository::PlayerRegistrationRepository;
use crate::domain::repositories::player_repository::{PlayerListParams, PlayerRepository};
use crate::error::AppError;

pub struct PlayerService {
    player_repo: Arc<dyn PlayerRepository>,
    community_repo: Arc<dyn CommunityRepository>,
    registration_repo: Arc<dyn PlayerRegistrationRepository>,
}

impl PlayerService {
    pub fn new(
        player_repo: Arc<dyn PlayerRepository>,
        community_repo: Arc<dyn CommunityRepository>,
        registration_repo: Arc<dyn PlayerRegistrationRepository>,
    ) -> Self {
        Self {
            player_repo,
            community_repo,
            registration_repo,
        }
    }

    async fn get_registration_status(
        &self,
        player_id: uuid::Uuid,
        tournament_id: uuid::Uuid,
    ) -> RegistrationStatusDto {
        match self
            .registration_repo
            .find_by_tournament_and_player(tournament_id, player_id)
            .await
        {
            Ok(Some(reg)) => RegistrationStatusDto {
                registered: true,
                registered_at: Some(reg.registered_at),
            },
            _ => RegistrationStatusDto {
                registered: false,
                registered_at: None,
            },
        }
    }

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        search: Option<String>,
        include_deleted: bool,
        community_id: Option<uuid::Uuid>,
        tournament_id: Option<uuid::Uuid>,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<PlayerDto>, AppError> {
        // Apply contextual filtering: non-superadmins only see players from their assigned tournaments
        let filtered_tournament_id = if is_superadmin {
            tournament_id
        } else if let Some(uid) = user_id {
            // For non-superadmins, filter by their assigned tournaments
            if let Some(tid) = tournament_id {
                // Check if user has access to this specific tournament
                let has_access = self.player_repo.check_tournament_access(uid, tid).await?;
                if has_access {
                    Some(tid)
                } else {
                    None
                }
            } else {
                // If no tournament_id specified, we can't filter - return empty for non-superadmin
                None
            }
        } else {
            // Non-superadmin without user_id sees no players
            None
        };

        let params = PlayerListParams {
            page,
            page_size,
            search,
            include_deleted,
            tournament_id: filtered_tournament_id,
            community_id,
        };

        let players = self.player_repo.list(params).await?;

        let mut result = Vec::new();
        for p in players {
            let registration = self.get_registration_status(p.id, p.tournament_id).await;
            result.push(PlayerDto {
                id: p.id,
                tournament_id: p.tournament_id,
                community_id: p.community_id,
                name: p.name,
                phone: p.phone,
                registration,
                created_at: p.created_at,
                updated_at: p.updated_at,
                deleted_at: p.deleted_at,
            });
        }
        Ok(result)
    }

    pub async fn count(
        &self,
        search: Option<String>,
        community_id: Option<uuid::Uuid>,
        tournament_id: Option<uuid::Uuid>,
    ) -> Result<u64, AppError> {
        self.player_repo
            .count(search.as_deref(), community_id, tournament_id)
            .await
    }

    pub async fn find_by_id(
        &self,
        id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<PlayerDto, AppError> {
        let player = self.player_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, player.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        let registration = self
            .get_registration_status(player.id, player.tournament_id)
            .await;

        Ok(PlayerDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community_id: player.community_id,
            name: player.name,
            phone: player.phone,
            registration,
            created_at: player.created_at,
            updated_at: player.updated_at,
            deleted_at: player.deleted_at,
        })
    }

    pub async fn create(
        &self,
        tournament_id: uuid::Uuid,
        dto: CreatePlayerDto,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<PlayerDto, AppError> {
        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Validate that the community belongs to the same tournament
        let community = self.community_repo.find_by_id(dto.community_id).await?;

        if community.tournament_id != tournament_id {
            return Err(AppError::BadRequest(
                "Community does not belong to the specified tournament".to_string(),
            ));
        }

        let player = self
            .player_repo
            .create(tournament_id, dto.community_id, dto.name, dto.phone)
            .await?;

        let registration = self
            .get_registration_status(player.id, player.tournament_id)
            .await;

        Ok(PlayerDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community_id: player.community_id,
            name: player.name,
            phone: player.phone,
            registration,
            created_at: player.created_at,
            updated_at: player.updated_at,
            deleted_at: player.deleted_at,
        })
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        dto: UpdatePlayerDto,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<PlayerDto, AppError> {
        // First, find the player to get its tournament_id
        let player = self.player_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, player.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // If community_id is being updated, validate it belongs to the same tournament
        if let Some(community_id) = dto.community_id {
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

        let registration = self
            .get_registration_status(player.id, player.tournament_id)
            .await;

        Ok(PlayerDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community_id: player.community_id,
            name: player.name,
            phone: player.phone,
            registration,
            created_at: player.created_at,
            updated_at: player.updated_at,
            deleted_at: player.deleted_at,
        })
    }

    pub async fn delete(
        &self,
        id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        // First, find the player to get its tournament_id
        let player = self.player_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, player.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.player_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<PlayerDto, AppError> {
        // First, find the player to get its tournament_id (restore works on deleted players too)
        let player = self.player_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, player.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        let player = self.player_repo.restore(id).await?;

        let registration = self
            .get_registration_status(player.id, player.tournament_id)
            .await;

        Ok(PlayerDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community_id: player.community_id,
            name: player.name,
            phone: player.phone,
            registration,
            created_at: player.created_at,
            updated_at: player.updated_at,
            deleted_at: player.deleted_at,
        })
    }
}
