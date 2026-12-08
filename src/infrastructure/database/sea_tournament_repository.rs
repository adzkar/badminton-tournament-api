use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, JoinType,
    Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect as _, RelationTrait, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::tournament::Tournament;
use crate::domain::pagination;
use crate::domain::repositories::tournament_repository::{
    TournamentCreateParams, TournamentListParams, TournamentRepository, TournamentUpdateParams,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::{tournament_admins, tournaments};
use crate::infrastructure::database::search_filters::ilike_contains;

pub struct SeaTournamentRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaTournamentRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl TournamentRepository for SeaTournamentRepository {
    async fn list(&self, params: TournamentListParams) -> Result<Vec<Tournament>, AppError> {
        let (page, page_size) = pagination::normalize(params.page, params.page_size);

        let mut query = tournaments::Entity::find();

        // Apply contextual filtering: non-superadmin only see their assigned tournaments
        if !params.is_superadmin {
            if let Some(user_id) = params.user_id {
                query = query
                    .join(
                        JoinType::InnerJoin,
                        tournaments::Relation::TournamentAdmins.def(),
                    )
                    .filter(tournament_admins::Column::UserId.eq(user_id));
            } else {
                // Non-superadmin without user_id sees no tournaments
                query = query.filter(tournaments::Column::Id.eq(Uuid::nil()));
            }
        }

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(tournaments::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive)
        if let Some(search) = &params.search {
            query = query.filter(ilike_contains(
                (tournaments::Entity, tournaments::Column::Name),
                search,
            ));
        }

        // Apply pagination and deduplicate results (since join may create duplicates)
        let results = query
            .order_by(tournaments::Column::CreatedAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| Tournament {
                id: m.id,
                name: m.name,
                started_at: m.started_at,
                ended_at: m.ended_at,
                registration_fee: m.registration_fee,
                shuttle_deposit: m.shuttle_deposit,
                shuttle_price: m.shuttle_price,
                status: m.status,
                created_by: m.created_by,
                created_at: m.created_at.to_utc(),
                updated_at: m.updated_at.to_utc(),
                deleted_at: m.deleted_at.map(|dt| dt.to_utc()),
            })
            .collect())
    }

    async fn count(
        &self,
        search: Option<&str>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<u64, AppError> {
        let mut query = tournaments::Entity::find();

        // Apply contextual filtering: non-superadmin only count their assigned tournaments
        if !is_superadmin {
            if let Some(uid) = user_id {
                query = query
                    .join(
                        JoinType::InnerJoin,
                        tournaments::Relation::TournamentAdmins.def(),
                    )
                    .filter(tournament_admins::Column::UserId.eq(uid));
            } else {
                query = query.filter(tournaments::Column::Id.eq(Uuid::nil()));
            }
        }

        // Apply soft delete filter consistently with list behavior
        if !include_deleted {
            query = query.filter(tournaments::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive)
        if let Some(search) = search {
            query = query.filter(ilike_contains(
                (tournaments::Entity, tournaments::Column::Name),
                search,
            ));
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Tournament, AppError> {
        let result = tournaments::Entity::find_by_id(id)
            .filter(tournaments::Column::DeletedAt.is_null()) // soft delete filter — always required
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::TournamentNotFound(id))?;

        Ok(Tournament {
            id: result.id,
            name: result.name,
            started_at: result.started_at,
            ended_at: result.ended_at,
            registration_fee: result.registration_fee,
            shuttle_deposit: result.shuttle_deposit,
            shuttle_price: result.shuttle_price,
            status: result.status,
            created_by: result.created_by,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn create(&self, params: TournamentCreateParams) -> Result<Tournament, AppError> {
        let new_tournament = tournaments::ActiveModel {
            id: Set(Uuid::new_v4()),
            name: Set(params.name),
            started_at: Set(params.started_at),
            ended_at: Set(params.ended_at),
            registration_fee: Set(params.registration_fee),
            shuttle_deposit: Set(params.shuttle_deposit),
            shuttle_price: Set(params.shuttle_price),
            status: Set(params.status),
            created_by: Set(params.created_by),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        };

        let result = new_tournament
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Tournament {
            id: result.id,
            name: result.name,
            started_at: result.started_at,
            ended_at: result.ended_at,
            registration_fee: result.registration_fee,
            shuttle_deposit: result.shuttle_deposit,
            shuttle_price: result.shuttle_price,
            status: result.status,
            created_by: result.created_by,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn update(&self, params: TournamentUpdateParams) -> Result<Tournament, AppError> {
        // Find the tournament first to check if it exists and is not deleted
        let tournament = tournaments::Entity::find_by_id(params.id)
            .filter(tournaments::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TournamentNotFound(params.id))?;

        let mut tournament_active: tournaments::ActiveModel = tournament.into_active_model();

        if let Some(name) = params.name {
            tournament_active.name = Set(name);
        }
        if let Some(started_at) = params.started_at {
            tournament_active.started_at = Set(started_at);
        }
        if let Some(ended_at) = params.ended_at {
            tournament_active.ended_at = Set(ended_at);
        }
        if let Some(registration_fee) = params.registration_fee {
            tournament_active.registration_fee = Set(registration_fee);
        }
        if let Some(shuttle_deposit) = params.shuttle_deposit {
            tournament_active.shuttle_deposit = Set(shuttle_deposit);
        }
        if let Some(shuttle_price) = params.shuttle_price {
            tournament_active.shuttle_price = Set(shuttle_price);
        }
        if let Some(status) = params.status {
            tournament_active.status = Set(status);
        }
        tournament_active.updated_at = Set(Utc::now().into());

        let result = tournament_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Tournament {
            id: result.id,
            name: result.name,
            started_at: result.started_at,
            ended_at: result.ended_at,
            registration_fee: result.registration_fee,
            shuttle_deposit: result.shuttle_deposit,
            shuttle_price: result.shuttle_price,
            status: result.status,
            created_by: result.created_by,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        // Check if tournament exists and is not already deleted
        let tournament = tournaments::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TournamentNotFound(id))?;

        if tournament.deleted_at.is_some() {
            return Err(AppError::TournamentAlreadyDeleted(id));
        }

        let mut tournament_active: tournaments::ActiveModel = tournament.into_active_model();
        tournament_active.deleted_at = Set(Some(Utc::now().into()));
        tournament_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<Tournament, AppError> {
        // Check if tournament exists and is deleted
        let tournament = tournaments::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TournamentNotFound(id))?;

        if tournament.deleted_at.is_none() {
            return Err(AppError::TournamentNotDeleted(id));
        }

        let mut tournament_active: tournaments::ActiveModel = tournament.into_active_model();
        tournament_active.deleted_at = Set(None);
        tournament_active.updated_at = Set(Utc::now().into());

        let result = tournament_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Tournament {
            id: result.id,
            name: result.name,
            started_at: result.started_at,
            ended_at: result.ended_at,
            registration_fee: result.registration_fee,
            shuttle_deposit: result.shuttle_deposit,
            shuttle_price: result.shuttle_price,
            status: result.status,
            created_by: result.created_by,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }
}
