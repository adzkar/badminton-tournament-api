use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::phase::Phase;
use crate::domain::repositories::phase_repository::{PhaseListParams, PhaseRepository};
use crate::error::AppError;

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
        // RBAC check: non-superadmins must have tournament access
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

        // RBAC check: non-superadmins must have tournament access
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

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        tournament_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<Phase>, AppError> {
        // RBAC check: non-superadmins must have tournament access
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

        let params = PhaseListParams {
            page,
            page_size,
            tournament_id,
            include_deleted,
            search,
        };

        self.phase_repo.list(params).await
    }

    pub async fn create(
        &self,
        tournament_id: Uuid,
        phase_type: String,
        name: String,
        sequence: i16,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Phase, AppError> {
        // RBAC check: non-superadmins must have tournament access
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

        // Validate phase_type
        let valid_types = vec!["group", "playoff", "knockout"];
        if !valid_types.contains(&phase_type.as_str()) {
            return Err(AppError::BadRequest(
                "Invalid phase_type. Must be one of: group, playoff, knockout".to_string(),
            ));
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

    pub async fn update(
        &self,
        id: Uuid,
        phase_type: Option<String>,
        name: Option<String>,
        sequence: Option<i16>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Phase, AppError> {
        // First, find the phase to get its tournament_id
        let existing_phase = self.phase_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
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

        // Validate phase_type if provided
        if let Some(ref phase_type) = phase_type {
            let valid_types = vec!["group", "playoff", "knockout"];
            if !valid_types.contains(&phase_type.as_str()) {
                return Err(AppError::BadRequest(
                    "Invalid phase_type. Must be one of: group, playoff, knockout".to_string(),
                ));
            }
        }

        // Validate name if provided
        if let Some(ref name) = name {
            if name.is_empty() || name.len() > 100 {
                return Err(AppError::PhaseEmptyRequiredField("name"));
            }
        }

        // Validate sequence if provided
        if let Some(sequence) = sequence {
            if sequence < 1 {
                return Err(AppError::PhaseEmptyRequiredField("sequence"));
            }
        }

        self.phase_repo
            .update(id, phase_type, name, sequence)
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

        // RBAC check: non-superadmins must have tournament access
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
        // First, find the phase to get its tournament_id (restore works on deleted phases too)
        let existing_phase = self.phase_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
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

        self.phase_repo.restore(id).await
    }
}
