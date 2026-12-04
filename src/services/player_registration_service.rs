use std::sync::Arc;

use crate::domain::models::player_registration::{PlayerRegistration, RegisteredBy};
use crate::domain::repositories::player_registration_repository::PlayerRegistrationRepository;
use crate::domain::repositories::player_repository::PlayerRepository;
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

const MAX_DEVICE_INFO_BYTES: usize = 512;

pub struct PlayerRegistrationService {
    registration_repo: Arc<dyn PlayerRegistrationRepository>,
    player_repo: Arc<dyn PlayerRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl PlayerRegistrationService {
    pub fn new(
        registration_repo: Arc<dyn PlayerRegistrationRepository>,
        player_repo: Arc<dyn PlayerRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            registration_repo,
            player_repo,
            access_policy,
        }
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
        registered_by: RegisteredBy,
        device_info: Option<String>,
    ) -> Result<PlayerRegistration, AppError> {
        self.register_inner(tournament_id, player_id, registered_by, device_info)
            .await
    }

    /// Register a player through the protected staff path with verified tournament access.
    pub async fn register_staff(
        &self,
        tournament_id: uuid::Uuid,
        player_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
        is_admin: bool,
        device_info: Option<String>,
    ) -> Result<PlayerRegistration, AppError> {
        if !is_superadmin && !is_admin {
            return Err(AppError::Forbidden);
        }

        self.access_policy
            .require_access(
                TournamentActor {
                    user_id,
                    is_superadmin,
                },
                tournament_id,
            )
            .await?;

        let player = self.player_repo.find_by_id(player_id).await?;
        if player.tournament_id != tournament_id {
            return Err(AppError::PlayerNotFound(player_id));
        }

        let registered_by = if is_superadmin {
            RegisteredBy::SuperAdmin
        } else {
            RegisteredBy::Admin
        };

        self.register_inner(tournament_id, player_id, registered_by, device_info)
            .await
    }

    async fn register_inner(
        &self,
        tournament_id: uuid::Uuid,
        player_id: uuid::Uuid,
        registered_by: RegisteredBy,
        device_info: Option<String>,
    ) -> Result<PlayerRegistration, AppError> {
        if device_info
            .as_ref()
            .is_some_and(|value| value.len() > MAX_DEVICE_INFO_BYTES)
        {
            return Err(AppError::BadRequest(
                "device_info must be at most 512 bytes".to_string(),
            ));
        }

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

    pub async fn delete_for_tournament_player(
        &self,
        tournament_id: uuid::Uuid,
        player_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        self.access_policy
            .require_access(
                TournamentActor {
                    user_id,
                    is_superadmin,
                },
                tournament_id,
            )
            .await?;

        let player = self.player_repo.find_by_id(player_id).await?;
        if player.tournament_id != tournament_id {
            return Err(AppError::PlayerNotFound(player_id));
        }

        let registration = self
            .registration_repo
            .find_by_tournament_and_player(tournament_id, player_id)
            .await?
            .ok_or(AppError::PlayerRegistrationNotFound(player_id))?;

        self.registration_repo.delete(registration.id).await
    }

    pub async fn get_summary(
        &self,
        tournament_id: uuid::Uuid,
    ) -> Result<RegistrationSummary, AppError> {
        let registered_count = self.registration_repo.count(tournament_id).await?;

        // Get total players count from player repository
        let total_players = self
            .player_repo
            .count(None, None, Some(tournament_id), false)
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
