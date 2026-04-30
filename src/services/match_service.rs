use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::match_model::{Match, MatchStatus, MatchWithDetails};
use crate::domain::repositories::match_repository::{
    CompleteMatchParams, CreateMatchParams, MatchListParams, MatchRepository, SeedMatchParams,
    UpdateMatchParams, WalkoverMatchParams,
};
use crate::error::AppError;

pub struct MatchService {
    match_repo: Arc<dyn MatchRepository>,
}

impl MatchService {
    pub fn new(match_repo: Arc<dyn MatchRepository>) -> Self {
        Self { match_repo }
    }

    pub async fn list_with_details(
        &self,
        params: MatchListParams,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<MatchWithDetails>, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, params.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.match_repo.list_with_details(params).await
    }

    pub async fn count(
        &self,
        params: MatchListParams,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, params.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.match_repo.count(params).await
    }

    // TODO: Method is used internally by update, seed, start, complete, and walkover methods for RBAC checks
    #[allow(dead_code)]
    pub async fn find_by_id(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, match_.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        Ok(match_)
    }

    pub async fn find_by_id_with_details(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<MatchWithDetails, AppError> {
        let match_ = self.match_repo.find_by_id_with_details(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, match_.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        Ok(match_)
    }

    pub async fn create(
        &self,
        tournament_id: Uuid,
        params: CreateMatchParams,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Match, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Validate that round belongs to the tournament
        let _phase_id = self
            .match_repo
            .find_phase_by_round_id(params.round_id)
            .await?;
        // TODO: Validate phase belongs to tournament

        self.match_repo.create(tournament_id, params).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        params: UpdateMatchParams,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, match_.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Can only update matches that are not completed or walkover
        if match_.status == MatchStatus::Completed || match_.status == MatchStatus::Walkover {
            return Err(AppError::BadRequest(
                "Cannot update a completed or walkover match".to_string(),
            ));
        }

        self.match_repo.update(id, params).await
    }

    pub async fn seed(
        &self,
        id: Uuid,
        params: SeedMatchParams,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, match_.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Can only seed matches that are not completed or walkover
        if match_.status == MatchStatus::Completed || match_.status == MatchStatus::Walkover {
            return Err(AppError::BadRequest(
                "Cannot seed a completed or walkover match".to_string(),
            ));
        }

        // Validate that pairs belong to the tournament
        if let Some(_pair_id) = params.pair_a_id {
            // TODO: Validate pair belongs to tournament
        }
        if let Some(_pair_id) = params.pair_b_id {
            // TODO: Validate pair belongs to tournament
        }

        self.match_repo.seed(id, params).await
    }

    pub async fn start(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, match_.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Can only start pending matches
        if match_.status != MatchStatus::Pending {
            return Err(AppError::BadRequest(
                "Can only start pending matches".to_string(),
            ));
        }

        // Validate that both pairs are set
        if match_.pair_a_id.is_none() || match_.pair_b_id.is_none() {
            return Err(AppError::BadRequest("Match not fully seeded".to_string()));
        }

        self.match_repo.start(id).await
    }

    pub async fn complete(
        &self,
        id: Uuid,
        params: CompleteMatchParams,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, match_.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Can only complete ongoing matches
        if match_.status != MatchStatus::Ongoing {
            return Err(AppError::BadRequest(
                "Can only complete ongoing matches".to_string(),
            ));
        }

        self.match_repo.complete(id, params).await
    }

    pub async fn walkover(
        &self,
        id: Uuid,
        params: WalkoverMatchParams,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, match_.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Can only walkover pending or ongoing matches
        if match_.status != MatchStatus::Pending && match_.status != MatchStatus::Ongoing {
            return Err(AppError::BadRequest(
                "Can only walkover pending or ongoing matches".to_string(),
            ));
        }

        self.match_repo.walkover(id, params).await
    }

    pub async fn generate_bracket(
        &self,
        tournament_id: Uuid,
        phase_id: Uuid,
        rounds: Vec<(String, i16, i16)>, // (name, sequence, match_count)
        points_to_win: i16,
        second_place_slots: i16,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<(Uuid, String, i16, Vec<(Uuid, Option<Uuid>, Option<String>)>)>, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Validate phase and check it belongs to the tournament
        let (_, phase_type, phase_tournament_id) =
            self.match_repo.find_phase_by_id(phase_id).await?;
        if phase_tournament_id != tournament_id {
            return Err(AppError::BadRequest(
                "Phase does not belong to the specified tournament".to_string(),
            ));
        }

        // Validate phase type - should be knockout or playoff
        if phase_type != "knockout" && phase_type != "playoff" {
            return Err(AppError::BadRequest(
                "Bracket generation is only available for knockout and playoff phases".to_string(),
            ));
        }

        // Validate second_place_slots
        if second_place_slots < 0 {
            return Err(AppError::BadRequest(
                "second_place_slots must be non-negative".to_string(),
            ));
        }

        self.match_repo
            .generate_bracket(phase_id, rounds, points_to_win, second_place_slots)
            .await
    }
}
