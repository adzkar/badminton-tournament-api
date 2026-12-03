use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::phase::{Phase, PhaseType};
use crate::domain::repositories::phase_repository::{PhaseListParams, PhaseRepository};
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Clone)]
pub struct PhaseListServiceParams {
    pub page: u64,
    pub page_size: u64,
    pub tournament_id: Uuid,
    pub include_deleted: bool,
    pub search: Option<String>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

#[derive(Clone)]
pub struct PhaseUpdateServiceParams {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub phase_type: Option<PhaseType>,
    pub name: Option<String>,
    pub sequence: Option<i16>,
    pub second_place_slots: Option<i16>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

pub struct PhaseService {
    phase_repo: Arc<dyn PhaseRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl PhaseService {
    pub fn new(
        phase_repo: Arc<dyn PhaseRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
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

    async fn require_path_access(
        &self,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        tournament_id: Uuid,
    ) -> Result<(), AppError> {
        self.access_policy
            .require_access(Self::actor(user_id, is_superadmin), tournament_id)
            .await
    }

    async fn authorize_phase(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<Phase, AppError> {
        self.require_path_access(user_id, is_superadmin, path_tournament_id)
            .await?;

        let phase = if include_deleted {
            self.phase_repo.find_by_id_including_deleted(id).await?
        } else {
            self.phase_repo.find_by_id(id).await?
        };
        if phase.tournament_id != path_tournament_id {
            return Err(AppError::PhaseNotFound(id));
        }
        Ok(phase)
    }

    /// List active phases for the intentional public viewer surface.
    pub async fn list_public(
        &self,
        tournament_id: Uuid,
        page: u64,
        page_size: u64,
        search: Option<String>,
    ) -> Result<Vec<Phase>, AppError> {
        self.phase_repo
            .list(PhaseListParams {
                page,
                page_size,
                tournament_id,
                include_deleted: false,
                search,
            })
            .await
    }

    /// Count active phases for the intentional public viewer surface.
    pub async fn count_public(
        &self,
        tournament_id: Uuid,
        search: Option<String>,
    ) -> Result<u64, AppError> {
        self.phase_repo.count(tournament_id, false, search).await
    }

    pub async fn count(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError> {
        self.require_path_access(user_id, is_superadmin, tournament_id)
            .await?;

        self.phase_repo
            .count(tournament_id, include_deleted, search)
            .await
    }

    pub async fn find_by_id(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Phase, AppError> {
        self.authorize_phase(id, path_tournament_id, user_id, is_superadmin, false)
            .await
    }

    pub async fn list(&self, params: PhaseListServiceParams) -> Result<Vec<Phase>, AppError> {
        self.require_path_access(params.user_id, params.is_superadmin, params.tournament_id)
            .await?;

        let list_params = PhaseListParams {
            page: params.page,
            page_size: params.page_size,
            tournament_id: params.tournament_id,
            include_deleted: params.include_deleted,
            search: params.search,
        };

        self.phase_repo.list(list_params).await
    }

    pub async fn create(
        &self,
        tournament_id: Uuid,
        phase_type: PhaseType,
        name: String,
        sequence: i16,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Phase, AppError> {
        self.require_path_access(user_id, is_superadmin, tournament_id)
            .await?;

        // Validate name
        if name.is_empty() || name.len() > 100 {
            return Err(AppError::PhaseEmptyRequiredField("name"));
        }

        // Validate sequence
        if sequence < 1 {
            return Err(AppError::PhaseEmptyRequiredField("sequence"));
        }

        self.phase_repo
            .create(tournament_id, phase_type, name, sequence)
            .await
    }

    pub async fn update(&self, params: PhaseUpdateServiceParams) -> Result<Phase, AppError> {
        self.authorize_phase(
            params.id,
            params.tournament_id,
            params.user_id,
            params.is_superadmin,
            false,
        )
        .await?;

        // Validate name if provided
        if let Some(ref name) = params.name {
            if name.is_empty() || name.len() > 100 {
                return Err(AppError::PhaseEmptyRequiredField("name"));
            }
        }

        // Validate sequence if provided
        if let Some(sequence) = params.sequence {
            if sequence < 1 {
                return Err(AppError::PhaseEmptyRequiredField("sequence"));
            }
        }

        // Validate second_place_slots if provided
        if let Some(second_place_slots) = params.second_place_slots {
            if second_place_slots < 0 {
                return Err(AppError::BadRequest(
                    "second_place_slots must be non-negative".to_string(),
                ));
            }
        }

        self.phase_repo
            .update(
                params.id,
                params.phase_type,
                params.name,
                params.sequence,
                params.second_place_slots,
            )
            .await
    }

    pub async fn delete(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        self.authorize_phase(id, path_tournament_id, user_id, is_superadmin, false)
            .await?;

        self.phase_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Phase, AppError> {
        self.authorize_phase(id, path_tournament_id, user_id, is_superadmin, true)
            .await?;

        self.phase_repo.restore(id).await
    }
}
