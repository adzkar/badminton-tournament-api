use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, Order,
    PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::prize_rank::PrizeRank;
use crate::domain::repositories::prize_rank_repository::{
    PrizeRankCreateParams, PrizeRankListParams, PrizeRankRepository, PrizeRankUpdateParams,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::prize_rank;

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
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);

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
        let new_prize_rank = prize_rank::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(params.tournament_id),
            rank: Set(params.rank),
            pair_id: Set(params.pair_id),
            gross_amount: Set(params.gross_amount),
            shuttle_deduction: Set(params.shuttle_deduction),
            net_amount: Set(params.net_amount),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        };

        let result = new_prize_rank
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn update(&self, id: Uuid, params: PrizeRankUpdateParams) -> Result<PrizeRank, AppError> {
        // Find the prize rank first to check if it exists and is not deleted
        let prize_rank_model = prize_rank::Entity::find_by_id(id)
            .filter(prize_rank::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PrizeRankNotFound(id))?;

        let mut prize_rank_active: prize_rank::ActiveModel = prize_rank_model.into_active_model();

        if let Some(rank) = params.rank {
            prize_rank_active.rank = Set(rank);
        }
        if let Some(pair_id) = params.pair_id {
            prize_rank_active.pair_id = Set(pair_id);
        }
        if let Some(gross_amount) = params.gross_amount {
            prize_rank_active.gross_amount = Set(gross_amount);
        }
        if let Some(shuttle_deduction) = params.shuttle_deduction {
            prize_rank_active.shuttle_deduction = Set(shuttle_deduction);
        }
        if let Some(net_amount) = params.net_amount {
            prize_rank_active.net_amount = Set(net_amount);
        }
        prize_rank_active.updated_at = Set(Utc::now().into());

        let result = prize_rank_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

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

    async fn restore(&self, id: Uuid) -> Result<PrizeRank, AppError> {
        let prize_rank_model = prize_rank::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PrizeRankNotFound(id))?;

        if prize_rank_model.deleted_at.is_none() {
            return Err(AppError::PrizeRankNotDeleted(id));
        }

        let mut prize_rank_active: prize_rank::ActiveModel = prize_rank_model.into_active_model();
        prize_rank_active.deleted_at = Set(None);
        prize_rank_active.updated_at = Set(Utc::now().into());
        let result = prize_rank_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }
}
