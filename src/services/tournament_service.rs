use std::sync::Arc;

use crate::api::dto::public_dto::PublicTournamentDto;
use crate::api::dto::tournament_dto::{CreateTournamentDto, TournamentDto, UpdateTournamentDto};
use crate::domain::repositories::tournament_repository::{
    TournamentCreateParams, TournamentListParams, TournamentRepository, TournamentUpdateParams,
};
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Debug, Clone)]
pub struct TournamentListContext {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub user_id: Option<uuid::Uuid>,
    pub is_superadmin: bool,
}

pub struct TournamentService {
    tournament_repo: Arc<dyn TournamentRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl TournamentService {
    pub fn new(
        tournament_repo: Arc<dyn TournamentRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            tournament_repo,
            access_policy,
        }
    }

    pub async fn list(
        &self,
        context: TournamentListContext,
    ) -> Result<Vec<TournamentDto>, AppError> {
        let params = TournamentListParams {
            page: context.page,
            page_size: context.page_size,
            search: context.search,
            include_deleted: context.include_deleted,
            user_id: context.user_id,
            is_superadmin: context.is_superadmin,
        };

        let tournaments = self.tournament_repo.list(params).await?;

        Ok(tournaments
            .into_iter()
            .map(|t| TournamentDto {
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

    pub async fn count(
        &self,
        search: Option<String>,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<u64, AppError> {
        self.tournament_repo
            .count(search.as_deref(), user_id, is_superadmin, include_deleted)
            .await
    }

    /// Find an active tournament for the intentional public viewer surface.
    pub async fn find_public_by_id(&self, id: uuid::Uuid) -> Result<PublicTournamentDto, AppError> {
        let tournament = self.tournament_repo.find_by_id(id).await?;

        Ok(PublicTournamentDto {
            id: tournament.id,
            name: tournament.name,
            started_at: tournament.started_at,
            ended_at: tournament.ended_at,
            status: tournament.status,
        })
    }

    pub async fn find_by_id(
        &self,
        id: uuid::Uuid,
        actor: TournamentActor,
    ) -> Result<TournamentDto, AppError> {
        self.access_policy.require_access(actor, id).await?;
        let tournament = self.tournament_repo.find_by_id(id).await?;

        Ok(TournamentDto {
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

    pub async fn create(
        &self,
        dto: CreateTournamentDto,
        created_by: uuid::Uuid,
    ) -> Result<TournamentDto, AppError> {
        if dto.name.trim().is_empty() {
            return Err(AppError::TournamentEmptyRequiredField("name"));
        }

        let create_params = TournamentCreateParams {
            name: dto.name,
            started_at: dto.started_at,
            ended_at: dto.ended_at,
            registration_fee: dto.registration_fee,
            shuttle_deposit: dto.shuttle_deposit,
            shuttle_price: dto.shuttle_price,
            status: dto.status,
            created_by: Some(created_by),
        };

        let tournament = self.tournament_repo.create(create_params).await?;

        Ok(TournamentDto {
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
    ) -> Result<TournamentDto, AppError> {
        let update_params = TournamentUpdateParams {
            id,
            name: dto.name,
            started_at: dto.started_at,
            ended_at: dto.ended_at,
            registration_fee: dto.registration_fee,
            shuttle_deposit: dto.shuttle_deposit,
            shuttle_price: dto.shuttle_price,
            status: dto.status,
        };

        let tournament = self.tournament_repo.update(update_params).await?;

        Ok(TournamentDto {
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

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<TournamentDto, AppError> {
        if !is_superadmin {
            return Err(AppError::Forbidden);
        }
        self.access_policy
            .require_access(
                TournamentActor {
                    user_id,
                    is_superadmin,
                },
                id,
            )
            .await?;
        let tournament = self.tournament_repo.restore(id).await?;

        Ok(TournamentDto {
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
