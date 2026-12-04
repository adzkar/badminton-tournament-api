use std::sync::Arc;

use crate::api::dto::court_dto::{CourtDto, CreateCourtDto, UpdateCourtDto};
use crate::domain::models::court::Court;
use crate::domain::repositories::court_repository::{CourtListParams, CourtRepository};
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Debug)]
pub struct CourtListRequest {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub tournament_id: Option<uuid::Uuid>,
    pub user_id: Option<uuid::Uuid>,
    pub is_superadmin: bool,
}

pub struct CourtService {
    court_repo: Arc<dyn CourtRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl CourtService {
    pub fn new(
        court_repo: Arc<dyn CourtRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            court_repo,
            access_policy,
        }
    }

    fn actor(user_id: Option<uuid::Uuid>, is_superadmin: bool) -> TournamentActor {
        TournamentActor {
            user_id,
            is_superadmin,
        }
    }

    /// List active courts for the intentional public viewer surface.
    pub async fn list_public(
        &self,
        tournament_id: uuid::Uuid,
        page: u64,
        page_size: u64,
        search: Option<String>,
    ) -> Result<Vec<Court>, AppError> {
        self.court_repo
            .list(CourtListParams {
                page,
                page_size,
                search,
                include_deleted: false,
                tournament_id: Some(tournament_id),
                user_id: None,
                is_superadmin: false,
            })
            .await
    }

    /// Count active courts for the intentional public viewer surface.
    pub async fn count_public(
        &self,
        tournament_id: uuid::Uuid,
        search: Option<&str>,
    ) -> Result<u64, AppError> {
        self.court_repo
            .count(search, Some(tournament_id), None, true, false)
            .await
    }

    async fn authorize_court(
        &self,
        id: uuid::Uuid,
        tournament_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<Court, AppError> {
        self.access_policy
            .require_access(Self::actor(user_id, is_superadmin), tournament_id)
            .await?;

        let court = if include_deleted {
            self.court_repo.find_by_id_including_deleted(id).await?
        } else {
            self.court_repo.find_by_id(id).await?
        };
        if court.tournament_id != tournament_id {
            return Err(AppError::CourtNotFound(id));
        }
        Ok(court)
    }

    pub async fn list(&self, request: CourtListRequest) -> Result<Vec<CourtDto>, AppError> {
        let actor = Self::actor(request.user_id, request.is_superadmin);
        if let Some(tournament_id) = request.tournament_id {
            self.access_policy
                .require_access(actor, tournament_id)
                .await?;
        } else if !request.is_superadmin {
            return Err(AppError::Forbidden);
        }

        let filtered_tournament_id = request.tournament_id;

        let params = CourtListParams {
            page: request.page,
            page_size: request.page_size,
            search: request.search,
            include_deleted: request.include_deleted,
            tournament_id: filtered_tournament_id,
            user_id: request.user_id,
            is_superadmin: request.is_superadmin,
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

        self.court_repo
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
        tournament_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<CourtDto, AppError> {
        let court = self
            .authorize_court(id, tournament_id, user_id, is_superadmin, false)
            .await?;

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
        self.access_policy
            .require_access(Self::actor(user_id, is_superadmin), tournament_id)
            .await?;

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
        self.authorize_court(id, tournament_id, user_id, is_superadmin, false)
            .await?;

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
        self.authorize_court(id, tournament_id, user_id, is_superadmin, true)
            .await?;

        self.court_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        tournament_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<CourtDto, AppError> {
        self.authorize_court(id, tournament_id, user_id, is_superadmin, true)
            .await?;

        let court = self.court_repo.restore(id).await?;

        Ok(CourtDto {
            id: court.id,
            tournament_id: court.tournament_id,
            name: court.name,
            deleted_at: court.deleted_at,
        })
    }
}
