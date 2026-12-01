use std::sync::Arc;

use crate::api::dto::community_dto::{CommunityDto, CreateCommunityDto, UpdateCommunityDto};
use crate::domain::repositories::community_repository::{CommunityListParams, CommunityRepository};
use crate::error::AppError;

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
}

impl CommunityService {
    pub fn new(community_repo: Arc<dyn CommunityRepository>) -> Self {
        Self { community_repo }
    }

    pub async fn list(&self, context: CommunityListContext) -> Result<Vec<CommunityDto>, AppError> {
        // Apply contextual filtering: non-superadmins only see communities from their assigned tournaments
        let filtered_tournament_id = if context.is_superadmin {
            context.tournament_id
        } else if let Some(uid) = context.user_id {
            // For non-superadmins, filter by their assigned tournaments
            if let Some(tid) = context.tournament_id {
                // Check if user has access to this specific tournament
                let has_access = self
                    .community_repo
                    .check_tournament_access(uid, tid)
                    .await?;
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
            // Unauthenticated callers (user_id = None) are allowed public read access
            context.tournament_id
        };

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
    ) -> Result<u64, AppError> {
        self.community_repo
            .count(search.as_deref(), tournament_id, user_id, is_superadmin)
            .await
    }

    pub async fn find_by_id(
        &self,
        id: uuid::Uuid,
        context: CommunityOperationContext,
    ) -> Result<CommunityDto, AppError> {
        let community = self.community_repo.find_by_id(id).await?;

        // Verify the community belongs to the specified tournament
        if community.tournament_id != context.tournament_id {
            return Err(AppError::BadRequest(
                "Community does not belong to this tournament".to_string(),
            ));
        }

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .community_repo
                    .check_tournament_access(uid, context.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            }
            // unauthenticated callers (user_id = None) are allowed public read access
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
        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .community_repo
                    .check_tournament_access(uid, context.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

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
        // First, find the community to get its tournament_id
        let existing_community = self.community_repo.find_by_id(id).await?;

        // Verify the community belongs to the specified tournament
        if existing_community.tournament_id != context.tournament_id {
            return Err(AppError::BadRequest(
                "Community does not belong to this tournament".to_string(),
            ));
        }

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .community_repo
                    .check_tournament_access(uid, context.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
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
        // First, find the community to get its tournament_id
        let existing_community = self.community_repo.find_by_id(id).await?;

        // Verify the community belongs to the specified tournament
        if existing_community.tournament_id != context.tournament_id {
            return Err(AppError::BadRequest(
                "Community does not belong to this tournament".to_string(),
            ));
        }

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .community_repo
                    .check_tournament_access(uid, context.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.community_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        context: CommunityOperationContext,
    ) -> Result<CommunityDto, AppError> {
        // First, find the community to get its tournament_id (restore works on deleted communities too)
        let existing_community = self.community_repo.find_by_id(id).await?;

        // Verify the community belongs to the specified tournament
        if existing_community.tournament_id != context.tournament_id {
            return Err(AppError::BadRequest(
                "Community does not belong to this tournament".to_string(),
            ));
        }

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .community_repo
                    .check_tournament_access(uid, context.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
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
