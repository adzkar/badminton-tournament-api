use std::collections::HashMap;
use std::sync::Arc;

use crate::api::dto::prize_rank_dto::{
    PlayerInfoDto, PrizeRankCreateDto, PrizeRankDto, PrizeRankMarkPaidDto, PrizeRankUpdateDto,
};
use crate::domain::models::player_pair::PlayerPairWithPlayers;
use crate::domain::models::prize_rank::{PrizeAmounts, PrizeRank};
use crate::domain::repositories::player_pair_repository::PlayerPairRepository;
use crate::domain::repositories::prize_rank_repository::{
    PrizePayoutParams, PrizeRankCreateParams, PrizeRankListParams, PrizeRankRepository,
    PrizeRankUpdateParams,
};
use crate::domain::repositories::tournament_prize_repository::TournamentPrizeRepository;
use crate::error::AppError;
use crate::services::billing_service::{BillingOperationContext, BillingService};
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

impl PrizeRankOperationContext {
    fn billing(self) -> BillingOperationContext {
        BillingOperationContext {
            tournament_id: self.tournament_id,
            actor: self.actor,
        }
    }
}

/// Prize-rank placement with system-calculated money (ADR-0011, ADR-0012,
/// ADR-0014).
///
/// Admins choose rank and pair. `gross_amount` comes from the tournament's
/// configuration for the rank, and `shuttle_deduction` is the pair's unsettled
/// shuttle usage from billing, capped at gross. Reads recompute these values
/// live for unpaid rows; the stored columns are the snapshot taken at the last
/// write, and the frozen payout once the row is marked as paid.
pub struct PrizeRankService {
    prize_rank_repo: Arc<dyn PrizeRankRepository>,
    prize_config_repo: Arc<dyn TournamentPrizeRepository>,
    pair_repo: Arc<dyn PlayerPairRepository>,
    billing_service: Arc<BillingService>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl PrizeRankService {
    pub fn new(
        prize_rank_repo: Arc<dyn PrizeRankRepository>,
        prize_config_repo: Arc<dyn TournamentPrizeRepository>,
        pair_repo: Arc<dyn PlayerPairRepository>,
        billing_service: Arc<BillingService>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            prize_rank_repo,
            prize_config_repo,
            pair_repo,
            billing_service,
            access_policy,
        }
    }

    fn validate_rank(&self, rank: i32) -> Result<(), AppError> {
        if rank < 1 {
            return Err(AppError::PrizeRankInvalidRank);
        }
        Ok(())
    }

    async fn live_pair_in_tournament(
        &self,
        pair_id: uuid::Uuid,
        tournament_id: uuid::Uuid,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        let pair = self
            .pair_repo
            .find_by_id_with_players_including_deleted(pair_id)
            .await?;
        if pair.tournament_id != tournament_id || pair.deleted_at.is_some() {
            return Err(AppError::PlayerPairNotFound(pair_id));
        }
        Ok(pair)
    }

    async fn check_pair_not_already_has_prize_rank(
        &self,
        tournament_id: uuid::Uuid,
        pair_id: uuid::Uuid,
        exclude_id: Option<uuid::Uuid>,
    ) -> Result<(), AppError> {
        // Friendly pre-check; uq_prize_rank_live_tournament_pair is the guarantee.
        let existing = self
            .prize_rank_repo
            .find_by_pair_id(tournament_id, pair_id)
            .await?;

        if let Some(existing_rank) = existing {
            if Some(existing_rank.id) == exclude_id {
                return Ok(());
            }
            return Err(AppError::PrizeRankPairAlreadyExists);
        }

        Ok(())
    }

    /// Unsettled shuttle usage of one pair: the sum of both players' own
    /// `max(usage_cost - shuttle_paid, 0)`, with no netting between partners.
    async fn pair_unsettled_usage(
        &self,
        context: PrizeRankOperationContext,
        pair: &PlayerPairWithPlayers,
    ) -> Result<i64, AppError> {
        let unsettled = self
            .billing_service
            .unsettled_shuttle_usage_by_player(
                context.billing(),
                &[pair.player1_id, pair.player2_id],
            )
            .await?;
        Ok(sum_pair_unsettled(&unsettled, pair))
    }

