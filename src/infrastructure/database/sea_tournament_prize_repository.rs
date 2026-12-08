use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
    TransactionTrait,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::tournament_prize::TournamentPrize;
use crate::domain::repositories::tournament_prize_repository::{
    TournamentPrizeCreateParams, TournamentPrizeRepository, TournamentPrizeUpdateParams,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::{prize_rank, tournament_prize};

/// Lock the live prize configuration row for `(tournament_id, rank)` with
/// `SELECT ... FOR UPDATE` inside an existing transaction.
///
/// Every writer that changes how many live prize ranks hold a rank, or that
/// changes the configuration bounding that count, takes this lock first, so
/// the count check and the write are serialized per tournament rank.
pub(crate) async fn lock_live_prize_config(
    connection: &impl ConnectionTrait,
    tournament_id: Uuid,
    rank: i32,
) -> Result<Option<tournament_prize::Model>, AppError> {
    tournament_prize::Entity::find()
        .filter(tournament_prize::Column::TournamentId.eq(tournament_id))
        .filter(tournament_prize::Column::Rank.eq(rank))
        .filter(tournament_prize::Column::DeletedAt.is_null())
        .lock_exclusive()
        .one(connection)
        .await
        .map_err(AppError::from_db_err)
}

/// Count live prize ranks at `(tournament_id, rank)`, optionally excluding one row.
pub(crate) async fn count_live_prize_ranks_at_rank(
    connection: &impl ConnectionTrait,
    tournament_id: Uuid,
    rank: i32,
    exclude_id: Option<Uuid>,
) -> Result<u64, AppError> {
    let mut query = prize_rank::Entity::find()
        .filter(prize_rank::Column::TournamentId.eq(tournament_id))
        .filter(prize_rank::Column::Rank.eq(rank))
        .filter(prize_rank::Column::DeletedAt.is_null());
    if let Some(exclude_id) = exclude_id {
        query = query.filter(prize_rank::Column::Id.ne(exclude_id));
    }
    query.count(connection).await.map_err(AppError::from_db_err)
}

pub struct SeaTournamentPrizeRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaTournamentPrizeRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    pub(crate) fn to_domain(model: tournament_prize::Model) -> TournamentPrize {
        TournamentPrize {
            id: model.id,
            tournament_id: model.tournament_id,
            rank: model.rank,
            amount: model.amount,
            max_pairs: model.max_pairs,
            created_at: model.created_at.to_utc(),
            updated_at: model.updated_at.to_utc(),
            deleted_at: model.deleted_at.map(|dt| dt.to_utc()),
        }
    }
}

#[async_trait]
impl TournamentPrizeRepository for SeaTournamentPrizeRepository {
    async fn list(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
    ) -> Result<Vec<TournamentPrize>, AppError> {
        let mut query = tournament_prize::Entity::find()
            .filter(tournament_prize::Column::TournamentId.eq(tournament_id));
        if !include_deleted {
            query = query.filter(tournament_prize::Column::DeletedAt.is_null());
        }
        let results = query
            .order_by(tournament_prize::Column::Rank, Order::Asc)
            .order_by(tournament_prize::Column::CreatedAt, Order::Asc)
            .order_by(tournament_prize::Column::Id, Order::Asc)
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<TournamentPrize, AppError> {
        let result = tournament_prize::Entity::find_by_id(id)
            .filter(tournament_prize::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TournamentPrizeNotFound(id))?;
        Ok(Self::to_domain(result))
    }

    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<TournamentPrize, AppError> {
        let result = tournament_prize::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TournamentPrizeNotFound(id))?;
        Ok(Self::to_domain(result))
    }

    async fn create(
        &self,
        params: TournamentPrizeCreateParams,
    ) -> Result<TournamentPrize, AppError> {
        let now = Utc::now();
        let model = tournament_prize::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(params.tournament_id),
            rank: Set(params.rank),
            amount: Set(params.amount),
            max_pairs: Set(params.max_pairs),
            created_at: Set(now.into()),
            updated_at: Set(now.into()),
            deleted_at: Set(None),
        }
        .insert(self.db.as_ref())
        .await
        .map_err(AppError::from_db_err)?;
        Ok(Self::to_domain(model))
    }

    async fn update(
        &self,
        id: Uuid,
        params: TournamentPrizeUpdateParams,
    ) -> Result<TournamentPrize, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;

        let existing = tournament_prize::Entity::find_by_id(id)
            .filter(tournament_prize::Column::DeletedAt.is_null())
            .lock_exclusive()
            .one(&txn)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TournamentPrizeNotFound(id))?;

        if let Some(max_pairs) = params.max_pairs {
            if max_pairs < existing.max_pairs {
                let assigned = count_live_prize_ranks_at_rank(
                    &txn,
                    existing.tournament_id,
                    existing.rank,
                    None,
                )
                .await?;
                if assigned > max_pairs as u64 {
                    return Err(AppError::TournamentPrizeInUse {
                        rank: existing.rank,
                        assigned,
                    });
                }
            }
        }

        let mut active = existing.into_active_model();
        if let Some(amount) = params.amount {
            active.amount = Set(amount);
        }
        if let Some(max_pairs) = params.max_pairs {
            active.max_pairs = Set(max_pairs);
        }
        active.updated_at = Set(Utc::now().into());
        let model = active.update(&txn).await.map_err(AppError::from_db_err)?;

        txn.commit().await.map_err(AppError::from_db_err)?;
        Ok(Self::to_domain(model))
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;

        let existing = tournament_prize::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TournamentPrizeNotFound(id))?;
        if existing.deleted_at.is_some() {
            return Err(AppError::TournamentPrizeAlreadyDeleted(id));
        }

        let assigned =
            count_live_prize_ranks_at_rank(&txn, existing.tournament_id, existing.rank, None)
                .await?;
        if assigned > 0 {
            return Err(AppError::TournamentPrizeInUse {
                rank: existing.rank,
                assigned,
            });
        }

        let now = Utc::now();
        let mut active = existing.into_active_model();
        active.deleted_at = Set(Some(now.into()));
        active.updated_at = Set(now.into());
        active.update(&txn).await.map_err(AppError::from_db_err)?;

        txn.commit().await.map_err(AppError::from_db_err)?;
        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<TournamentPrize, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;

        let existing = tournament_prize::Entity::find_by_id(id)
            .lock_exclusive()
            .one(&txn)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TournamentPrizeNotFound(id))?;
        if existing.deleted_at.is_none() {
            return Err(AppError::TournamentPrizeNotDeleted(id));
        }

        let mut active = existing.into_active_model();
        active.deleted_at = Set(None);
        active.updated_at = Set(Utc::now().into());
        // A live row for the same rank makes this fail on
        // uq_tournament_prize_live_tournament_rank.
        let model = active.update(&txn).await.map_err(AppError::from_db_err)?;

        txn.commit().await.map_err(AppError::from_db_err)?;
        Ok(Self::to_domain(model))
    }
}
