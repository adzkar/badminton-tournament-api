use std::sync::Arc;

use crate::domain::models::player_registration::PlayerRegistration;
use crate::domain::repositories::player_registration_repository::{
    PlayerRegistrationListParams, PlayerRegistrationRepository,
};
use crate::domain::repositories::player_repository::PlayerRepository;
use crate::error::AppError;

pub struct PlayerRegistrationService {
    registration_repo: Arc<dyn PlayerRegistrationRepository>,
    player_repo: Arc<dyn PlayerRepository>,
}

impl PlayerRegistrationService {
    pub fn new(
        registration_repo: Arc<dyn PlayerRegistrationRepository>,
        player_repo: Arc<dyn PlayerRepository>,
    ) -> Self {
        Self {
            registration_repo,
            player_repo,
        }
    }

    pub async fn list(
        &self,
        tournament_id: uuid::Uuid,
        page: u64,
        page_size: u64,
    ) -> Result<Vec<PlayerRegistration>, AppError> {
        let params = PlayerRegistrationListParams {
            page,
            page_size,
            tournament_id,
        };

        self.registration_repo.list(params).await
    }

    pub async fn count(&self, tournament_id: uuid::Uuid) -> Result<u64, AppError> {
        self.registration_repo.count(tournament_id).await
    }

    pub async fn find_by_id(&self, id: uuid::Uuid) -> Result<PlayerRegistration, AppError> {
        self.registration_repo.find_by_id(id).await
    }

    pub async fn find_by_tournament_and_player(
        &self,
        tournament_id: uuid::Uuid,
        player_id: uuid::Uuid,
    ) -> Result<Option<PlayerRegistration>, AppError> {
        self.registration_repo
            .find_by_tournament_and_player(tournament_id, player_id)
            .await
    }

    pub async fn register(
        &self,
        tournament_id: uuid::Uuid,
        player_id: uuid::Uuid,
        registered_by: String,
        device_info: Option<String>,
    ) -> Result<PlayerRegistration, AppError> {
        // Validate that the player exists and belongs to the tournament
        let player = self.player_repo.find_by_id(player_id).await?;

        if player.tournament_id != tournament_id {
            return Err(AppError::PlayerNotFound(player_id));
        }

        // Check if already registered
        let existing = self
            .registration_repo
            .find_by_tournament_and_player(tournament_id, player_id)
            .await?;

        if existing.is_some() {
            return Err(AppError::PlayerAlreadyRegistered);
        }

        // Create registration
        self.registration_repo
            .create(tournament_id, player_id, registered_by, device_info)
            .await
    }

    pub async fn delete(&self, id: uuid::Uuid) -> Result<(), AppError> {
        self.registration_repo.delete(id).await
    }

    pub async fn get_summary(
        &self,
        tournament_id: uuid::Uuid,
    ) -> Result<RegistrationSummary, AppError> {
        let registered_count = self.registration_repo.count(tournament_id).await?;

        // Get total players count from player repository
        let total_players = self
            .player_repo
            .count(None, Some(tournament_id))
            .await?;

        let unregistered = total_players.saturating_sub(registered_count);
        let registration_rate = if total_players > 0 {
            registered_count as f64 / total_players as f64
        } else {
            0.0
        };

        Ok(RegistrationSummary {
            total_players,
            registered: registered_count,
            unregistered,
            registration_rate,
        })
    }
}

#[derive(Debug, Clone)]
pub struct RegistrationSummary {
    pub total_players: u64,
    pub registered: u64,
    pub unregistered: u64,
    pub registration_rate: f64,
}
