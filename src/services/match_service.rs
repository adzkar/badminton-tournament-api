use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::match_model::{Match, MatchStatus, MatchWithDetails};
use crate::domain::repositories::group_member_repository::GroupMemberRepository;
use crate::domain::repositories::match_repository::{
    CompleteMatchParams, CorrectScoreParams, CreateMatchParams, MatchListParams, MatchRepository,
    SeedMatchParams, UpdateMatchParams, WalkoverMatchParams,
};
use crate::domain::repositories::player_pair_repository::PlayerPairRepository;
use crate::error::AppError;
use crate::services::group_standing_service::GroupStandingService;

#[derive(Debug, Clone)]
pub struct MatchOperationContext {
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

pub struct MatchService {
    match_repo: Arc<dyn MatchRepository>,
    player_pair_repo: Arc<dyn PlayerPairRepository>,
    group_member_repo: Option<Arc<dyn GroupMemberRepository>>,
    group_standing_service: Option<Arc<GroupStandingService>>,
}

impl MatchService {
    pub fn new(
        match_repo: Arc<dyn MatchRepository>,
        player_pair_repo: Arc<dyn PlayerPairRepository>,
        group_member_repo: Option<Arc<dyn GroupMemberRepository>>,
        group_standing_service: Option<Arc<GroupStandingService>>,
    ) -> Self {
        Self {
            match_repo,
            player_pair_repo,
            group_member_repo,
            group_standing_service,
        }
    }

