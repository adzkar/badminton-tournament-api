use std::sync::Arc;

use crate::api::dto::tournament_dto::{
    CreateTournamentDto, TournamentDetailDto, TournamentListDto, UpdateTournamentDto,
};
use crate::domain::repositories::tournament_repository::{
    TournamentListParams, TournamentRepository,
};
use crate::error::AppError;

pub struct TournamentService {
    tournament_repo: Arc<dyn TournamentRepository>,
}

impl TournamentService {
    pub fn new(tournament_repo: Arc<dyn TournamentRepository>) -> Self {
        Self { tournament_repo }
    }

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        search: Option<String>,
        include_deleted: bool,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<TournamentListDto>, AppError> {
        let params = TournamentListParams {
            page,
            page_size,
            search,
            include_deleted,
            user_id,
            is_superadmin,
        };

        let tournaments = self.tournament_repo.list(params).await?;

        Ok(tournaments
            .into_iter()
            .map(|t| TournamentListDto {
                id: t.id,
                name: t.name,
                started_at: t.started_at,
                ended_at: t.ended_at,
                registration_fee: t.registration_fee,
                shuttle_deposit: t.shuttle_deposit,
                shuttle_price: t.shuttle_price,
                status: t.status,
                created_by: t.created_by,
                created_at: t.created_at,
                updated_at: t.updated_at,
                deleted_at: t.deleted_at,
            })
            .collect())
    }

    pub async fn count(&self, search: Option<String>) -> Result<u64, AppError> {
        self.tournament_repo.count(search.as_deref()).await
    }

    pub async fn find_by_id(&self, id: uuid::Uuid) -> Result<TournamentDetailDto, AppError> {
        let tournament = self.tournament_repo.find_by_id(id).await?;

        Ok(TournamentDetailDto {
            id: tournament.id,
            name: tournament.name,
            started_at: tournament.started_at,
            ended_at: tournament.ended_at,
            registration_fee: tournament.registration_fee,
            shuttle_deposit: tournament.shuttle_deposit,
            shuttle_price: tournament.shuttle_price,
            status: tournament.status,
            created_by: tournament.created_by,
            created_at: tournament.created_at,
            updated_at: tournament.updated_at,
            deleted_at: tournament.deleted_at,
        })
    }

    pub async fn create(&self, dto: CreateTournamentDto) -> Result<TournamentDetailDto, AppError> {
        if dto.name.trim().is_empty() {
            return Err(AppError::TournamentEmptyRequiredField("name"));
        }

        let tournament = self
            .tournament_repo
            .create(
                dto.name,
                dto.started_at,
                dto.ended_at,
                dto.registration_fee,
                dto.shuttle_deposit,
                dto.shuttle_price,
                dto.status,
                dto.created_by,
            )
            .await?;

        Ok(TournamentDetailDto {
            id: tournament.id,
            name: tournament.name,
            started_at: tournament.started_at,
            ended_at: tournament.ended_at,
            registration_fee: tournament.registration_fee,
            shuttle_deposit: tournament.shuttle_deposit,
            shuttle_price: tournament.shuttle_price,
            status: tournament.status,
            created_by: tournament.created_by,
            created_at: tournament.created_at,
            updated_at: tournament.updated_at,
            deleted_at: tournament.deleted_at,
        })
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        dto: UpdateTournamentDto,
    ) -> Result<TournamentDetailDto, AppError> {
        let tournament = self
            .tournament_repo
            .update(
                id,
                dto.name,
                dto.started_at,
                dto.ended_at,
                dto.registration_fee,
                dto.shuttle_deposit,
                dto.shuttle_price,
                dto.status,
            )
            .await?;

        Ok(TournamentDetailDto {
            id: tournament.id,
            name: tournament.name,
            started_at: tournament.started_at,
            ended_at: tournament.ended_at,
            registration_fee: tournament.registration_fee,
            shuttle_deposit: tournament.shuttle_deposit,
            shuttle_price: tournament.shuttle_price,
            status: tournament.status,
            created_by: tournament.created_by,
            created_at: tournament.created_at,
            updated_at: tournament.updated_at,
            deleted_at: tournament.deleted_at,
        })
    }

    pub async fn delete(&self, id: uuid::Uuid) -> Result<(), AppError> {
        self.tournament_repo.delete(id).await
    }

    pub async fn restore(&self, id: uuid::Uuid) -> Result<TournamentDetailDto, AppError> {
        let tournament = self.tournament_repo.restore(id).await?;

        Ok(TournamentDetailDto {
            id: tournament.id,
            name: tournament.name,
            started_at: tournament.started_at,
            ended_at: tournament.ended_at,
            registration_fee: tournament.registration_fee,
            shuttle_deposit: tournament.shuttle_deposit,
            shuttle_price: tournament.shuttle_price,
            status: tournament.status,
            created_by: tournament.created_by,
            created_at: tournament.created_at,
            updated_at: tournament.updated_at,
            deleted_at: tournament.deleted_at,
        })
    }
}
