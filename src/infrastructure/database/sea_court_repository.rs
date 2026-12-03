use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, Order,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, RelationTrait, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::court::Court;
use crate::domain::repositories::court_repository::{CourtListParams, CourtRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::{courts, tournament_admins, tournaments};
use crate::infrastructure::database::search_filters::ilike_contains;
use crate::infrastructure::database::tournament_access::check_tournament_access;
use sea_orm::JoinType;

pub struct SeaCourtRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaCourtRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn to_domain(model: courts::Model) -> Court {
        Court {
            id: model.id,
            tournament_id: model.tournament_id,
            name: model.name,
            deleted_at: model.deleted_at.map(|dt| dt.to_utc()),
        }
    }
}

#[async_trait]
impl CourtRepository for SeaCourtRepository {
    async fn list(&self, params: CourtListParams) -> Result<Vec<Court>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);

        let mut query = courts::Entity::find();

        // Apply contextual filtering: non-superadmins only see courts from their assigned tournaments
        if !params.is_superadmin {
            if let Some(user_id) = params.user_id {
                // Always join to filter by assigned tournaments
                query = query
                    .join(JoinType::InnerJoin, courts::Relation::Tournaments.def())
                    .join(
                        JoinType::InnerJoin,
                        tournaments::Relation::TournamentAdmins.def(),
                    )
                    .filter(tournament_admins::Column::UserId.eq(user_id));

                // If tournament_id is also specified, add that filter
                if let Some(tournament_id) = params.tournament_id {
                    query = query.filter(courts::Column::TournamentId.eq(tournament_id));
                }
            } else {
                // Unauthenticated callers (user_id = None) are allowed public read access
                if let Some(tournament_id) = params.tournament_id {
                    query = query.filter(courts::Column::TournamentId.eq(tournament_id));
                }
            }
        } else {
            // Superadmin - apply tournament filter if specified
            if let Some(tournament_id) = params.tournament_id {
                query = query.filter(courts::Column::TournamentId.eq(tournament_id));
            }
        }

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(courts::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive)
        if let Some(search) = &params.search {
            query = query.filter(ilike_contains(
                (courts::Entity, courts::Column::Name),
                search,
            ));
        }

        let results = query
            .order_by(courts::Column::Id, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn count(
        &self,
        search: Option<&str>,
        tournament_id: Option<Uuid>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError> {
        // RBAC check: non-superadmin without tournament access returns 0
        if !is_superadmin {
            match (user_id, tournament_id) {
                (Some(uid), Some(tid)) => {
                    let has_access = self.check_tournament_access(uid, tid).await?;
                    if !has_access {
                        return Ok(0);
                    }
                }
                (None, _) => {} // public access — allow count to proceed
                _ => return Ok(0),
            }
        }

        let mut query = courts::Entity::find();

        // Apply tournament filter if specified
        if let Some(tournament_id) = tournament_id {
            query = query.filter(courts::Column::TournamentId.eq(tournament_id));
        }

        // Apply soft delete filter (consistent with list default behavior)
        query = query.filter(courts::Column::DeletedAt.is_null());

        // Apply search filter (case-insensitive)
        if let Some(search) = search {
            query = query.filter(ilike_contains(
                (courts::Entity, courts::Column::Name),
                search,
            ));
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Court, AppError> {
        let result = courts::Entity::find_by_id(id)
            .filter(courts::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CourtNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Court, AppError> {
        let result = courts::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CourtNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn create(&self, tournament_id: Uuid, name: String) -> Result<Court, AppError> {
        if name.trim().is_empty() {
            return Err(AppError::CourtEmptyRequiredField("name"));
        }

        let new_court = courts::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            name: Set(name),
            deleted_at: Set(None),
        };

        let result = new_court
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn update(&self, id: Uuid, name: Option<String>) -> Result<Court, AppError> {
        // Find the court first to check if it exists and is not deleted
        let court = courts::Entity::find_by_id(id)
            .filter(courts::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::CourtNotFound(id))?;

        let mut court_active: courts::ActiveModel = court.into_active_model();

        if let Some(name) = name {
            if name.trim().is_empty() {
                return Err(AppError::CourtEmptyRequiredField("name"));
            }
            court_active.name = Set(name);
        }

        let result = court_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        // Check if court exists and is not already deleted
        let court = courts::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::CourtNotFound(id))?;

        if court.deleted_at.is_some() {
            return Err(AppError::CourtAlreadyDeleted(id));
        }

        let mut court_active: courts::ActiveModel = court.into_active_model();
        court_active.deleted_at = Set(Some(Utc::now().into()));
        court_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<Court, AppError> {
        // Check if court exists and is deleted
        let court = courts::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::CourtNotFound(id))?;

        if court.deleted_at.is_none() {
            return Err(AppError::CourtNotFound(id));
        }

        let mut court_active: courts::ActiveModel = court.into_active_model();
        court_active.deleted_at = Set(None);

        let result = court_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError> {
        check_tournament_access(self.db.as_ref(), user_id, tournament_id).await
    }
}
