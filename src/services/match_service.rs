use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::match_model::{Match, MatchStatus, MatchWithDetails};
use crate::domain::repositories::court_repository::CourtRepository;
use crate::domain::repositories::group_member_repository::GroupMemberRepository;
use crate::domain::repositories::group_standing_repository::MatchStandingResult;
use crate::domain::repositories::match_repository::{
    CompleteMatchParams, CorrectScoreParams, CreateMatchParams, MatchListParams, MatchRepository,
    SeedMatchParams, UpdateMatchParams, WalkoverMatchParams,
};
use crate::domain::repositories::player_pair_repository::PlayerPairRepository;
use crate::error::AppError;
use crate::services::group_standing_service::GroupStandingService;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Debug, Clone)]
pub struct MatchOperationContext {
    pub tournament_id: Uuid,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

pub struct MatchService {
    match_repo: Arc<dyn MatchRepository>,
    player_pair_repo: Arc<dyn PlayerPairRepository>,
    court_repo: Arc<dyn CourtRepository>,
    group_member_repo: Option<Arc<dyn GroupMemberRepository>>,
    group_standing_service: Option<Arc<GroupStandingService>>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl MatchService {
    pub fn new(
        match_repo: Arc<dyn MatchRepository>,
        player_pair_repo: Arc<dyn PlayerPairRepository>,
        court_repo: Arc<dyn CourtRepository>,
        group_member_repo: Option<Arc<dyn GroupMemberRepository>>,
        group_standing_service: Option<Arc<GroupStandingService>>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            match_repo,
            player_pair_repo,
            court_repo,
            group_member_repo,
            group_standing_service,
            access_policy,
        }
    }

    fn actor(context: &MatchOperationContext) -> TournamentActor {
        TournamentActor {
            user_id: context.user_id,
            is_superadmin: context.is_superadmin,
        }
    }

    async fn require_tournament_access(
        &self,
        context: &MatchOperationContext,
        tournament_id: Uuid,
    ) -> Result<(), AppError> {
        self.access_policy
            .require_resource_access(
                Self::actor(context),
                Some(context.tournament_id),
                tournament_id,
            )
            .await
    }

    async fn authorize_match(
        &self,
        id: Uuid,
        context: &MatchOperationContext,
    ) -> Result<Match, AppError> {
        self.access_policy
            .require_access(Self::actor(context), context.tournament_id)
            .await?;

        let match_ = self.match_repo.find_by_id(id).await?;
        if match_.tournament_id != context.tournament_id {
            return Err(AppError::MatchNotFound(id));
        }
        Ok(match_)
    }

    async fn validate_pairs_belong_to_tournament(
        &self,
        pair_ids: Vec<Uuid>,
        tournament_id: Uuid,
    ) -> Result<(), AppError> {
        if pair_ids.is_empty() {
            return Ok(());
        }

        let pairs_belong = self
            .player_pair_repo
            .check_pairs_belong_to_tournament(&pair_ids, tournament_id)
            .await?;
        if !pairs_belong {
            return Err(AppError::BadRequest(
                "One or more pairs do not belong to this tournament".to_string(),
            ));
        }
        Ok(())
    }

    async fn group_stage_standing_effect(
        &self,
        match_: &Match,
        winner_id: Uuid,
        winner_score: i16,
        loser_score: i16,
    ) -> Result<Option<MatchStandingResult>, AppError> {
        let phase_id = match self
            .match_repo
            .find_phase_by_round_id(match_.round_id)
            .await
        {
            Ok(phase_id) => phase_id,
            Err(AppError::RoundNotFound(_)) => return Ok(None),
            Err(error) => return Err(error),
        };
        let (_, phase_type, phase_tournament_id) =
            match self.match_repo.find_phase_by_id(phase_id).await {
                Ok(phase) => phase,
                Err(AppError::PhaseNotFound(_)) => return Ok(None),
                Err(error) => return Err(error),
            };
        if phase_type != "group" {
            return Ok(None);
        }
        if phase_tournament_id != match_.tournament_id {
            return Err(AppError::BadRequest(
                "match round does not belong to the match tournament".to_string(),
            ));
        }

        let loser_id = if match_.pair_a_id == Some(winner_id) {
            match_.pair_b_id
        } else if match_.pair_b_id == Some(winner_id) {
            match_.pair_a_id
        } else {
            return Err(AppError::BadRequest(
                "Winner must be one of the pairs in this match".to_string(),
            ));
        };
        let Some(loser_id) = loser_id else {
            return Err(AppError::BadRequest("Match not fully seeded".to_string()));
        };
        let Some(group_member_repo) = &self.group_member_repo else {
            return Ok(None);
        };

        let Some(group_id) = group_member_repo.find_group_by_pair(winner_id).await? else {
            return Ok(None);
        };
        let loser_group_id = group_member_repo.find_group_by_pair(loser_id).await?;
        if loser_group_id != Some(group_id) {
            return Ok(None);
        }

        Ok(Some(MatchStandingResult {
            group_id,
            winner_pair_id: winner_id,
            loser_pair_id: loser_id,
            winner_score,
            loser_score,
        }))
    }

