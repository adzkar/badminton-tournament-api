use std::sync::Arc;

use crate::api::dto::prize_rank_dto::{
    PlayerInfoDto, PrizeRankCreateDto, PrizeRankDto, PrizeRankUpdateDto,
};
use crate::domain::models::prize_rank::PrizeRank;
use crate::domain::repositories::player_pair_repository::PlayerPairRepository;
use crate::domain::repositories::prize_rank_repository::{
    PrizeRankCreateParams, PrizeRankListParams, PrizeRankRepository, PrizeRankUpdateParams,
};
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Clone, Copy)]
pub struct PrizeRankListContext {
    pub page: u64,
    pub page_size: u64,
    pub tournament_id: uuid::Uuid,
    pub include_deleted: bool,
    pub actor: TournamentActor,
}

#[derive(Debug, Clone, Copy)]
pub struct PrizeRankOperationContext {
    pub tournament_id: uuid::Uuid,
    pub actor: TournamentActor,
}

pub struct PrizeRankService {
    prize_rank_repo: Arc<dyn PrizeRankRepository>,
    pair_repo: Arc<dyn PlayerPairRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl PrizeRankService {
    pub fn new(
        prize_rank_repo: Arc<dyn PrizeRankRepository>,
        pair_repo: Arc<dyn PlayerPairRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            prize_rank_repo,
            pair_repo,
            access_policy,
        }
    }

    fn validate_rank(&self, rank: i32) -> Result<(), AppError> {
        if rank < 1 {
            return Err(AppError::PrizeRankInvalidRank);
        }
        Ok(())
    }

    fn validate_gross_amount(&self, amount: i32) -> Result<(), AppError> {
        if amount < 0 {
            return Err(AppError::PrizeRankInvalidGrossAmount);
        }
        Ok(())
    }

    fn validate_shuttle_deduction(&self, deduction: i32) -> Result<(), AppError> {
        if deduction < 0 {
            return Err(AppError::PrizeRankInvalidShuttleDeduction);
        }
        Ok(())
    }

    fn validate_deduction_not_exceeds_gross(
        &self,
        deduction: i32,
        gross: i32,
    ) -> Result<(), AppError> {
        if deduction > gross {
            return Err(AppError::PrizeRankShuttleDeductionExceedsGross);
        }
        Ok(())
    }

    async fn validate_pair_belongs_to_tournament(
        &self,
        pair_id: uuid::Uuid,
        tournament_id: uuid::Uuid,
    ) -> Result<(), AppError> {
        let pair = self
            .pair_repo
            .find_by_id_with_players_including_deleted(pair_id)
            .await?;
        if pair.tournament_id != tournament_id || pair.deleted_at.is_some() {
            return Err(AppError::PlayerPairNotFound(pair_id));
        }
        Ok(())
    }

    async fn check_pair_not_already_has_prize_rank(
        &self,
        tournament_id: uuid::Uuid,
        pair_id: uuid::Uuid,
        exclude_id: Option<uuid::Uuid>,
    ) -> Result<(), AppError> {
        let existing = self
            .prize_rank_repo
            .find_by_pair_id(tournament_id, pair_id)
            .await?;

        if let Some(existing_rank) = existing {
            // If we're updating, allow if it's the same record
            if let Some(exclude) = exclude_id {
                if existing_rank.id == exclude {
                    return Ok(());
                }
            }
            return Err(AppError::PrizeRankPairAlreadyExists);
        }

        Ok(())
    }

    async fn to_dto(&self, prize_rank: PrizeRank) -> Result<PrizeRankDto, AppError> {
        let pair = self
            .pair_repo
            .find_by_id_with_players_including_deleted(prize_rank.pair_id)
            .await?;

        Ok(PrizeRankDto {
            id: prize_rank.id,
            tournament_id: prize_rank.tournament_id,
            rank: prize_rank.rank,
            pair_id: prize_rank.pair_id,
            player1: PlayerInfoDto {
                id: pair.player1_id,
                name: pair.player1_name,
                community: pair.player1_community_name,
            },
            player2: PlayerInfoDto {
                id: pair.player2_id,
                name: pair.player2_name,
                community: pair.player2_community_name,
            },
            gross_amount: prize_rank.gross_amount,
            shuttle_deduction: prize_rank.shuttle_deduction,
            net_amount: prize_rank.net_amount,
            created_at: prize_rank.created_at,
            deleted_at: prize_rank.deleted_at,
        })
    }

    pub async fn list(
        &self,
        context: PrizeRankListContext,
    ) -> Result<(Vec<PrizeRankDto>, u64), AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let params = PrizeRankListParams {
            page: context.page,
            page_size: context.page_size,
            tournament_id: context.tournament_id,
            include_deleted: context.include_deleted,
        };

