use std::sync::Arc;

use crate::api::dto::community_dto::{CommunityDto, CreateCommunityDto, UpdateCommunityDto};
use crate::domain::models::community::Community;
use crate::domain::repositories::community_repository::{CommunityListParams, CommunityRepository};
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Debug, Clone)]
pub struct CommunityListContext {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub tournament_id: Option<uuid::Uuid>,
    pub user_id: Option<uuid::Uuid>,
    pub is_superadmin: bool,
}

#[derive(Debug, Clone)]
pub struct CommunityOperationContext {
    pub tournament_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub is_superadmin: bool,
}

pub struct CommunityService {
    community_repo: Arc<dyn CommunityRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl CommunityService {
    pub fn new(
        community_repo: Arc<dyn CommunityRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            community_repo,
            access_policy,
        }
    }

    fn actor(user_id: Option<uuid::Uuid>, is_superadmin: bool) -> TournamentActor {
        TournamentActor {
            user_id,
            is_superadmin,
        }
    }

    /// List active communities for the intentional public viewer surface.
    pub async fn list_public(
        &self,
        tournament_id: uuid::Uuid,
        page: u64,
        page_size: u64,
        search: Option<String>,
    ) -> Result<Vec<Community>, AppError> {
        self.community_repo
            .list(CommunityListParams {
                page,
                page_size,
                search,
                include_deleted: false,
                tournament_id: Some(tournament_id),
            })
            .await
    }

    /// Count active communities for the intentional public viewer surface.
    pub async fn count_public(
        &self,
        tournament_id: uuid::Uuid,
        search: Option<&str>,
    ) -> Result<u64, AppError> {
        self.community_repo
            .count(search, Some(tournament_id), None, true, false)
            .await
    }

    pub async fn list(&self, context: CommunityListContext) -> Result<Vec<CommunityDto>, AppError> {
        let actor = Self::actor(context.user_id, context.is_superadmin);
        if let Some(tournament_id) = context.tournament_id {
            self.access_policy
                .require_access(actor, tournament_id)
                .await?;
        } else if !context.is_superadmin {
            return Err(AppError::Forbidden);
        }

        let filtered_tournament_id = context.tournament_id;

        let params = CommunityListParams {
            page: context.page,
            page_size: context.page_size,
            search: context.search,
            include_deleted: context.include_deleted,
            tournament_id: filtered_tournament_id,
        };

        let communities = self.community_repo.list(params).await?;

        Ok(communities
            .into_iter()
            .map(|c| CommunityDto {
                id: c.id,
                tournament_id: c.tournament_id,
                name: c.name,
                created_at: c.created_at,
                updated_at: c.updated_at,
                deleted_at: c.deleted_at,
            })
            .collect())
    }

    pub async fn count(
        &self,
        search: Option<String>,
        tournament_id: Option<uuid::Uuid>,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<u64, AppError> {
        let actor = Self::actor(user_id, is_superadmin);
        if let Some(tournament_id) = tournament_id {
            self.access_policy
                .require_access(actor, tournament_id)
                .await?;
        } else if !is_superadmin {
            return Err(AppError::Forbidden);
        }

        self.community_repo
            .count(
                search.as_deref(),
                tournament_id,
                user_id,
                is_superadmin,
                include_deleted,
            )
            .await
    }

    pub async fn find_by_id(
        &self,
        id: uuid::Uuid,
        context: CommunityOperationContext,
    ) -> Result<CommunityDto, AppError> {
        let actor = Self::actor(context.user_id, context.is_superadmin);
        self.access_policy
            .require_access(actor, context.tournament_id)
            .await?;

        let community = self.community_repo.find_by_id(id).await?;
        if community.tournament_id != context.tournament_id {
            return Err(AppError::CommunityNotFound(id));
        }

        Ok(CommunityDto {
            id: community.id,
            tournament_id: community.tournament_id,
            name: community.name,
            created_at: community.created_at,
            updated_at: community.updated_at,
            deleted_at: community.deleted_at,
        })
    }

    pub async fn create(
        &self,
        context: CommunityOperationContext,
        dto: CreateCommunityDto,
    ) -> Result<CommunityDto, AppError> {
        self.access_policy
            .require_access(
                Self::actor(context.user_id, context.is_superadmin),
                context.tournament_id,
            )
            .await?;

        let community = self
            .community_repo
            .create(context.tournament_id, dto.name)
            .await?;

        Ok(CommunityDto {
            id: community.id,
            tournament_id: community.tournament_id,
            name: community.name,
            created_at: community.created_at,
            updated_at: community.updated_at,
            deleted_at: community.deleted_at,
        })
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        context: CommunityOperationContext,
        dto: UpdateCommunityDto,
    ) -> Result<CommunityDto, AppError> {
        // After access validation, fetch the community to verify its tournament binding
        let actor = Self::actor(context.user_id, context.is_superadmin);
        self.access_policy
            .require_access(actor, context.tournament_id)
            .await?;

        let existing_community = self.community_repo.find_by_id(id).await?;
        if existing_community.tournament_id != context.tournament_id {
            return Err(AppError::CommunityNotFound(id));
        }

        let community = self.community_repo.update(id, dto.name).await?;

        Ok(CommunityDto {
            id: community.id,
            tournament_id: community.tournament_id,
            name: community.name,
            created_at: community.created_at,
            updated_at: community.updated_at,
            deleted_at: community.deleted_at,
        })
    }

    pub async fn delete(
        &self,
        id: uuid::Uuid,
        context: CommunityOperationContext,
    ) -> Result<(), AppError> {
        // After access validation, fetch the community to verify its tournament binding
        let actor = Self::actor(context.user_id, context.is_superadmin);
        self.access_policy
            .require_access(actor, context.tournament_id)
            .await?;

        let existing_community = self.community_repo.find_by_id_including_deleted(id).await?;
        if existing_community.tournament_id != context.tournament_id {
            return Err(AppError::CommunityNotFound(id));
        }

        self.community_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        context: CommunityOperationContext,
    ) -> Result<CommunityDto, AppError> {
        // After access validation, fetch the community row targeted for restore
        let actor = Self::actor(context.user_id, context.is_superadmin);
        self.access_policy
            .require_access(actor, context.tournament_id)
            .await?;

        let existing_community = self.community_repo.find_by_id_including_deleted(id).await?;
        if existing_community.tournament_id != context.tournament_id {
            return Err(AppError::CommunityNotFound(id));
        }

        let community = self.community_repo.restore(id).await?;

        Ok(CommunityDto {
            id: community.id,
            tournament_id: community.tournament_id,
            name: community.name,
            created_at: community.created_at,
            updated_at: community.updated_at,
            deleted_at: community.deleted_at,
        })
    }
}
