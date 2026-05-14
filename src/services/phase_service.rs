use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::phase::{Phase, PhaseType};
use crate::domain::repositories::phase_repository::{PhaseListParams, PhaseRepository};
use crate::error::AppError;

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
    pub phase_type: Option<PhaseType>,
    pub name: Option<String>,
    pub sequence: Option<i16>,
    pub second_place_slots: Option<i16>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

pub struct PhaseService {
    phase_repo: Arc<dyn PhaseRepository>,
}

impl PhaseService {
    pub fn new(phase_repo: Arc<dyn PhaseRepository>) -> Self {
        Self { phase_repo }
    }

    pub async fn count(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .phase_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            }
            // unauthenticated callers (user_id = None) are allowed public read access
        }

        self.phase_repo
            .count(tournament_id, include_deleted, search)
            .await
    }

    pub async fn find_by_id(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Phase, AppError> {
        let phase = self.phase_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .phase_repo
                    .check_tournament_access(uid, phase.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            }
            // unauthenticated callers (user_id = None) are allowed public read access
        }

        Ok(phase)
    }

    pub async fn list(&self, params: PhaseListServiceParams) -> Result<Vec<Phase>, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !params.is_superadmin {
            if let Some(uid) = params.user_id {
                let has_access = self
                    .phase_repo
                    .check_tournament_access(uid, params.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            }
            // unauthenticated callers (user_id = None) are allowed public read access
        }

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
        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .phase_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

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
        // First, find the phase to get its tournament_id
        let existing_phase = self.phase_repo.find_by_id(params.id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !params.is_superadmin {
            if let Some(uid) = params.user_id {
                let has_access = self
                    .phase_repo
                    .check_tournament_access(uid, existing_phase.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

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
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        // First, find the phase to get its tournament_id
        let existing_phase = self.phase_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .phase_repo
                    .check_tournament_access(uid, existing_phase.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.phase_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Phase, AppError> {
        // First, restore the phase (repository handles finding deleted records)
        let phase = self.phase_repo.restore(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .phase_repo
                    .check_tournament_access(uid, phase.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        Ok(phase)
    }
}
