use std::sync::Arc;

use crate::api::dto::tournament_prize_dto::{
    TournamentPrizeCreateDto, TournamentPrizeDto, TournamentPrizeUpdateDto,
};
use crate::domain::models::tournament_prize::TournamentPrize;
use crate::domain::repositories::tournament_prize_repository::{
    TournamentPrizeCreateParams, TournamentPrizeRepository, TournamentPrizeUpdateParams,
};
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Debug, Clone, Copy)]
pub struct TournamentPrizeOperationContext {
    pub tournament_id: uuid::Uuid,
    pub actor: TournamentActor,
}

/// Per-tournament, per-rank prize configuration (ADR-0011, ADR-0012).
pub struct TournamentPrizeService {
    repo: Arc<dyn TournamentPrizeRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl TournamentPrizeService {
    pub fn new(
        repo: Arc<dyn TournamentPrizeRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            repo,
            access_policy,
        }
    }

    fn validate_amount(amount: i32) -> Result<(), AppError> {
        if amount < 0 {
            return Err(AppError::TournamentPrizeInvalidAmount);
        }
        Ok(())
    }

    fn validate_max_pairs(max_pairs: i32) -> Result<(), AppError> {
        if max_pairs < 1 {
            return Err(AppError::TournamentPrizeInvalidMaxPairs);
        }
        Ok(())
    }

    async fn authorize(
        &self,
        id: uuid::Uuid,
        context: TournamentPrizeOperationContext,
        include_deleted: bool,
    ) -> Result<TournamentPrize, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;
        let config = if include_deleted {
            self.repo.find_by_id_including_deleted(id).await?
        } else {
            self.repo.find_by_id(id).await?
        };
        if config.tournament_id != context.tournament_id {
            return Err(AppError::TournamentPrizeNotFound(id));
        }
        Ok(config)
    }

    pub async fn list(
        &self,
        context: TournamentPrizeOperationContext,
        include_deleted: bool,
    ) -> Result<Vec<TournamentPrizeDto>, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;
        Ok(self
            .repo
            .list(context.tournament_id, include_deleted)
            .await?
            .into_iter()
            .map(to_dto)
            .collect())
    }

    pub async fn get_by_id(
        &self,
        id: uuid::Uuid,
        context: TournamentPrizeOperationContext,
    ) -> Result<TournamentPrizeDto, AppError> {
        Ok(to_dto(self.authorize(id, context, false).await?))
    }

    pub async fn create(
        &self,
        dto: TournamentPrizeCreateDto,
        context: TournamentPrizeOperationContext,
    ) -> Result<TournamentPrizeDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;
        if dto.rank < 1 {
            return Err(AppError::TournamentPrizeInvalidRank);
        }
        Self::validate_amount(dto.amount)?;
        Self::validate_max_pairs(dto.max_pairs)?;

        let config = self
            .repo
            .create(TournamentPrizeCreateParams {
                tournament_id: context.tournament_id,
                rank: dto.rank,
                amount: dto.amount,
                max_pairs: dto.max_pairs,
            })
            .await?;
        Ok(to_dto(config))
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        dto: TournamentPrizeUpdateDto,
        context: TournamentPrizeOperationContext,
    ) -> Result<TournamentPrizeDto, AppError> {
        self.authorize(id, context, false).await?;
        if let Some(amount) = dto.amount {
            Self::validate_amount(amount)?;
        }
        if let Some(max_pairs) = dto.max_pairs {
            Self::validate_max_pairs(max_pairs)?;
        }

        let config = self
            .repo
            .update(
                id,
                TournamentPrizeUpdateParams {
                    amount: dto.amount,
                    max_pairs: dto.max_pairs,
                },
            )
            .await?;
        Ok(to_dto(config))
    }

    pub async fn delete(
        &self,
        id: uuid::Uuid,
        context: TournamentPrizeOperationContext,
    ) -> Result<(), AppError> {
        self.authorize(id, context, true).await?;
        self.repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        context: TournamentPrizeOperationContext,
    ) -> Result<TournamentPrizeDto, AppError> {
        self.authorize(id, context, true).await?;
        Ok(to_dto(self.repo.restore(id).await?))
    }
}

fn to_dto(config: TournamentPrize) -> TournamentPrizeDto {
    TournamentPrizeDto {
        id: config.id,
        tournament_id: config.tournament_id,
        rank: config.rank,
        amount: config.amount,
        max_pairs: config.max_pairs,
        created_at: config.created_at,
        updated_at: config.updated_at,
        deleted_at: config.deleted_at,
    }
}
