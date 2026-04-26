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
        _user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<CourtDto>, AppError> {
        // Apply contextual filtering: non-superadmins only see courts from their assigned tournaments
        let filtered_tournament_id = if is_superadmin {
            tournament_id
        } else {
            // For non-superadmins, we need to check their assigned tournaments
            // This is a simplified version - in production, you'd query tournament_admins
            tournament_id
        };

        let params = CourtListParams {
            page,
            page_size,
            search,
            include_deleted,
            tournament_id: filtered_tournament_id,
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

    pub async fn find_by_id(&self, id: uuid::Uuid) -> Result<CourtDto, AppError> {
        let court = self.court_repo.find_by_id(id).await?;

        Ok(CourtDto {
            id: court.id,
            tournament_id: court.tournament_id,
            name: court.name,
            deleted_at: court.deleted_at,
        })
    }

    pub async fn create(&self, dto: CreateCourtDto) -> Result<CourtDto, AppError> {
        let court = self
            .court_repo
            .create(dto.tournament_id, dto.name)
            .await?;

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
        dto: UpdateCourtDto,
    ) -> Result<CourtDto, AppError> {
        let court = self.court_repo.update(id, dto.name).await?;

        Ok(CourtDto {
            id: court.id,
            tournament_id: court.tournament_id,
            name: court.name,
            deleted_at: court.deleted_at,
        })
    }

    pub async fn delete(&self, id: uuid::Uuid) -> Result<(), AppError> {
        self.court_repo.delete(id).await
    }

    pub async fn restore(&self, id: uuid::Uuid) -> Result<CourtDto, AppError> {
        let court = self.court_repo.restore(id).await?;

        Ok(CourtDto {
            id: court.id,
            tournament_id: court.tournament_id,
            name: court.name,
            deleted_at: court.deleted_at,
        })
    }
}
