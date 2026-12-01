use std::collections::HashMap;
use std::sync::Arc;

use crate::api::dto::player_dto::{CommunityDto, CreatePlayerDto, PlayerDto, UpdatePlayerDto};
use crate::api::dto::player_registration_dto::RegistrationStatusDto;
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::player_registration_repository::PlayerRegistrationRepository;
use crate::domain::repositories::player_repository::{PlayerListParams, PlayerRepository};
use crate::error::AppError;

#[derive(Clone)]
pub struct PlayerListContext {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub community_id: Option<uuid::Uuid>,
    pub tournament_id: Option<uuid::Uuid>,
    pub user_id: Option<uuid::Uuid>,
    pub is_superadmin: bool,
}

#[derive(Debug, Clone)]
pub struct PlayerOperationContext {
    pub tournament_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub is_superadmin: bool,
}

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

    async fn get_community(&self, community_id: uuid::Uuid) -> CommunityDto {
        match self.community_repo.find_by_id(community_id).await {
            Ok(community) => CommunityDto {
                id: community.id,
                name: community.name,
            },
            Err(_) => CommunityDto {
                id: community_id,
                name: "Unknown".to_string(),
            },
        }
    }

    pub async fn list(&self, ctx: PlayerListContext) -> Result<Vec<PlayerDto>, AppError> {
        // Apply contextual filtering: non-superadmin only see players from their assigned tournaments
        let filtered_tournament_id = if ctx.is_superadmin {
            ctx.tournament_id
        } else if let Some(uid) = ctx.user_id {
            // For non-superadmin, filter by their assigned tournaments
            if let Some(tid) = ctx.tournament_id {
                // Check if user has access to this specific tournament
                let has_access = self.player_repo.check_tournament_access(uid, tid).await?;
                if has_access {
                    Some(tid)
                } else {
                    // Access denied - return empty result
                    return Ok(Vec::new());
                }
            } else {
                // If no tournament_id specified, we can't filter - return empty for non-superadmin
                return Ok(Vec::new());
            }
        } else if let Some(tid) = ctx.tournament_id {
            // Public access - no user_id but tournament_id specified, allow viewing this tournament
            Some(tid)
        } else {
            // No user_id and no tournament_id - cannot determine what to show
            return Ok(Vec::new());
        };

        let params = PlayerListParams {
            page: ctx.page,
            page_size: ctx.page_size,
            search: ctx.search,
            include_deleted: ctx.include_deleted,
            tournament_id: filtered_tournament_id,
            community_id: ctx.community_id,
        };

        let players = self.player_repo.list(params).await?;

        // Batch fetch all unique communities
        let community_ids: Vec<uuid::Uuid> = players.iter().map(|p| p.community_id).collect();
        let communities = self.community_repo.find_by_ids(community_ids).await?;
        let community_map: HashMap<uuid::Uuid, crate::domain::models::community::Community> =
            communities.into_iter().map(|c| (c.id, c)).collect();

        let mut result = Vec::new();
        for p in players {
            let registration = self.get_registration_status(p.id, p.tournament_id).await;
            let community = community_map
                .get(&p.community_id)
                .map(|c| CommunityDto {
                    id: c.id,
                    name: c.name.clone(),
                })
                .unwrap_or_else(|| CommunityDto {
                    id: p.community_id,
                    name: "Unknown".to_string(),
                });
            result.push(PlayerDto {
                id: p.id,
                tournament_id: p.tournament_id,
                community,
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

    pub async fn count(&self, ctx: PlayerListContext) -> Result<u64, AppError> {
        // Apply the same access control logic as list()
        let filtered_tournament_id = if ctx.is_superadmin {
            ctx.tournament_id
        } else if let Some(uid) = ctx.user_id {
            if let Some(tid) = ctx.tournament_id {
                let has_access = self.player_repo.check_tournament_access(uid, tid).await?;
                if has_access {
                    Some(tid)
                } else {
                    // Access denied - return 0 count
                    return Ok(0);
                }
            } else {
                // If no tournament_id specified, return 0 for non-superadmin
                return Ok(0);
            }
        } else if let Some(tid) = ctx.tournament_id {
            // Public access - no user_id but tournament_id specified, allow counting this tournament
            Some(tid)
        } else {
            // No user_id and no tournament_id - cannot determine what to count
            return Ok(0);
        };

        self.player_repo
            .count(
                ctx.search.as_deref(),
                ctx.community_id,
                filtered_tournament_id,
            )
            .await
    }

    pub async fn find_by_id(
        &self,
        id: uuid::Uuid,
        context: PlayerOperationContext,
    ) -> Result<PlayerDto, AppError> {
        let player = self.player_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        // Public access (no user_id) is allowed for viewing players
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, player.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            }
            // If no user_id, allow public read access
        }

        let registration = self
            .get_registration_status(player.id, player.tournament_id)
            .await;
        let community = self.get_community(player.community_id).await;

        Ok(PlayerDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community,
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
        context: PlayerOperationContext,
        dto: CreatePlayerDto,
    ) -> Result<PlayerDto, AppError> {
        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, context.tournament_id)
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

        if community.tournament_id != context.tournament_id {
            return Err(AppError::BadRequest(
                "Community does not belong to the specified tournament".to_string(),
            ));
        }

        let player = self
            .player_repo
            .create(context.tournament_id, dto.community_id, dto.name, dto.phone)
            .await?;

        let registration = self
            .get_registration_status(player.id, player.tournament_id)
            .await;
        let community = self.get_community(player.community_id).await;

        Ok(PlayerDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community,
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
        context: PlayerOperationContext,
        dto: UpdatePlayerDto,
    ) -> Result<PlayerDto, AppError> {
        // First, find the player to get its tournament_id
        let player = self.player_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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
        let community = self.get_community(player.community_id).await;

        Ok(PlayerDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community,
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
        context: PlayerOperationContext,
    ) -> Result<(), AppError> {
        // First, find the player to get its tournament_id
        let player = self.player_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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
        context: PlayerOperationContext,
    ) -> Result<PlayerDto, AppError> {
        // First, find the player to get its tournament_id (restore works on deleted players too)
        let player = self.player_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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
        let community = self.get_community(player.community_id).await;

        Ok(PlayerDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community,
            name: player.name,
            phone: player.phone,
            registration,
            created_at: player.created_at,
            updated_at: player.updated_at,
            deleted_at: player.deleted_at,
        })
    }
}
