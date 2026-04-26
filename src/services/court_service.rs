use std::sync::Arc;

use crate::api::dto::court_dto::{CourtDto, CreateCourtDto, UpdateCourtDto};
use crate::domain::repositories::court_repository::{CourtListParams, CourtRepository};
use crate::error::AppError;

pub struct CourtService {
    court_repo: Arc<dyn CourtRepository>,
}

impl CourtService {
    pub fn new(court_repo: Arc<dyn CourtRepository>) -> Self {
        Self { court_repo }
    }

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        search: Option<String>,
        include_deleted: bool,
        tournament_id: Option<uuid::Uuid>,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<CourtDto>, AppError> {
        // Apply contextual filtering: non-superadmins only see courts from their assigned tournaments
        let filtered_tournament_id = if is_superadmin {
            tournament_id
        } else if let Some(uid) = user_id {
            // For non-superadmins, filter by their assigned tournaments
            if let Some(tid) = tournament_id {
                // Check if user has access to this specific tournament
                let has_access = self.court_repo.check_tournament_access(uid, tid).await?;
                if has_access {
                    Some(tid)
                } else {
                    // Admin doesn't have access to this tournament - return empty
                    return Ok(vec![]);
                }
            } else {
                // If no tournament_id specified, we can't filter - return empty for non-superadmin
                return Ok(vec![]);
            }
        } else {
            // Non-superadmin without user_id sees no courts
            return Ok(vec![]);
        };

        let params = CourtListParams {
            page,
            page_size,
            search,
            include_deleted,
            tournament_id: filtered_tournament_id,
            user_id,
            is_superadmin,
        };

        let courts = self.court_repo.list(params).await?;

        Ok(courts
            .into_iter()
            .map(|c| CourtDto {
                id: c.id,
                tournament_id: c.tournament_id,
                name: c.name,
                deleted_at: c.deleted_at,
            })
            .collect())
    }

    pub async fn count(
        &self,
        search: Option<String>,
        tournament_id: Option<uuid::Uuid>,
    ) -> Result<u64, AppError> {
        self.court_repo
            .count(search.as_deref(), tournament_id)
            .await
    }

    pub async fn find_by_id(
        &self,
        id: uuid::Uuid,
        tournament_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<CourtDto, AppError> {
        let court = self.court_repo.find_by_id(id).await?;

        // Verify the court belongs to the specified tournament
        if court.tournament_id != tournament_id {
            return Err(AppError::CourtNotFound(id));
        }

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .court_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        Ok(CourtDto {
            id: court.id,
            tournament_id: court.tournament_id,
            name: court.name,
            deleted_at: court.deleted_at,
        })
    }

    pub async fn create(
        &self,
        tournament_id: uuid::Uuid,
        dto: CreateCourtDto,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<CourtDto, AppError> {
        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .court_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        let court = self.court_repo.create(tournament_id, dto.name).await?;

        Ok(CourtDto {
            id: court.id,
            tournament_id: court.tournament_id,
            name: court.name,
            deleted_at: court.deleted_at,
        })
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        tournament_id: uuid::Uuid,
        dto: UpdateCourtDto,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<CourtDto, AppError> {
        // First, find the court to get its tournament_id
        let existing_court = self.court_repo.find_by_id(id).await?;

        // Verify the court belongs to the specified tournament
        if existing_court.tournament_id != tournament_id {
            return Err(AppError::CourtNotFound(id));
        }

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .court_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        let court = self.court_repo.update(id, dto.name).await?;

        Ok(CourtDto {
            id: court.id,
            tournament_id: court.tournament_id,
            name: court.name,
            deleted_at: court.deleted_at,
        })
    }

    pub async fn delete(
        &self,
        id: uuid::Uuid,
        tournament_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        // First, find the court to get its tournament_id
        let existing_court = self.court_repo.find_by_id(id).await?;

        // Verify the court belongs to the specified tournament
        if existing_court.tournament_id != tournament_id {
            return Err(AppError::CourtNotFound(id));
        }

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .court_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.court_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        tournament_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<CourtDto, AppError> {
        // First, find the court to get its tournament_id (restore works on deleted courts too)
        let existing_court = self.court_repo.find_by_id_including_deleted(id).await?;

        // Verify the court belongs to the specified tournament
        if existing_court.tournament_id != tournament_id {
            return Err(AppError::CourtNotFound(id));
        }

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .court_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        let court = self.court_repo.restore(id).await?;

        Ok(CourtDto {
            id: court.id,
            tournament_id: court.tournament_id,
            name: court.name,
            deleted_at: court.deleted_at,
        })
    }
}
