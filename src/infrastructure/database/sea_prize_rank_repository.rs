use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
    TransactionTrait,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::prize_rank::{PrizeAmounts, PrizeRank};
use crate::domain::pagination;
use crate::domain::repositories::prize_rank_repository::{
    PrizeRankCreateParams, PrizeRankListParams, PrizeRankRepository, PrizeRankUpdateParams,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::prize_rank;
use crate::infrastructure::database::sea_tournament_prize_repository::{
    count_live_prize_ranks_at_rank, lock_live_prize_config,
};

/// Lock the rank configuration and check that one more live prize rank fits.
/// Returns the calculated amounts for the configured rank.
async fn reserve_rank_slot(
    connection: &impl ConnectionTrait,
    tournament_id: Uuid,
    rank: i32,
    exclude_id: Option<Uuid>,
    pair_shuttle_outstanding: i64,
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
    Ok(PrizeAmounts::calculate(
        config.amount,
        pair_shuttle_outstanding,
    ))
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
            params.pair_shuttle_outstanding,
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

        let effective_rank = params.rank.unwrap_or(prize_rank_model.rank);
        // The row being updated already occupies a slot at its current rank.
        let amounts = reserve_rank_slot(
            &txn,
            prize_rank_model.tournament_id,
            effective_rank,
            Some(id),
            params.pair_shuttle_outstanding,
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
        // Check if prize rank exists and is not already deleted
        let prize_rank_model = prize_rank::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PrizeRankNotFound(id))?;

        if prize_rank_model.deleted_at.is_some() {
            return Err(AppError::PrizeRankAlreadyDeleted(id));
        }

        let mut prize_rank_active: prize_rank::ActiveModel = prize_rank_model.into_active_model();
        prize_rank_active.deleted_at = Set(Some(Utc::now().into()));
        prize_rank_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(
        &self,
        id: Uuid,
        pair_shuttle_outstanding: i64,
    ) -> Result<PrizeRank, AppError> {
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

        let amounts = reserve_rank_slot(
            &txn,
            prize_rank_model.tournament_id,
            prize_rank_model.rank,
            Some(id),
            pair_shuttle_outstanding,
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
}
