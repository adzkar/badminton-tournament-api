use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, Order, PaginatorTrait,
    QueryFilter, QueryOrder, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::player_registration::PlayerRegistration;
use crate::domain::repositories::player_registration_repository::{
    PlayerRegistrationListParams, PlayerRegistrationRepository,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::player_registration;

pub struct SeaPlayerRegistrationRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaPlayerRegistrationRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn to_domain(model: player_registration::Model) -> PlayerRegistration {
        PlayerRegistration {
            id: model.id,
            tournament_id: model.tournament_id,
            player_id: model.player_id,
            registered_at: model.registered_at.to_utc(),
            registered_by: model.registered_by,
            device_info: model.device_info,
        }
    }
}

#[async_trait]
impl PlayerRegistrationRepository for SeaPlayerRegistrationRepository {
    async fn list(
        &self,
        params: PlayerRegistrationListParams,
    ) -> Result<Vec<PlayerRegistration>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);
        let offset = (page - 1) * page_size;

        let results = player_registration::Entity::find()
            .filter(player_registration::Column::TournamentId.eq(params.tournament_id))
            .order_by(player_registration::Column::RegisteredAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(offset as u64)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn count(&self, tournament_id: Uuid) -> Result<u64, AppError> {
        let count = player_registration::Entity::find()
            .filter(player_registration::Column::TournamentId.eq(tournament_id))
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<PlayerRegistration, AppError> {
        let result = player_registration::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerRegistrationNotFound(id))?;

        Ok(Self::to_domain(result))
    }

    async fn find_by_tournament_and_player(
        &self,
        tournament_id: Uuid,
        player_id: Uuid,
    ) -> Result<Option<PlayerRegistration>, AppError> {
        let result = player_registration::Entity::find()
            .filter(player_registration::Column::TournamentId.eq(tournament_id))
            .filter(player_registration::Column::PlayerId.eq(player_id))
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(result.map(Self::to_domain))
    }

    async fn create(
        &self,
        tournament_id: Uuid,
        player_id: Uuid,
        registered_by: String,
        device_info: Option<String>,
    ) -> Result<PlayerRegistration, AppError> {
        if registered_by.trim().is_empty() {
            return Err(AppError::PlayerRegistrationEmptyRequiredField(
                "registered_by",
            ));
        }

        let new_registration = player_registration::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            player_id: Set(player_id),
            registered_at: Set(Utc::now().into()),
            registered_by: Set(registered_by),
            device_info: Set(device_info),
        };

        let result = new_registration
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Self::to_domain(result))
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        // Check if registration exists
        let _registration = player_registration::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PlayerRegistrationNotFound(id))?;

        // Hard delete
        player_registration::Entity::delete_by_id(id)
            .exec(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }
}
