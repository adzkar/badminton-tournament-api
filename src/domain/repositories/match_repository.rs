use crate::domain::models::match_model::{Match, MatchStatus, MatchWithDetails, NextMatchSlot};
use crate::domain::repositories::group_standing_repository::MatchStandingResult;
use crate::error::AppError;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Clone)]
pub struct MatchListParams {
    pub page: u64,
    pub page_size: u64,
    pub tournament_id: Uuid,
    pub phase_id: Option<Uuid>,
    pub round_id: Option<Uuid>,
    pub status: Option<MatchStatus>,
    pub court_id: Option<Uuid>,
    pub pair_id: Option<Uuid>,
    pub player_id: Option<Uuid>,
    pub community_id: Option<Uuid>,
    pub date: Option<chrono::NaiveDate>,
    pub exclude_deleted_related: bool,
}

#[derive(Clone)]
pub struct CreateMatchParams {
    pub round_id: Uuid,
    pub next_match_id: Option<Uuid>,
    pub next_match_slot: Option<NextMatchSlot>,
    pub pair_a_id: Option<Uuid>,
    pub pair_b_id: Option<Uuid>,
    pub court_id: Option<Uuid>,
    pub points_to_win: Option<i16>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub shuttles_used: Option<i16>,
}

#[derive(Clone)]
pub struct UpdateMatchParams {
    pub court_id: Option<Uuid>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub points_to_win: Option<i16>,
    pub shuttles_used: Option<i16>,
}

#[derive(Clone)]
pub struct SeedMatchParams {
    pub pair_a_id: Option<Uuid>,
    pub pair_b_id: Option<Uuid>,
}

#[derive(Clone)]
pub struct CompleteMatchParams {
    pub winner_id: Uuid,
    pub winner_score: i16,
    pub loser_score: i16,
    pub shuttles_used: Option<i16>,
}

#[derive(Clone)]
pub struct CorrectScoreParams {
    pub winner_id: Uuid,
    pub winner_score: i16,
    pub loser_score: i16,
    pub shuttles_used: Option<i16>,
}

#[derive(Clone, Copy)]
pub struct CorrectScoreContext {
    pub standing_group_id: Option<Uuid>,
    pub corrected_by: Option<Uuid>,
}

#[derive(Clone)]
pub struct WalkoverMatchParams {
    pub winner_id: Uuid,
    pub walkover_reason: String,
    pub winner_score: i16,
    pub loser_score: i16,
}

#[async_trait]
pub trait MatchRepository: Send + Sync {
    async fn list_with_details(
        &self,
        params: MatchListParams,
    ) -> Result<Vec<MatchWithDetails>, AppError>;
    async fn count(&self, params: MatchListParams) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Match, AppError>;
    async fn find_by_id_with_details(
        &self,
        id: Uuid,
        exclude_deleted_related: bool,
    ) -> Result<MatchWithDetails, AppError>;
    async fn create(
        &self,
        tournament_id: Uuid,
        params: CreateMatchParams,
    ) -> Result<Match, AppError>;
    async fn update(&self, id: Uuid, params: UpdateMatchParams) -> Result<Match, AppError>;
    async fn seed(&self, id: Uuid, params: SeedMatchParams) -> Result<Match, AppError>;
    async fn unseed_slot(&self, id: Uuid, slot: char) -> Result<Match, AppError>;
    async fn start(&self, id: Uuid) -> Result<Match, AppError>;
    async fn complete(
        &self,
        id: Uuid,
        params: CompleteMatchParams,
        standing_effect: Option<MatchStandingResult>,
    ) -> Result<Match, AppError>;
    async fn walkover(
        &self,
        id: Uuid,
        params: WalkoverMatchParams,
        standing_effect: Option<MatchStandingResult>,
    ) -> Result<Match, AppError>;
    async fn correct_score(
        &self,
        id: Uuid,
        params: CorrectScoreParams,
        context: CorrectScoreContext,
    ) -> Result<Match, AppError>;
    async fn reset(&self, id: Uuid) -> Result<Match, AppError>;
    async fn clear_schedule(&self, id: Uuid) -> Result<Match, AppError>;
    async fn advance_winner(
        &self,
        match_id: Uuid,
        winner_id: Uuid,
    ) -> Result<Option<Match>, AppError>;
    async fn route_loser_to_third_place(
        &self,
        match_id: Uuid,
        loser_id: Uuid,
    ) -> Result<Option<Match>, AppError>;
    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError>;
    async fn find_phase_by_round_id(&self, round_id: Uuid) -> Result<Uuid, AppError>;
    async fn find_round_sequence_and_max_in_phase(
        &self,
        round_id: Uuid,
    ) -> Result<(i16, i16), AppError>;
    async fn find_phase_by_id(&self, phase_id: Uuid) -> Result<(Uuid, String, Uuid), AppError>; // (phase_id, phase_type, tournament_id)
                                                                                                // TODO: Method will be used for phase type validation in future implementations
    #[allow(dead_code)]
    async fn find_phase_type_by_id(&self, phase_id: Uuid) -> Result<String, AppError>;
    async fn sum_shuttles_used_by_player_ids(
        &self,
        player_ids: &[Uuid],
        tournament_id: Uuid,
    ) -> Result<std::collections::HashMap<Uuid, i32>, AppError>;
    async fn update_denormalized_fields(&self, match_id: Uuid) -> Result<(), AppError>;
    async fn generate_bracket(
        &self,
        phase_id: Uuid,
        rounds: Vec<(String, i16, i16, i16)>, // (name, sequence, match_count, points_to_win)
        second_place_slots: i16,
        include_third_place_match: bool,
    ) -> Result<Vec<(Uuid, String, i16, Vec<(Uuid, Option<Uuid>, Option<String>)>)>, AppError>; // (round_id, name, sequence, matches)
                                                                                                // TODO: Method will be used for head-to-head tiebreaker in group standings
    #[allow(dead_code)]
    async fn find_head_to_head_match(
        &self,
        group_id: Uuid,
        pair_a_id: Uuid,
        pair_b_id: Uuid,
    ) -> Result<Option<Uuid>, AppError>; // Returns winner_id if completed match exists
}