    pub async fn list_with_details(
        &self,
        params: MatchListParams,
        context: MatchOperationContext,
    ) -> Result<Vec<MatchWithDetails>, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, params.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            }
            // unauthenticated callers (user_id = None) are allowed public read access
        }

        self.match_repo.list_with_details(params).await
    }

    pub async fn count(
        &self,
        params: MatchListParams,
        context: MatchOperationContext,
    ) -> Result<u64, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, params.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            }
            // unauthenticated callers (user_id = None) are allowed public read access
        }

        self.match_repo.count(params).await
    }

    // TODO: Method is used internally by update, seed, start, complete, and walkover methods for RBAC checks
    #[allow(dead_code)]
    pub async fn find_by_id(
        &self,
        id: Uuid,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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
        context: MatchOperationContext,
    ) -> Result<MatchWithDetails, AppError> {
        let match_ = self.match_repo.find_by_id_with_details(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .match_repo
                    .check_tournament_access(uid, match_.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            }
            // unauthenticated callers (user_id = None) are allowed public read access
        }

        Ok(match_)
    }

    pub async fn create(
        &self,
        tournament_id: Uuid,
        params: CreateMatchParams,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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
        let pair_ids_to_check: Vec<Uuid> = [params.pair_a_id, params.pair_b_id]
            .into_iter()
            .flatten()
            .collect();

        if !pair_ids_to_check.is_empty() {
            let pairs_belong = self
                .player_pair_repo
                .check_pairs_belong_to_tournament(&pair_ids_to_check, match_.tournament_id)
                .await?;
            if !pairs_belong {
                return Err(AppError::BadRequest(
                    "One or more pairs do not belong to this tournament".to_string(),
                ));
            }
        }

        self.match_repo.seed(id, params).await
    }

    pub async fn unseed_slot(
        &self,
        id: Uuid,
        slot: char,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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

        // Cannot unseed completed or walkover matches
        if match_.status == MatchStatus::Completed || match_.status == MatchStatus::Walkover {
            return Err(AppError::BadRequest(
                "Cannot unseed a completed or walkover match".to_string(),
            ));
        }

        // Cannot unseed ongoing matches
        if match_.status == MatchStatus::Ongoing {
            return Err(AppError::BadRequest(
                "Cannot unseed an ongoing match".to_string(),
            ));
        }

        self.match_repo.unseed_slot(id, slot).await
    }

    pub async fn start(&self, id: Uuid, context: MatchOperationContext) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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

        let result = self.match_repo.complete(id, params.clone()).await?;

        // Update group standings if this is a group match
        if let (
            Some(winner_id),
            Some(loser_id),
            Some(group_member_repo),
            Some(group_standing_service),
        ) = (
            result.winner_id,
            result.loser_id,
            &self.group_member_repo,
            &self.group_standing_service,
        ) {
            // Find group_id for winner
            if let Ok(Some(group_id)) = group_member_repo.find_group_by_pair(winner_id).await {
                // Verify loser is in the same group
                if let Ok(Some(loser_group_id)) =
                    group_member_repo.find_group_by_pair(loser_id).await
                {
                    if group_id == loser_group_id {
                        // Update standings incrementally
                        let _ = group_standing_service
                            .update_standings_after_match(
                                group_id,
                                winner_id,
                                loser_id,
                                params.winner_score,
                                params.loser_score,
                            )
                            .await;
                    }
                }
            }
        }

        Ok(result)
    }

    pub async fn walkover(
        &self,
        id: Uuid,
        params: WalkoverMatchParams,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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

        let result = self.match_repo.walkover(id, params.clone()).await?;

        // Update group standings if this is a group match
        if let (
            Some(winner_id),
            Some(loser_id),
            Some(group_member_repo),
            Some(group_standing_service),
        ) = (
            result.winner_id,
            result.loser_id,
            &self.group_member_repo,
            &self.group_standing_service,
        ) {
            // Find group_id for winner
            if let Ok(Some(group_id)) = group_member_repo.find_group_by_pair(winner_id).await {
                // Verify loser is in the same group
                if let Ok(Some(loser_group_id)) =
                    group_member_repo.find_group_by_pair(loser_id).await
                {
                    if group_id == loser_group_id {
                        // Update standings incrementally
                        let _ = group_standing_service
                            .update_standings_after_match(
                                group_id,
                                winner_id,
                                loser_id,
                                params.winner_score,
                                params.loser_score,
                            )
                            .await;
                    }
                }
            }
        }

        Ok(result)
    }

    pub async fn correct_score(
        &self,
        id: Uuid,
        params: CorrectScoreParams,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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

        // Only completed matches can have scores corrected
        if match_.status != MatchStatus::Completed {
            return Err(AppError::BadRequest(
                "Can only correct scores for completed matches".to_string(),
            ));
        }

        // Capture the old result for group standings reversal before overwriting
        let old_winner_id = match_.winner_id;
        let old_loser_id = match_.loser_id;
        let old_winner_score = match_.winner_score;
        let old_loser_score = match_.loser_score;

        let result = self.match_repo.correct_score(id, params.clone()).await?;

        // Reverse old group standings then apply new result if this is a group match
        if let (
            Some(old_winner),
            Some(old_loser),
            Some(old_ws),
            Some(old_ls),
            Some(new_winner_id),
            Some(new_loser_id),
            Some(group_member_repo),
            Some(group_standing_service),
        ) = (
            old_winner_id,
            old_loser_id,
            old_winner_score,
            old_loser_score,
            result.winner_id,
            result.loser_id,
            &self.group_member_repo,
            &self.group_standing_service,
        ) {
            if let Ok(Some(group_id)) = group_member_repo.find_group_by_pair(new_winner_id).await {
                if let Ok(Some(loser_group_id)) =
                    group_member_repo.find_group_by_pair(new_loser_id).await
                {
                    if group_id == loser_group_id {
                        let _ = group_standing_service
                            .reverse_standings_after_match(
                                group_id, old_winner, old_loser, old_ws, old_ls,
                            )
                            .await;
                        let _ = group_standing_service
                            .update_standings_after_match(
                                group_id,
                                new_winner_id,
                                new_loser_id,
                                params.winner_score,
                                params.loser_score,
                            )
                            .await;
                    }
                }
            }
        }

        Ok(result)
    }

    pub async fn reset(&self, id: Uuid, context: MatchOperationContext) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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

        // Can only reset ongoing, completed, or walkover matches
        if match_.status == MatchStatus::Pending {
            return Err(AppError::BadRequest(
                "Cannot reset a match that is already pending".to_string(),
            ));
        }

        self.match_repo.reset(id).await
    }

    pub async fn clear_schedule(
        &self,
        id: Uuid,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.match_repo.find_by_id(id).await?;

        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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

        self.match_repo.clear_schedule(id).await
    }

    pub async fn generate_bracket(
        &self,
        tournament_id: Uuid,
        phase_id: Uuid,
        rounds: Vec<(String, i16, i16, i16)>, // (name, sequence, match_count, points_to_win)
        second_place_slots: i16,
        include_third_place_match: bool,
        context: MatchOperationContext,
    ) -> Result<Vec<(Uuid, String, i16, Vec<(Uuid, Option<Uuid>, Option<String>)>)>, AppError> {
        // RBAC check: non-superadmin must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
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
            .generate_bracket(
                phase_id,
                rounds,
                second_place_slots,
                include_third_place_match,
            )
            .await
    }
}
