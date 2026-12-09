use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
    TransactionTrait,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::prize_rank::{PrizeAmounts, PrizePayoutPlan, PrizeRank};
use crate::domain::models::shuttle_account::{ShuttleAccount, SHUTTLE_DEPOSIT_TYPE};
use crate::domain::pagination;
use crate::domain::repositories::prize_rank_repository::{
    PrizePayoutParams, PrizeRankCreateParams, PrizeRankListParams, PrizeRankRepository,
    PrizeRankUpdateParams,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::{
    player_pairs, prize_rank, tournaments, transaction,
};
use crate::infrastructure::database::sea_match_repository::sum_shuttles_used_by_player_ids;
use crate::infrastructure::database::sea_tournament_prize_repository::{
    count_live_prize_ranks_at_rank, lock_live_prize_config,
};
use crate::infrastructure::database::sea_transaction_repository::sum_positive_amounts_by_player_and_type;

/// Ledger type of prize payouts (money out).
const PRIZE_PAYOUT_TYPE: i16 = 4;

/// Lock the rank configuration and check that one more live prize rank fits.
/// Returns the calculated amounts for the configured rank.
async fn reserve_rank_slot(
    connection: &impl ConnectionTrait,
    tournament_id: Uuid,
    rank: i32,
    exclude_id: Option<Uuid>,
    pair_unsettled_usage: i64,
) -> Result<PrizeAmounts, AppError> {
    let config = lock_live_prize_config(connection, tournament_id, rank)
        .await?
        .ok_or(AppError::PrizeRankNotConfigured(rank))?;
    let assigned =
        count_live_prize_ranks_at_rank(connection, tournament_id, rank, exclude_id).await?;
    if assigned >= config.max_pairs as u64 {
        return Err(AppError::PrizeRankRankFull {
            rank,
            max_pairs: config.max_pairs,
        });
    }
    Ok(PrizeAmounts::calculate(config.amount, pair_unsettled_usage))
}

/// Lock a prize rank row of the tournament for the rest of the transaction.
async fn lock_prize_rank(
    connection: &impl ConnectionTrait,
    id: Uuid,
    tournament_id: Uuid,
    include_deleted: bool,
) -> Result<prize_rank::Model, AppError> {
    let mut query = prize_rank::Entity::find_by_id(id)
        .filter(prize_rank::Column::TournamentId.eq(tournament_id));
    if !include_deleted {
        query = query.filter(prize_rank::Column::DeletedAt.is_null());
    }
    query
        .lock_exclusive()
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::PrizeRankNotFound(id))
}

fn reject_paid(model: &prize_rank::Model) -> Result<(), AppError> {
    if model.paid_at.is_some() {
        return Err(AppError::PrizeRankPaid(model.id));
    }
    Ok(())
}

/// Recompute the payout from in-transaction reads: the locked rank amount and
/// each player's unsettled shuttle usage from the live ledger (ADR-0014).
async fn plan_payout(
    connection: &impl ConnectionTrait,
    model: &prize_rank::Model,
) -> Result<(PrizePayoutPlan, [Uuid; 2]), AppError> {
    let config = lock_live_prize_config(connection, model.tournament_id, model.rank)
        .await?
        .ok_or(AppError::PrizeRankNotConfigured(model.rank))?;
    let pair = player_pairs::Entity::find_by_id(model.pair_id)
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::PlayerPairNotFound(model.pair_id))?;
    let tournament = tournaments::Entity::find_by_id(model.tournament_id)
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::TournamentNotFound(model.tournament_id))?;

    let players = [pair.player1_id, pair.player2_id];
    let type_totals =
        sum_positive_amounts_by_player_and_type(connection, &players, model.tournament_id).await?;
    let shuttles =
        sum_shuttles_used_by_player_ids(connection, &players, model.tournament_id).await?;
    let unsettled = |player_id: Uuid| {
        ShuttleAccount::from_type_totals(
            type_totals.get(&player_id),
            shuttles.get(&player_id).copied().unwrap_or(0),
            i64::from(tournament.shuttle_price),
        )
        .unsettled_usage()
    };
    let plan = PrizePayoutPlan::new(config.amount, unsettled(players[0]), unsettled(players[1]));
    Ok((plan, players))
}

pub struct SeaPrizeRankRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaPrizeRankRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn to_domain(model: prize_rank::Model) -> PrizeRank {
        PrizeRank {
            id: model.id,
            tournament_id: model.tournament_id,
            rank: model.rank,
            pair_id: model.pair_id,
            gross_amount: model.gross_amount,
            shuttle_deduction: model.shuttle_deduction,
            net_amount: model.net_amount,
            created_at: model.created_at.to_utc(),
            updated_at: model.updated_at.to_utc(),
            deleted_at: model.deleted_at.map(|dt| dt.to_utc()),
            paid_at: model.paid_at.map(|dt| dt.to_utc()),
            paid_by: model.paid_by,
            voided_at: model.voided_at.map(|dt| dt.to_utc()),
            voided_by: model.voided_by,
        }
    }
}