    /// Build response DTOs with live-calculated amounts.
    ///
    /// A paid row shows its frozen payout. An unpaid row whose rank has a live
    /// configuration shows the configured gross and the current unsettled
    /// shuttle usage. A row without one (legacy data, or a soft-deleted row
    /// whose configuration is gone) shows its stored snapshot.
    async fn to_dtos(
        &self,
        context: PrizeRankOperationContext,
        prize_ranks: Vec<PrizeRank>,
    ) -> Result<Vec<PrizeRankDto>, AppError> {
        let mut rows = Vec::with_capacity(prize_ranks.len());
        for prize_rank in prize_ranks {
            let pair = self
                .pair_repo
                .find_by_id_with_players_including_deleted(prize_rank.pair_id)
                .await?;
            rows.push((prize_rank, pair));
        }
        if rows.is_empty() {
            return Ok(Vec::new());
        }

        let configured_amounts: HashMap<i32, i32> = self
            .prize_config_repo
            .list(context.tournament_id, false)
            .await?
            .into_iter()
            .map(|config| (config.rank, config.amount))
            .collect();
        let player_ids: Vec<uuid::Uuid> = rows
            .iter()
            .flat_map(|(_, pair)| [pair.player1_id, pair.player2_id])
            .collect();
        let unsettled = self
            .billing_service
            .unsettled_shuttle_usage_by_player(context.billing(), &player_ids)
            .await?;

        Ok(rows
            .into_iter()
            .map(|(prize_rank, pair)| {
                let amounts = match configured_amounts.get(&prize_rank.rank) {
                    Some(amount) if !prize_rank.is_paid() => {
                        PrizeAmounts::calculate(*amount, sum_pair_unsettled(&unsettled, &pair))
                    }
                    _ => prize_rank.stored_amounts(),
                };
                to_dto(prize_rank, pair, amounts)
            })
            .collect())
    }

    async fn to_single_dto(
        &self,
        context: PrizeRankOperationContext,
        prize_rank: PrizeRank,
    ) -> Result<PrizeRankDto, AppError> {
        self.to_dtos(context, vec![prize_rank])
            .await?
            .pop()
            .ok_or(AppError::Database)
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

        let dtos = self
            .to_dtos(
                PrizeRankOperationContext {
                    tournament_id: context.tournament_id,
                    actor: context.actor,
                },
                prize_ranks,
            )
            .await?;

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

        self.to_single_dto(context, prize_rank).await
    }

    pub async fn create(
        &self,
        dto: PrizeRankCreateDto,
        context: PrizeRankOperationContext,
    ) -> Result<PrizeRankDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        self.validate_rank(dto.rank)?;
        let pair = self
            .live_pair_in_tournament(dto.pair_id, context.tournament_id)
            .await?;
        self.check_pair_not_already_has_prize_rank(context.tournament_id, dto.pair_id, None)
            .await?;
        let pair_unsettled_usage = self.pair_unsettled_usage(context, &pair).await?;

