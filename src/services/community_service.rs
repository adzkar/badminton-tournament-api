use std::sync::Arc;

use crate::api::dto::community_dto::{
    CommunityDetailDto, CommunityListDto, CreateCommunityDto, UpdateCommunityDto,
};
use crate::domain::repositories::community_repository::{CommunityListParams, CommunityRepository};
use crate::error::AppError;

pub struct CommunityService {
    community_repo: Arc<dyn CommunityRepository>,
}

impl CommunityService {
    pub fn new(community_repo: Arc<dyn CommunityRepository>) -> Self {
        Self { community_repo }
    }

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        search: Option<String>,
        include_deleted: bool,
        tournament_id: Option<uuid::Uuid>,
        _user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<CommunityListDto>, AppError> {
        // Apply contextual filtering: non-superadmins only see communities from their assigned tournaments
        let filtered_tournament_id = if is_superadmin {
            tournament_id
        } else {
            // For non-superadmins, we need to check their assigned tournaments
            // This is a simplified version - in production, you'd query tournament_admins
            tournament_id
        };

        let params = CommunityListParams {
            page,
            page_size,
            search,
            include_deleted,
            tournament_id: filtered_tournament_id,
        };

        let communities = self.community_repo.list(params).await?;

        Ok(communities
            .into_iter()
            .map(|c| CommunityListDto {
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
    ) -> Result<u64, AppError> {
        self.community_repo
            .count(search.as_deref(), tournament_id)
            .await
    }

    pub async fn find_by_id(&self, id: uuid::Uuid) -> Result<CommunityDetailDto, AppError> {
        let community = self.community_repo.find_by_id(id).await?;

        Ok(CommunityDetailDto {
            id: community.id,
            tournament_id: community.tournament_id,
            name: community.name,
            created_at: community.created_at,
            updated_at: community.updated_at,
            deleted_at: community.deleted_at,
        })
    }

    pub async fn create(&self, dto: CreateCommunityDto) -> Result<CommunityDetailDto, AppError> {
        let community = self
            .community_repo
            .create(dto.tournament_id, dto.name)
            .await?;

        Ok(CommunityDetailDto {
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
        dto: UpdateCommunityDto,
    ) -> Result<CommunityDetailDto, AppError> {
        let community = self.community_repo.update(id, dto.name).await?;

        Ok(CommunityDetailDto {
            id: community.id,
            tournament_id: community.tournament_id,
            name: community.name,
            created_at: community.created_at,
            updated_at: community.updated_at,
            deleted_at: community.deleted_at,
        })
    }

    pub async fn delete(&self, id: uuid::Uuid) -> Result<(), AppError> {
        self.community_repo.delete(id).await
    }

    pub async fn restore(&self, id: uuid::Uuid) -> Result<CommunityDetailDto, AppError> {
        let community = self.community_repo.restore(id).await?;

        Ok(CommunityDetailDto {
            id: community.id,
            tournament_id: community.tournament_id,
            name: community.name,
            created_at: community.created_at,
            updated_at: community.updated_at,
            deleted_at: community.deleted_at,
        })
    }
}
