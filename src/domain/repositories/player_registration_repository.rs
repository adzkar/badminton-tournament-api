use crate::domain::models::player_registration::{PlayerRegistration, RegisteredBy};
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct PlayerRegistrationListParams {
    pub page: u64,
    pub page_size: u64,
    pub tournament_id: Uuid,
}

#[async_trait]
pub trait PlayerRegistrationRepository: Send + Sync {
    async fn list(
        &self,
        params: PlayerRegistrationListParams,
    ) -> Result<Vec<PlayerRegistration>, AppError>;
    async fn count(&self, tournament_id: Uuid) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<PlayerRegistration, AppError>;
    async fn find_by_tournament_and_player(
        &self,
        tournament_id: Uuid,
        player_id: Uuid,
    ) -> Result<Option<PlayerRegistration>, AppError>;
    async fn create(
        &self,
        tournament_id: Uuid,
        player_id: Uuid,
        registered_by: RegisteredBy,
        device_info: Option<String>,
    ) -> Result<PlayerRegistration, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
}
