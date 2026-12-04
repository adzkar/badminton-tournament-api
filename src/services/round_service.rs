use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::round::RoundWithPhase;
use crate::domain::repositories::phase_repository::PhaseRepository;
use crate::domain::repositories::round_repository::{RoundListParams, RoundRepository};
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Clone)]
pub struct RoundListWithPhaseParams {
    pub page: u64,
    pub page_size: u64,
    pub phase_id: Uuid,
    pub include_deleted: bool,
    pub search: Option<String>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

pub struct RoundService {
    round_repo: Arc<dyn RoundRepository>,
    phase_repo: Arc<dyn PhaseRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl RoundService {
    pub fn new(
        round_repo: Arc<dyn RoundRepository>,
        phase_repo: Arc<dyn PhaseRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            round_repo,
            phase_repo,
            access_policy,
        }
    }

    fn actor(user_id: Option<Uuid>, is_superadmin: bool) -> TournamentActor {
        TournamentActor {
            user_id,
            is_superadmin,
        }
    }

    async fn get_tournament_id_from_phase(&self, phase_id: Uuid) -> Result<Uuid, AppError> {
        let phase = self.phase_repo.find_by_id(phase_id).await?;
        Ok(phase.tournament_id)
    }

    async fn get_tournament_id_from_phase_including_deleted(
        &self,
        phase_id: Uuid,
    ) -> Result<Uuid, AppError> {
        let phase = self
            .phase_repo
            .find_by_id_including_deleted(phase_id)
            .await?;
        Ok(phase.tournament_id)
    }

    async fn require_tournament_access(
        &self,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        tournament_id: Uuid,
    ) -> Result<(), AppError> {
        self.access_policy
            .require_resource_access(Self::actor(user_id, is_superadmin), None, tournament_id)
            .await
    }

    fn require_phase_binding(round: &RoundWithPhase, path_phase_id: Uuid) -> Result<(), AppError> {
        if round.phase_id != path_phase_id {
            return Err(AppError::RoundNotFound(round.id));
        }
        Ok(())
    }

    /// List active rounds for the intentional public viewer surface.
    pub async fn list_public_with_phase(
        &self,
        phase_id: Uuid,
        page: u64,
        page_size: u64,
        search: Option<String>,
    ) -> Result<Vec<RoundWithPhase>, AppError> {
        self.get_tournament_id_from_phase(phase_id).await?;
        self.round_repo
            .list_with_phase(RoundListParams {
                page,
                page_size,
                phase_id,
                include_deleted: false,
                search,
            })
            .await
    }

    /// Count active rounds for the intentional public viewer surface.
    pub async fn count_public(
        &self,
        phase_id: Uuid,
        search: Option<String>,
    ) -> Result<u64, AppError> {
        self.get_tournament_id_from_phase(phase_id).await?;
        self.round_repo.count(phase_id, false, search).await
    }

    async fn require_path_phase_access(
        &self,
        path_phase_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<(), AppError> {
        let tournament_id = if include_deleted {
            self.get_tournament_id_from_phase_including_deleted(path_phase_id)
                .await?
        } else {
            self.get_tournament_id_from_phase(path_phase_id).await?
        };
        self.require_tournament_access(user_id, is_superadmin, tournament_id)
            .await
    }

    pub async fn count(
        &self,
        phase_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError> {
        let tournament_id = self.get_tournament_id_from_phase(phase_id).await?;
        self.require_tournament_access(user_id, is_superadmin, tournament_id)
            .await?;

        self.round_repo
            .count(phase_id, include_deleted, search)
            .await
    }

    pub async fn create(
        &self,
        phase_id: Uuid,
        name: String,
        sequence: i16,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<RoundWithPhase, AppError> {
        let tournament_id = self.get_tournament_id_from_phase(phase_id).await?;
        self.require_tournament_access(user_id, is_superadmin, tournament_id)
            .await?;

        // Validate name
        if name.is_empty() || name.len() > 100 {
            return Err(AppError::RoundEmptyRequiredField("name"));
        }

        // Validate sequence
        if sequence < 1 {
            return Err(AppError::RoundEmptyRequiredField("sequence"));
        }

        self.round_repo.create(phase_id, name, sequence).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        path_phase_id: Uuid,
        name: Option<String>,
        sequence: Option<i16>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<RoundWithPhase, AppError> {
        self.require_path_phase_access(path_phase_id, user_id, is_superadmin, false)
            .await?;
        let existing_round_with_phase = self.round_repo.find_by_id_with_phase(id).await?;
        Self::require_phase_binding(&existing_round_with_phase, path_phase_id)?;

        // Validate name if provided
        if let Some(ref name) = name {
            if name.is_empty() || name.len() > 100 {
                return Err(AppError::RoundEmptyRequiredField("name"));
            }
        }

        // Validate sequence if provided
        if let Some(sequence) = sequence {
            if sequence < 1 {
                return Err(AppError::RoundEmptyRequiredField("sequence"));
            }
        }

        self.round_repo.update(id, name, sequence).await
    }

    pub async fn delete(
        &self,
        id: Uuid,
        path_phase_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        self.require_path_phase_access(path_phase_id, user_id, is_superadmin, true)
            .await?;
        let existing_round_with_phase = self
            .round_repo
            .find_by_id_with_phase_including_deleted(id)
            .await?;
        Self::require_phase_binding(&existing_round_with_phase, path_phase_id)?;

        self.round_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: Uuid,
        path_phase_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<RoundWithPhase, AppError> {
        self.require_path_phase_access(path_phase_id, user_id, is_superadmin, true)
            .await?;
        let existing_round_with_phase = self
            .round_repo
            .find_by_id_with_phase_including_deleted(id)
            .await?;
        Self::require_phase_binding(&existing_round_with_phase, path_phase_id)?;

        self.round_repo.restore(id).await
    }

    // New methods that return enriched data with phase information
    pub async fn list_with_phase(
        &self,
        params: RoundListWithPhaseParams,
    ) -> Result<Vec<RoundWithPhase>, AppError> {
        let tournament_id = self.get_tournament_id_from_phase(params.phase_id).await?;
        self.require_tournament_access(params.user_id, params.is_superadmin, tournament_id)
            .await?;

        let list_params = RoundListParams {
            page: params.page,
            page_size: params.page_size,
            phase_id: params.phase_id,
            include_deleted: params.include_deleted,
            search: params.search,
        };

        self.round_repo.list_with_phase(list_params).await
    }

    pub async fn find_by_id_with_phase(
        &self,
        id: Uuid,
        path_phase_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<RoundWithPhase, AppError> {
        self.require_path_phase_access(path_phase_id, user_id, is_superadmin, false)
            .await?;
        let round = self.round_repo.find_by_id_with_phase(id).await?;
        Self::require_phase_binding(&round, path_phase_id)?;

        Ok(round)
    }
}