    async fn validate_court_belongs_to_tournament(
        &self,
        court_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<(), AppError> {
        let court = self.court_repo.find_by_id(court_id).await?;
        if court.tournament_id != tournament_id {
            return Err(AppError::BadRequest(
                "Court does not belong to this tournament".to_string(),
            ));
        }
        Ok(())
    }

    fn validate_minimum_result_scores(winner_score: i16, loser_score: i16) -> Result<(), AppError> {
        if winner_score < 0 || loser_score < 0 {
            return Err(AppError::BadRequest(
                "Scores cannot be negative".to_string(),
            ));
        }
        if winner_score <= loser_score {
            return Err(AppError::BadRequest(
                "Winner score must be greater than loser score".to_string(),
            ));
        }
        Ok(())
    }

    fn validate_wiring_shape(
        phase_type: &str,
        round_sequence: i16,
        max_round_sequence: i16,
        has_wiring: bool,
    ) -> Result<(), AppError> {
        if phase_type == "group" {
            if has_wiring {
                return Err(AppError::BadRequest(
                    "Group matches cannot have next-match wiring".to_string(),
                ));
            }
            return Ok(());
        }

        if phase_type != "knockout" && phase_type != "playoff" {
            return Ok(());
        }

        let is_final_round = round_sequence == max_round_sequence;
        if is_final_round && has_wiring {
            return Err(AppError::BadRequest(
                "Matches in the final round cannot have next-match wiring".to_string(),
            ));
        }
        if !is_final_round && !has_wiring {
            return Err(AppError::BadRequest(
                "Non-final knockout or playoff matches require next_match_id and next_match_slot"
                    .to_string(),
            ));
        }

        Ok(())
    }

    pub async fn list_with_details(
        &self,
        params: MatchListParams,
        context: MatchOperationContext,
    ) -> Result<Vec<MatchWithDetails>, AppError> {
        self.require_tournament_access(&context, params.tournament_id)
            .await?;

        self.match_repo.list_with_details(params).await
    }

    pub async fn count(
        &self,
        params: MatchListParams,
        context: MatchOperationContext,
    ) -> Result<u64, AppError> {
        self.require_tournament_access(&context, params.tournament_id)
            .await?;

        self.match_repo.count(params).await
    }

    /// List matches for the intentional public viewer surface.
    pub async fn list_public_with_details(
        &self,
        params: MatchListParams,
    ) -> Result<Vec<MatchWithDetails>, AppError> {
        self.match_repo.list_with_details(params).await
    }

    /// Count matches for the intentional public viewer surface.
    pub async fn count_public(&self, params: MatchListParams) -> Result<u64, AppError> {
        self.match_repo.count(params).await
    }

    /// Find one match for the public viewer surface while preserving path-resource binding.
    pub async fn find_public_by_id_with_details(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
    ) -> Result<MatchWithDetails, AppError> {
        let match_ = self.match_repo.find_by_id_with_details(id, true).await?;
        if match_.tournament_id != path_tournament_id {
            return Err(AppError::MatchNotFound(id));
        }
        Ok(match_)
    }

    pub async fn find_by_id(
        &self,
        id: Uuid,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.authorize_match(id, &context).await?;

        Ok(match_)
    }

    pub async fn find_by_id_with_details(
        &self,
        id: Uuid,
        context: MatchOperationContext,
    ) -> Result<MatchWithDetails, AppError> {
        self.access_policy
            .require_access(Self::actor(&context), context.tournament_id)
            .await?;

        let match_ = self.match_repo.find_by_id_with_details(id, false).await?;
        if match_.tournament_id != context.tournament_id {
            return Err(AppError::MatchNotFound(id));
        }

        Ok(match_)
    }

    pub async fn create(
        &self,
        tournament_id: Uuid,
        params: CreateMatchParams,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        self.require_tournament_access(&context, tournament_id)
            .await?;

        // Validate that the round's phase belongs to the tournament
        let phase_id = self
            .match_repo
            .find_phase_by_round_id(params.round_id)
            .await?;
        let (_, phase_type, phase_tournament_id) =
            self.match_repo.find_phase_by_id(phase_id).await?;
        if phase_tournament_id != tournament_id {
            return Err(AppError::BadRequest(
                "Round does not belong to this tournament".to_string(),
            ));
        }

        let has_next_match = params.next_match_id.is_some();
        let has_next_slot = params.next_match_slot.is_some();
        if has_next_match != has_next_slot {
            return Err(AppError::BadRequest(
                "next_match_id and next_match_slot must be provided together".to_string(),
            ));
        }

        let (round_sequence, max_round_sequence) = self
            .match_repo
            .find_round_sequence_and_max_in_phase(params.round_id)
            .await?;
        Self::validate_wiring_shape(
            &phase_type,
            round_sequence,
            max_round_sequence,
            has_next_match,
        )?;

        let pair_ids: Vec<Uuid> = [params.pair_a_id, params.pair_b_id]
            .into_iter()
            .flatten()
            .collect();
        self.validate_pairs_belong_to_tournament(pair_ids, tournament_id)
            .await?;

        if let Some(next_match_id) = params.next_match_id {
            let next_match = self.match_repo.find_by_id(next_match_id).await?;
            if next_match.tournament_id != tournament_id {
                return Err(AppError::BadRequest(
                    "Next match does not belong to this tournament".to_string(),
                ));
            }
        }

        if let Some(court_id) = params.court_id {
            self.validate_court_belongs_to_tournament(court_id, tournament_id)
                .await?;
        }

        self.match_repo.create(tournament_id, params).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        params: UpdateMatchParams,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.authorize_match(id, &context).await?;

        // Can only update matches that are not completed or walkover
        if match_.status == MatchStatus::Completed || match_.status == MatchStatus::Walkover {
            return Err(AppError::BadRequest(
                "Cannot update a completed or walkover match".to_string(),
            ));
        }

        if let Some(court_id) = params.court_id {
            self.validate_court_belongs_to_tournament(court_id, match_.tournament_id)
                .await?;
        }

        self.match_repo.update(id, params).await
    }

    pub async fn seed(
        &self,
        id: Uuid,
        params: SeedMatchParams,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.authorize_match(id, &context).await?;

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
        let match_ = self.authorize_match(id, &context).await?;

        if match_.status == MatchStatus::Completed || match_.status == MatchStatus::Walkover {
            return Err(AppError::BadRequest(
                "Cannot unseed a completed or walkover match".to_string(),
            ));
        }

        if match_.status == MatchStatus::Ongoing {
            return Err(AppError::BadRequest(
                "Cannot unseed an ongoing match".to_string(),
            ));
        }

        self.match_repo.unseed_slot(id, slot).await
    }

    pub async fn start(&self, id: Uuid, context: MatchOperationContext) -> Result<Match, AppError> {
        let match_ = self.authorize_match(id, &context).await?;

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
        let match_ = self.authorize_match(id, &context).await?;

        // Can only complete ongoing matches
        if match_.status != MatchStatus::Ongoing {
            return Err(AppError::BadRequest(
                "Can only complete ongoing matches".to_string(),
            ));
        }

        Self::validate_minimum_result_scores(params.winner_score, params.loser_score)?;

        self.validate_pairs_belong_to_tournament(vec![params.winner_id], match_.tournament_id)
            .await?;

        let standing_effect = self
            .group_stage_standing_effect(
                &match_,
                params.winner_id,
                params.winner_score,
                params.loser_score,
            )
            .await?;
        let result = self
            .match_repo
            .complete(id, params, standing_effect)
            .await?;
        Ok(result)
    }

    pub async fn walkover(
        &self,
        id: Uuid,
        params: WalkoverMatchParams,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.authorize_match(id, &context).await?;

        // Can only walkover pending or ongoing matches
        if match_.status != MatchStatus::Pending && match_.status != MatchStatus::Ongoing {
            return Err(AppError::BadRequest(
                "Can only walkover pending or ongoing matches".to_string(),
            ));
        }

        if params.walkover_reason.trim().is_empty() {
            return Err(AppError::BadRequest(
                "walkover_reason is required".to_string(),
            ));
        }
        Self::validate_minimum_result_scores(params.winner_score, params.loser_score)?;

        self.validate_pairs_belong_to_tournament(vec![params.winner_id], match_.tournament_id)
            .await?;

        let standing_effect = self
            .group_stage_standing_effect(
                &match_,
                params.winner_id,
                params.winner_score,
                params.loser_score,
            )
            .await?;
        let result = self
            .match_repo
            .walkover(id, params, standing_effect)
            .await?;
        Ok(result)
    }

    pub async fn correct_score(
        &self,
        id: Uuid,
        params: CorrectScoreParams,
        context: MatchOperationContext,
    ) -> Result<Match, AppError> {
        let match_ = self.authorize_match(id, &context).await?;

        // Only completed matches can have scores corrected
        if match_.status != MatchStatus::Completed {
            return Err(AppError::BadRequest(
                "Can only correct scores for completed matches".to_string(),
            ));
        }

        Self::validate_minimum_result_scores(params.winner_score, params.loser_score)?;

        // Capture the old result for group standings reversal before overwriting
        let old_winner_id = match_.winner_id;
        let old_loser_id = match_.loser_id;
        let old_winner_score = match_.winner_score;
        let old_loser_score = match_.loser_score;

        self.validate_pairs_belong_to_tournament(vec![params.winner_id], match_.tournament_id)
            .await?;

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
        let match_ = self.authorize_match(id, &context).await?;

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
        self.authorize_match(id, &context).await?;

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
        self.require_tournament_access(&context, tournament_id)
            .await?;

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
