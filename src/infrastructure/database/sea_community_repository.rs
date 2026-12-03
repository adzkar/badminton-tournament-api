use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, Order,
    PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::community::Community;
use crate::domain::repositories::community_repository::{CommunityListParams, CommunityRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::communities;
use crate::infrastructure::database::search_filters::ilike_contains;
use crate::infrastructure::database::tournament_access::check_tournament_access;

pub struct SeaCommunityRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaCommunityRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn to_domain(model: communities::Model) -> Community {
        Community {
            id: model.id,
            tournament_id: model.tournament_id,
            name: model.name,
            created_at: model.created_at.to_utc(),
            updated_at: model.updated_at.to_utc(),
            deleted_at: model.deleted_at.map(|dt| dt.to_utc()),
        }
    }
}

#[async_trait]
impl CommunityRepository for SeaCommunityRepository {
    async fn list(&self, params: CommunityListParams) -> Result<Vec<Community>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);

        let mut query = communities::Entity::find();

        // Apply tournament filter
        if let Some(tournament_id) = params.tournament_id {
            query = query.filter(communities::Column::TournamentId.eq(tournament_id));
        }

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(communities::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive)
        if let Some(search) = &params.search {
            query = query.filter(ilike_contains(
                (communities::Entity, communities::Column::Name),
                search,
            ));
        }

        let results = query
            .order_by(communities::Column::CreatedAt, Order::Desc)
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

        let mut query = communities::Entity::find();

        // Apply tournament filter
        if let Some(tournament_id) = tournament_id {
            query = query.filter(communities::Column::TournamentId.eq(tournament_id));
        }

        // Apply soft delete filter (consistent with list default behavior)
        query = query.filter(communities::Column::DeletedAt.is_null());

        // Apply search filter (case-insensitive)
        if let Some(search) = search {
            query = query.filter(ilike_contains(
                (communities::Entity, communities::Column::Name),
                search,
            ));
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Community, AppError> {
        let result = communities::Entity::find_by_id(id)
            .filter(communities::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CommunityNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Community, AppError> {
        let result = communities::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CommunityNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn find_by_ids(&self, ids: Vec<Uuid>) -> Result<Vec<Community>, AppError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let results = communities::Entity::find()
            .filter(communities::Column::Id.is_in(ids))
            .filter(communities::Column::DeletedAt.is_null())
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn create(&self, tournament_id: Uuid, name: String) -> Result<Community, AppError> {
        if name.trim().is_empty() {
            return Err(AppError::CommunityEmptyRequiredField("name"));
        }

        let new_community = communities::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            name: Set(name),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        };

        let result = new_community
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn update(&self, id: Uuid, name: Option<String>) -> Result<Community, AppError> {
        // Find the community first to check if it exists and is not deleted
        let community = communities::Entity::find_by_id(id)
            .filter(communities::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::CommunityNotFound(id))?;

        let mut community_active: communities::ActiveModel = community.into_active_model();

        if let Some(name) = name {
            if name.trim().is_empty() {
                return Err(AppError::CommunityEmptyRequiredField("name"));
            }
            community_active.name = Set(name);
        }
        community_active.updated_at = Set(Utc::now().into());

        let result = community_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        // Check if community exists and is not already deleted
        let community = communities::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::CommunityNotFound(id))?;

        if community.deleted_at.is_some() {
            return Err(AppError::CommunityAlreadyDeleted(id));
        }

        let mut community_active: communities::ActiveModel = community.into_active_model();
        community_active.deleted_at = Set(Some(Utc::now().into()));
        community_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<Community, AppError> {
        // Check if community exists and is deleted
        let community = communities::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::CommunityNotFound(id))?;

        if community.deleted_at.is_none() {
            return Err(AppError::CommunityNotFound(id));
        }

        let mut community_active: communities::ActiveModel = community.into_active_model();
        community_active.deleted_at = Set(None);
        community_active.updated_at = Set(Utc::now().into());

        let result = community_active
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
