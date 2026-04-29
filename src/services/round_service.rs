use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::round::{Round, RoundWithPhase};
use crate::domain::repositories::phase_repository::PhaseRepository;
use crate::domain::repositories::round_repository::{RoundListParams, RoundRepository};
use crate::error::AppError;

pub struct RoundService {
    round_repo: Arc<dyn RoundRepository>,
    phase_repo: Arc<dyn PhaseRepository>,
}

impl RoundService {
    pub fn new(round_repo: Arc<dyn RoundRepository>, phase_repo: Arc<dyn PhaseRepository>) -> Self {
        Self {
            round_repo,
            phase_repo,
        }
    }

    async fn get_tournament_id_from_phase(&self, phase_id: Uuid) -> Result<Uuid, AppError> {
        let phase = self.phase_repo.find_by_id(phase_id).await?;
        Ok(phase.tournament_id)
    }

    pub async fn count(
        &self,
        phase_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError> {
        // Get tournament_id from phase for RBAC check
        let tournament_id = self.get_tournament_id_from_phase(phase_id).await?;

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

        self.round_repo
            .count(phase_id, include_deleted, search)
            .await
    }

    pub async fn find_by_id(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Round, AppError> {
        let round_with_phase = self.round_repo.find_by_id_with_phase(id).await?;

        // Get tournament_id from phase for RBAC check
        let tournament_id = self
            .get_tournament_id_from_phase(round_with_phase.phase_id)
            .await?;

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

        // Convert back to Round for backward compatibility
        Ok(Round {
            id: round_with_phase.id,
            phase_id: round_with_phase.phase_id,
            name: round_with_phase.name,
            sequence: round_with_phase.sequence,
            created_at: round_with_phase.created_at,
            updated_at: round_with_phase.updated_at,
            deleted_at: round_with_phase.deleted_at,
        })
    }

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        phase_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<Round>, AppError> {
        // Get tournament_id from phase for RBAC check
        let tournament_id = self.get_tournament_id_from_phase(phase_id).await?;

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

        let params = RoundListParams {
            page,
            page_size,
            phase_id,
            include_deleted,
            search,
        };

        let rounds_with_phase = self.round_repo.list_with_phase(params).await?;

        // Convert RoundWithPhase back to Round for backward compatibility
        Ok(rounds_with_phase
            .into_iter()
            .map(|rp| Round {
                id: rp.id,
                phase_id: rp.phase_id,
                name: rp.name,
                sequence: rp.sequence,
                created_at: rp.created_at,
                updated_at: rp.updated_at,
                deleted_at: rp.deleted_at,
            })
            .collect())
    }

    pub async fn create(
        &self,
        phase_id: Uuid,
        name: String,
        sequence: i16,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Round, AppError> {
        // Get tournament_id from phase for RBAC check
        let tournament_id = self.get_tournament_id_from_phase(phase_id).await?;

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
        name: Option<String>,
        sequence: Option<i16>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Round, AppError> {
        // First, find the round to get its phase_id
        let existing_round_with_phase = self.round_repo.find_by_id_with_phase(id).await?;

        // Get tournament_id from phase for RBAC check
        let tournament_id = self
            .get_tournament_id_from_phase(existing_round_with_phase.phase_id)
            .await?;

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
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        // First, find the round to get its phase_id
        let existing_round_with_phase = self.round_repo.find_by_id_with_phase(id).await?;

        // Get tournament_id from phase for RBAC check
        let tournament_id = self
            .get_tournament_id_from_phase(existing_round_with_phase.phase_id)
            .await?;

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

        self.round_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Round, AppError> {
        // First, restore the round (repository handles finding deleted records)
        let round = self.round_repo.restore(id).await?;

        // Get tournament_id from phase for RBAC check
        let tournament_id = self.get_tournament_id_from_phase(round.phase_id).await?;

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

        Ok(round)
    }

    // New methods that return enriched data with phase information
    pub async fn list_with_phase(
        &self,
        page: u64,
        page_size: u64,
        phase_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<RoundWithPhase>, AppError> {
        // Get tournament_id from phase for RBAC check
        let tournament_id = self.get_tournament_id_from_phase(phase_id).await?;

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

        let params = RoundListParams {
            page,
            page_size,
            phase_id,
            include_deleted,
            search,
        };

        self.round_repo.list_with_phase(params).await
    }

    pub async fn find_by_id_with_phase(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<RoundWithPhase, AppError> {
        let round = self.round_repo.find_by_id_with_phase(id).await?;

        // Get tournament_id from phase for RBAC check
        let tournament_id = self.get_tournament_id_from_phase(round.phase_id).await?;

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

        Ok(round)
    }
}