        let prize_ranks = self.prize_rank_repo.list(params).await?;
        let total = self
            .prize_rank_repo
            .count(context.tournament_id, context.include_deleted)
            .await?;

        let mut dtos = Vec::new();
        for prize_rank in prize_ranks {
            dtos.push(self.to_dto(prize_rank).await?);
        }

        Ok((dtos, total))
    }

    pub async fn get_by_id(
        &self,
        id: uuid::Uuid,
        context: PrizeRankOperationContext,
    ) -> Result<PrizeRankDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let prize_rank = self.prize_rank_repo.find_by_id(id).await?;
        if prize_rank.tournament_id != context.tournament_id {
            return Err(AppError::PrizeRankNotFound(id));
        }

        self.to_dto(prize_rank).await
    }

    pub async fn create(
        &self,
        dto: PrizeRankCreateDto,
        context: PrizeRankOperationContext,
    ) -> Result<PrizeRankDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        // Validate input
        self.validate_rank(dto.rank)?;
        self.validate_gross_amount(dto.gross_amount)?;

        let shuttle_deduction = dto.shuttle_deduction.unwrap_or(0);
        self.validate_shuttle_deduction(shuttle_deduction)?;
        self.validate_deduction_not_exceeds_gross(shuttle_deduction, dto.gross_amount)?;

        // Validate pair belongs to tournament
        self.validate_pair_belongs_to_tournament(dto.pair_id, context.tournament_id)
            .await?;

        // Check pair doesn't already have a prize rank
        self.check_pair_not_already_has_prize_rank(context.tournament_id, dto.pair_id, None)
            .await?;

        let net_amount = dto.gross_amount - shuttle_deduction;

        let params = PrizeRankCreateParams {
            tournament_id: context.tournament_id,
            rank: dto.rank,
            pair_id: dto.pair_id,
            gross_amount: dto.gross_amount,
            shuttle_deduction,
            net_amount,
        };

        let prize_rank = self.prize_rank_repo.create(params).await?;
        self.to_dto(prize_rank).await
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        dto: PrizeRankUpdateDto,
        context: PrizeRankOperationContext,
    ) -> Result<PrizeRankDto, AppError> {
        // After access validation, fetch the existing prize rank to verify its tournament binding
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let existing = self.prize_rank_repo.find_by_id(id).await?;
        if existing.tournament_id != context.tournament_id {
            return Err(AppError::PrizeRankNotFound(id));
        }

        // Validate rank if provided
        if let Some(rank) = dto.rank {
            self.validate_rank(rank)?;
        }

        // Validate amounts if provided
        let effective_gross = dto.gross_amount.unwrap_or(existing.gross_amount);
        let effective_shuttle = dto.shuttle_deduction.unwrap_or(existing.shuttle_deduction);

        if dto.gross_amount.is_some() {
            self.validate_gross_amount(effective_gross)?;
        }

        if dto.shuttle_deduction.is_some() {
            self.validate_shuttle_deduction(effective_shuttle)?;
        }

        self.validate_deduction_not_exceeds_gross(effective_shuttle, effective_gross)?;

        // Validate pair if changing
        if let Some(pair_id) = dto.pair_id {
            if pair_id != existing.pair_id {
                self.validate_pair_belongs_to_tournament(pair_id, context.tournament_id)
                    .await?;
                self.check_pair_not_already_has_prize_rank(
                    context.tournament_id,
                    pair_id,
                    Some(id),
                )
                .await?;
            }
        }

        let net_amount = effective_gross - effective_shuttle;

        let params = PrizeRankUpdateParams {
            rank: dto.rank,
            pair_id: dto.pair_id,
            gross_amount: dto.gross_amount,
            shuttle_deduction: dto.shuttle_deduction,
            net_amount: Some(net_amount),
        };

        let prize_rank = self.prize_rank_repo.update(id, params).await?;
        self.to_dto(prize_rank).await
    }

    pub async fn delete(
        &self,
        id: uuid::Uuid,
        context: PrizeRankOperationContext,
    ) -> Result<(), AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let existing = self
            .prize_rank_repo
            .find_by_id_including_deleted(id)
            .await?;
        if existing.tournament_id != context.tournament_id {
            return Err(AppError::PrizeRankNotFound(id));
        }

        self.prize_rank_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        context: PrizeRankOperationContext,
    ) -> Result<PrizeRankDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let existing = self
            .prize_rank_repo
            .find_by_id_including_deleted(id)
            .await?;
        if existing.tournament_id != context.tournament_id {
            return Err(AppError::PrizeRankNotFound(id));
        }

        let restored = self.prize_rank_repo.restore(id).await?;
        self.to_dto(restored).await
    }
}