#[async_trait]
impl PrizeRankRepository for SeaPrizeRankRepository {
    async fn list(&self, params: PrizeRankListParams) -> Result<Vec<PrizeRank>, AppError> {
        let (page, page_size) = pagination::normalize(params.page, params.page_size);

        let mut query = prize_rank::Entity::find()
            .filter(prize_rank::Column::TournamentId.eq(params.tournament_id));

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(prize_rank::Column::DeletedAt.is_null());
        }

        let results = query
            .order_by(prize_rank::Column::Rank, Order::Asc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn count(&self, tournament_id: Uuid, include_deleted: bool) -> Result<u64, AppError> {
        let mut query =
            prize_rank::Entity::find().filter(prize_rank::Column::TournamentId.eq(tournament_id));

        // Apply soft delete filter (consistent with list default behavior)
        if !include_deleted {
            query = query.filter(prize_rank::Column::DeletedAt.is_null());
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<PrizeRank, AppError> {
        let result = prize_rank::Entity::find_by_id(id)
            .filter(prize_rank::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PrizeRankNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<PrizeRank, AppError> {
        let result = prize_rank::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PrizeRankNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn find_by_pair_id(
        &self,
        tournament_id: Uuid,
        pair_id: Uuid,
    ) -> Result<Option<PrizeRank>, AppError> {
        let result = prize_rank::Entity::find()
            .filter(prize_rank::Column::TournamentId.eq(tournament_id))
            .filter(prize_rank::Column::PairId.eq(pair_id))
            .filter(prize_rank::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(result.map(Self::to_domain))
    }

    async fn create(&self, params: PrizeRankCreateParams) -> Result<PrizeRank, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        let amounts = reserve_rank_slot(
            &txn,
            params.tournament_id,
            params.rank,
            None,
            params.pair_unsettled_usage,
        )
        .await?;

        let now = Utc::now();
        let new_prize_rank = prize_rank::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(params.tournament_id),
            rank: Set(params.rank),
            pair_id: Set(params.pair_id),
            gross_amount: Set(amounts.gross_amount),
            shuttle_deduction: Set(amounts.shuttle_deduction),
            net_amount: Set(amounts.net_amount),
            created_at: Set(now.into()),
            updated_at: Set(now.into()),
            deleted_at: Set(None),
            paid_at: Set(None),
            paid_by: Set(None),
            voided_at: Set(None),
            voided_by: Set(None),
        };

        // A live row for the same pair fails on uq_prize_rank_live_tournament_pair.
        let result = new_prize_rank
            .insert(&txn)
            .await
            .map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn update(&self, id: Uuid, params: PrizeRankUpdateParams) -> Result<PrizeRank, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        let prize_rank_model = prize_rank::Entity::find_by_id(id)
            .filter(prize_rank::Column::DeletedAt.is_null())
            .lock_exclusive()
            .one(&txn)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PrizeRankNotFound(id))?;
        reject_paid(&prize_rank_model)?;

        let effective_rank = params.rank.unwrap_or(prize_rank_model.rank);
        // The row being updated already occupies a slot at its current rank.
        let amounts = reserve_rank_slot(
            &txn,
            prize_rank_model.tournament_id,
            effective_rank,
            Some(id),
            params.pair_unsettled_usage,
        )
        .await?;

        let mut prize_rank_active: prize_rank::ActiveModel = prize_rank_model.into_active_model();
        prize_rank_active.rank = Set(effective_rank);
        if let Some(pair_id) = params.pair_id {
            prize_rank_active.pair_id = Set(pair_id);
        }
        prize_rank_active.gross_amount = Set(amounts.gross_amount);
        prize_rank_active.shuttle_deduction = Set(amounts.shuttle_deduction);
        prize_rank_active.net_amount = Set(amounts.net_amount);
        prize_rank_active.updated_at = Set(Utc::now().into());

        let result = prize_rank_active
            .update(&txn)
            .await
            .map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        let prize_rank_model = prize_rank::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PrizeRankNotFound(id))?;

        if prize_rank_model.deleted_at.is_some() {
            return Err(AppError::PrizeRankAlreadyDeleted(id));
        }
        reject_paid(&prize_rank_model)?;

        let mut prize_rank_active: prize_rank::ActiveModel = prize_rank_model.into_active_model();
        prize_rank_active.deleted_at = Set(Some(Utc::now().into()));
        prize_rank_active
            .update(&txn)
            .await
            .map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid, pair_unsettled_usage: i64) -> Result<PrizeRank, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        let prize_rank_model = prize_rank::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PrizeRankNotFound(id))?;

        if prize_rank_model.deleted_at.is_none() {
            return Err(AppError::PrizeRankNotDeleted(id));
        }
        reject_paid(&prize_rank_model)?;

        let amounts = reserve_rank_slot(
            &txn,
            prize_rank_model.tournament_id,
            prize_rank_model.rank,
            Some(id),
            pair_unsettled_usage,
        )
        .await?;

        let mut prize_rank_active: prize_rank::ActiveModel = prize_rank_model.into_active_model();
        prize_rank_active.deleted_at = Set(None);
        prize_rank_active.gross_amount = Set(amounts.gross_amount);
        prize_rank_active.shuttle_deduction = Set(amounts.shuttle_deduction);
        prize_rank_active.net_amount = Set(amounts.net_amount);
        prize_rank_active.updated_at = Set(Utc::now().into());
        // A live row for the same pair fails on uq_prize_rank_live_tournament_pair.
        let result = prize_rank_active
            .update(&txn)
            .await
            .map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn mark_paid(&self, id: Uuid, params: PrizePayoutParams) -> Result<PrizeRank, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        // Concurrent mark-paid and void calls queue on this lock; the loser
        // sees `paid_at` already set.
        let model = lock_prize_rank(&txn, id, params.tournament_id, false).await?;
        if model.paid_at.is_some() {
            return Err(AppError::PrizeRankAlreadyPaid(id));
        }
        let (plan, [player1_id, player2_id]) = plan_payout(&txn, &model).await?;

        let now = Utc::now();
        let notes = |what: &str| {
            Some(format!(
                "{what} for prize rank {} (rank {})",
                id, model.rank
            ))
        };
        let rows = [
            (
                player1_id,
                PRIZE_PAYOUT_TYPE,
                -plan.player1_payout,
                "Prize payout",
            ),
            (
                player2_id,
                PRIZE_PAYOUT_TYPE,
                -plan.player2_payout,
                "Prize payout",
            ),
            (
                player1_id,
                SHUTTLE_DEPOSIT_TYPE,
                plan.player1_deduction,
                "Shuttle usage deducted",
            ),
            (
                player2_id,
                SHUTTLE_DEPOSIT_TYPE,
                plan.player2_deduction,
                "Shuttle usage deducted",
            ),
        ];
        for (player_id, transaction_type, amount, what) in rows {
            if amount == 0 {
                continue;
            }
            transaction::ActiveModel {
                id: Set(Uuid::new_v4()),
                tournament_id: Set(model.tournament_id),
                player_id: Set(player_id),
                transaction_type: Set(transaction_type),
                payment_method: Set(params.payment_method.clone()),
                amount: Set(amount),
                notes: Set(notes(what)),
                transacted_at: Set(params.transacted_at),
                created_by: Set(params.actor_id),
                created_at: Set(now.into()),
                updated_at: Set(now.into()),
                deleted_at: Set(None),
                prize_rank_id: Set(Some(id)),
            }
            .insert(&txn)
            .await
            .map_err(AppError::from_db_err)?;
        }

        let mut active = model.into_active_model();
        active.gross_amount = Set(plan.amounts.gross_amount);
        active.shuttle_deduction = Set(plan.amounts.shuttle_deduction);
        active.net_amount = Set(plan.amounts.net_amount);
        active.paid_at = Set(Some(now.into()));
        active.paid_by = Set(Some(params.actor_id));
        active.voided_at = Set(None);
        active.voided_by = Set(None);
        active.updated_at = Set(now.into());
        let result = active.update(&txn).await.map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn void_payout(
        &self,
        id: Uuid,
        tournament_id: Uuid,
        actor_id: Uuid,
    ) -> Result<PrizeRank, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        let model = lock_prize_rank(&txn, id, tournament_id, false).await?;
        if model.paid_at.is_none() {
            return Err(AppError::PrizeRankNotPaid(id));
        }

        let now = Utc::now();
        transaction::Entity::update_many()
            .col_expr(
                transaction::Column::DeletedAt,
                sea_orm::sea_query::Expr::value(sea_orm::Value::from(chrono::DateTime::<
                    chrono::FixedOffset,
                >::from(now))),
            )
            .col_expr(
                transaction::Column::UpdatedAt,
                sea_orm::sea_query::Expr::value(sea_orm::Value::from(chrono::DateTime::<
                    chrono::FixedOffset,
                >::from(now))),
            )
            .filter(transaction::Column::PrizeRankId.eq(id))
            .filter(transaction::Column::DeletedAt.is_null())
            .exec(&txn)
            .await
            .map_err(AppError::from_db_err)?;

        let mut active = model.into_active_model();
        active.paid_at = Set(None);
        active.paid_by = Set(None);
        active.voided_at = Set(Some(now.into()));
        active.voided_by = Set(Some(actor_id));
        active.updated_at = Set(now.into());
        let result = active.update(&txn).await.map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }
}
