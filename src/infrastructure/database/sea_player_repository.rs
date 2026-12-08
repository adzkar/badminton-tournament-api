use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, Order,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::player::Player;
use crate::domain::pagination;
use crate::domain::repositories::player_repository::{PlayerListParams, PlayerRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::players;
use crate::infrastructure::database::search_filters::ilike_contains;
use crate::infrastructure::database::tournament_access::check_tournament_access;

pub struct SeaPlayerRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaPlayerRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn to_domain(model: players::Model) -> Player {
        Player {
            id: model.id,
            tournament_id: model.tournament_id,
            community_id: model.community_id,
            name: model.name,
            phone: model.phone,
            created_at: model.created_at.to_utc(),
            updated_at: model.updated_at.to_utc(),
            deleted_at: model.deleted_at.map(|dt| dt.to_utc()),
        }
    }
}

#[async_trait]
impl PlayerRepository for SeaPlayerRepository {
    async fn list(&self, params: PlayerListParams) -> Result<Vec<Player>, AppError> {
        let (page, page_size) = pagination::normalize(params.page, params.page_size);

        let mut query = players::Entity::find();

        // Apply tournament filter (required)
        if let Some(tournament_id) = params.tournament_id {
            query = query.filter(players::Column::TournamentId.eq(tournament_id));
        }

        // Apply community filter (optional)
        if let Some(community_id) = params.community_id {
            query = query.filter(players::Column::CommunityId.eq(community_id));
        }

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(players::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive)
        if let Some(search) = &params.search {
            query = query.filter(ilike_contains(
                (players::Entity, players::Column::Name),
                search,
            ));
        }

        let results = query
            .order_by(players::Column::CreatedAt, Order::Desc)
            .order_by(players::Column::Id, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn list_all_for_community(
        &self,
        tournament_id: Uuid,
        community_id: Uuid,
    ) -> Result<Vec<Player>, AppError> {
        let results = players::Entity::find()
            .filter(players::Column::TournamentId.eq(tournament_id))
            .filter(players::Column::CommunityId.eq(community_id))
            .filter(players::Column::DeletedAt.is_null())
            .order_by(players::Column::CreatedAt, Order::Desc)
            .order_by(players::Column::Id, Order::Desc)
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn list_ids_for_community(
        &self,
        tournament_id: Uuid,
        community_id: Uuid,
    ) -> Result<Vec<Uuid>, AppError> {
        players::Entity::find()
            .filter(players::Column::TournamentId.eq(tournament_id))
            .filter(players::Column::CommunityId.eq(community_id))
            .filter(players::Column::DeletedAt.is_null())
            .select_only()
            .column(players::Column::Id)
            .order_by(players::Column::CreatedAt, Order::Desc)
            .order_by(players::Column::Id, Order::Desc)
            .into_tuple::<Uuid>()
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)
    }

    async fn count(
        &self,
        search: Option<&str>,
        community_id: Option<Uuid>,
        tournament_id: Option<Uuid>,
        include_deleted: bool,
    ) -> Result<u64, AppError> {
        let mut query = players::Entity::find();

        // Apply tournament filter (required)
        if let Some(tournament_id) = tournament_id {
            query = query.filter(players::Column::TournamentId.eq(tournament_id));
        }

        // Apply community filter (optional)
        if let Some(community_id) = community_id {
            query = query.filter(players::Column::CommunityId.eq(community_id));
        }

        // Apply soft delete filter consistently with list behavior
        if !include_deleted {
            query = query.filter(players::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive)
        if let Some(search) = search {
            query = query.filter(ilike_contains(
                (players::Entity, players::Column::Name),
                search,
            ));
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Player, AppError> {
        let result = players::Entity::find_by_id(id)
            .filter(players::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Player, AppError> {
        let result = players::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn find_by_ids(&self, ids: Vec<Uuid>) -> Result<Vec<Player>, AppError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let results = players::Entity::find()
            .filter(players::Column::Id.is_in(ids))
            .filter(players::Column::DeletedAt.is_null())
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn create(
        &self,
        tournament_id: Uuid,
        community_id: Uuid,
        name: String,
        phone: Option<String>,
    ) -> Result<Player, AppError> {
        if name.trim().is_empty() {
            return Err(AppError::PlayerEmptyRequiredField("name"));
        }

        let new_player = players::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            community_id: Set(community_id),
            name: Set(name),
            phone: Set(phone),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        };

        let result = new_player
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn update(
        &self,
        id: Uuid,
        community_id: Option<Uuid>,
        name: Option<String>,
        phone: Option<String>,
    ) -> Result<Player, AppError> {
        // Find the player first to check if it exists and is not deleted
        let player = players::Entity::find_by_id(id)
            .filter(players::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PlayerNotFound(id))?;

        let mut player_active: players::ActiveModel = player.into_active_model();

        if let Some(community_id) = community_id {
            player_active.community_id = Set(community_id);
        }
        if let Some(name) = name {
            if name.trim().is_empty() {
                return Err(AppError::PlayerEmptyRequiredField("name"));
            }
            player_active.name = Set(name);
        }
        if let Some(phone) = phone {
            player_active.phone = Set(Some(phone));
        }
        player_active.updated_at = Set(Utc::now().into());

        let result = player_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        // Check if player exists and is not already deleted
        let player = players::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PlayerNotFound(id))?;

        if player.deleted_at.is_some() {
            return Err(AppError::PlayerAlreadyDeleted(id));
        }

        let mut player_active: players::ActiveModel = player.into_active_model();
        player_active.deleted_at = Set(Some(Utc::now().into()));
        player_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<Player, AppError> {
        // Check if player exists and is deleted
        let player = players::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PlayerNotFound(id))?;

        if player.deleted_at.is_none() {
            return Err(AppError::PlayerNotDeleted(id));
        }

        let mut player_active: players::ActiveModel = player.into_active_model();
        player_active.deleted_at = Set(None);
        player_active.updated_at = Set(Utc::now().into());

        let result = player_active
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
