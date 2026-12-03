use std::collections::HashMap;
use std::sync::Arc;

use crate::api::dto::player_dto::{CommunityDto, CreatePlayerDto, PlayerDto, UpdatePlayerDto};
use crate::api::dto::player_registration_dto::RegistrationStatusDto;
use crate::domain::models::player::Player;
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::player_registration_repository::PlayerRegistrationRepository;
use crate::domain::repositories::player_repository::{PlayerListParams, PlayerRepository};
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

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
    access_policy: Arc<TournamentAccessPolicy>,
}

impl PlayerService {
    pub fn new(
        player_repo: Arc<dyn PlayerRepository>,
        community_repo: Arc<dyn CommunityRepository>,
        registration_repo: Arc<dyn PlayerRegistrationRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            player_repo,
            community_repo,
            registration_repo,
            access_policy,
        }
    }

    fn actor(user_id: Option<uuid::Uuid>, is_superadmin: bool) -> TournamentActor {
        TournamentActor {
            user_id,
            is_superadmin,
        }
    }

    async fn authorize_player(
        &self,
        id: uuid::Uuid,
        context: &PlayerOperationContext,
        include_deleted: bool,
    ) -> Result<Player, AppError> {
        self.access_policy
            .require_access(
                Self::actor(context.user_id, context.is_superadmin),
                context.tournament_id,
            )
            .await?;

        let player = if include_deleted {
            self.player_repo.find_by_id_including_deleted(id).await?
        } else {
            self.player_repo.find_by_id(id).await?
        };
        if player.tournament_id != context.tournament_id {
            return Err(AppError::PlayerNotFound(id));
        }
        Ok(player)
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
        let actor = Self::actor(ctx.user_id, ctx.is_superadmin);
        if let Some(tournament_id) = ctx.tournament_id {
            self.access_policy
                .require_access(actor, tournament_id)
                .await?;
        } else if !ctx.is_superadmin {
            return Err(AppError::Forbidden);
        }

        self.list_inner(ctx).await
    }

    /// List active players for the intentional public viewer surface.
    pub async fn list_public(
        &self,
        tournament_id: uuid::Uuid,
        page: u64,
        page_size: u64,
        search: Option<String>,
        community_id: Option<uuid::Uuid>,
    ) -> Result<Vec<PlayerDto>, AppError> {
        self.list_inner(PlayerListContext {
            page,
            page_size,
            search,
            include_deleted: false,
            community_id,
            tournament_id: Some(tournament_id),
            user_id: None,
            is_superadmin: false,
        })
        .await
    }

    async fn list_inner(&self, ctx: PlayerListContext) -> Result<Vec<PlayerDto>, AppError> {
        let filtered_tournament_id = ctx.tournament_id;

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
        let actor = Self::actor(ctx.user_id, ctx.is_superadmin);
        if let Some(tournament_id) = ctx.tournament_id {
            self.access_policy
                .require_access(actor, tournament_id)
                .await?;
        } else if !ctx.is_superadmin {
            return Err(AppError::Forbidden);
        }

        self.count_inner(ctx).await
    }

    /// Count active players for the intentional public viewer surface.
    pub async fn count_public(
        &self,
        tournament_id: uuid::Uuid,
        search: Option<String>,
        community_id: Option<uuid::Uuid>,
    ) -> Result<u64, AppError> {
        self.count_inner(PlayerListContext {
            page: 1,
            page_size: 1,
            search,
            include_deleted: false,
            community_id,
            tournament_id: Some(tournament_id),
            user_id: None,
            is_superadmin: false,
        })
        .await
    }

    async fn count_inner(&self, ctx: PlayerListContext) -> Result<u64, AppError> {
        let filtered_tournament_id = ctx.tournament_id;

        self.player_repo
            .count(
                ctx.search.as_deref(),
                ctx.community_id,
                filtered_tournament_id,
                ctx.include_deleted,
            )
            .await
    }

    pub async fn find_by_id(
        &self,
        id: uuid::Uuid,
        context: PlayerOperationContext,
    ) -> Result<PlayerDto, AppError> {
        let player = self.authorize_player(id, &context, false).await?;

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
        self.access_policy
            .require_access(
                Self::actor(context.user_id, context.is_superadmin),
                context.tournament_id,
            )
            .await?;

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
        let player = self.authorize_player(id, &context, false).await?;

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
        self.authorize_player(id, &context, true).await?;

        self.player_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        context: PlayerOperationContext,
    ) -> Result<PlayerDto, AppError> {
        self.authorize_player(id, &context, true).await?;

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