        let prize_rank = self
            .prize_rank_repo
            .create(PrizeRankCreateParams {
                tournament_id: context.tournament_id,
                rank: dto.rank,
                pair_id: dto.pair_id,
                pair_unsettled_usage,
            })
            .await?;
        self.to_single_dto(context, prize_rank).await
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        dto: PrizeRankUpdateDto,
        context: PrizeRankOperationContext,
    ) -> Result<PrizeRankDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let existing = self.prize_rank_repo.find_by_id(id).await?;
        if existing.tournament_id != context.tournament_id {
            return Err(AppError::PrizeRankNotFound(id));
        }
        // Friendly pre-check; the repository re-checks under the row lock.
        if existing.is_paid() {
            return Err(AppError::PrizeRankPaid(id));
        }

        if let Some(rank) = dto.rank {
            self.validate_rank(rank)?;
        }

        let effective_pair_id = dto.pair_id.unwrap_or(existing.pair_id);
        let pair = if effective_pair_id != existing.pair_id {
            let pair = self
                .live_pair_in_tournament(effective_pair_id, context.tournament_id)
                .await?;
            self.check_pair_not_already_has_prize_rank(
                context.tournament_id,
                effective_pair_id,
                Some(id),
            )
            .await?;
            pair
        } else {
            self.pair_repo
                .find_by_id_with_players_including_deleted(effective_pair_id)
                .await?
        };
        let pair_unsettled_usage = self.pair_unsettled_usage(context, &pair).await?;

        let prize_rank = self
            .prize_rank_repo
            .update(
                id,
                PrizeRankUpdateParams {
                    rank: dto.rank,
                    pair_id: dto.pair_id,
                    pair_unsettled_usage,
                },
            )
            .await?;
        self.to_single_dto(context, prize_rank).await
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

        let pair = self
            .pair_repo
            .find_by_id_with_players_including_deleted(existing.pair_id)
            .await?;
        let pair_unsettled_usage = self.pair_unsettled_usage(context, &pair).await?;

        let restored = self
            .prize_rank_repo
            .restore(id, pair_unsettled_usage)
            .await?;
        self.to_single_dto(context, restored).await
    }

    /// Freeze the prize money and write the payout ledger rows (ADR-0014).
    pub async fn mark_paid(
        &self,
        id: uuid::Uuid,
        dto: PrizeRankMarkPaidDto,
        context: PrizeRankOperationContext,
    ) -> Result<PrizeRankDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;
        validate_payment_method(&dto.payment_method)?;
        let actor_id = context.actor.user_id.ok_or(AppError::Unauthorized)?;

        let paid = self
            .prize_rank_repo
            .mark_paid(
                id,
                PrizePayoutParams {
                    tournament_id: context.tournament_id,
                    actor_id,
                    payment_method: dto.payment_method,
                    transacted_at: chrono::Utc::now().date_naive(),
                },
            )
            .await?;
        self.to_single_dto(context, paid).await
    }

    /// Soft-delete the payout ledger rows and unlock the prize rank (ADR-0014).
    pub async fn void_payout(
        &self,
        id: uuid::Uuid,
        context: PrizeRankOperationContext,
    ) -> Result<PrizeRankDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;
        let actor_id = context.actor.user_id.ok_or(AppError::Unauthorized)?;

        let voided = self
            .prize_rank_repo
            .void_payout(id, context.tournament_id, actor_id)
            .await?;
        self.to_single_dto(context, voided).await
    }
}

fn validate_payment_method(payment_method: &str) -> Result<(), AppError> {
    match payment_method {
        "transfer" | "cash" => Ok(()),
        _ => Err(AppError::TransactionInvalidPaymentMethod(
            payment_method.to_string(),
        )),
    }
}

fn sum_pair_unsettled(unsettled: &HashMap<uuid::Uuid, i64>, pair: &PlayerPairWithPlayers) -> i64 {
    let of = |player_id| unsettled.get(&player_id).copied().unwrap_or(0);
    of(pair.player1_id) + of(pair.player2_id)
}

fn to_dto(
    prize_rank: PrizeRank,
    pair: PlayerPairWithPlayers,
    amounts: PrizeAmounts,
) -> PrizeRankDto {
    PrizeRankDto {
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
        gross_amount: amounts.gross_amount,
        shuttle_deduction: amounts.shuttle_deduction,
        net_amount: amounts.net_amount,
        paid_at: prize_rank.paid_at,
        paid_by: prize_rank.paid_by,
        voided_at: prize_rank.voided_at,
        voided_by: prize_rank.voided_by,
        created_at: prize_rank.created_at,
        deleted_at: prize_rank.deleted_at,
    }
}
