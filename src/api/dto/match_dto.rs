use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize)]
pub struct CommunityDto {
    pub id: Uuid,
    pub name: String,
}

#[derive(Serialize)]
pub struct PlayerDto {
    pub id: Uuid,
    pub name: String,
    pub community: Option<CommunityDto>,
}

#[derive(Serialize)]
pub struct GroupDto {
    pub id: Uuid,
    pub name: String,
}

#[derive(Serialize)]
pub struct PairDto {
    pub id: Uuid,
    pub player_1: Option<PlayerDto>,
    pub player_2: Option<PlayerDto>,
    pub group: Option<GroupDto>,
}

#[derive(Serialize)]
pub struct RoundDto {
    pub id: Uuid,
    pub name: String,
}

#[derive(Serialize)]
pub struct CourtDto {
    pub id: Uuid,
    pub name: String,
}

#[derive(Deserialize)]
pub struct MatchQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    pub phase_id: Option<Uuid>,
    pub round_id: Option<Uuid>,
    pub status: Option<String>,
    pub court_id: Option<Uuid>,
    pub pair_id: Option<Uuid>,
    pub player_id: Option<Uuid>,
    pub community_id: Option<Uuid>,
    pub date: Option<NaiveDate>,
}

#[derive(Serialize)]
pub struct MatchListDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub round_id: Uuid,
    pub pair_a_id: Option<Uuid>,
    pub pair_b_id: Option<Uuid>,
    pub winner_id: Option<Uuid>,
    pub loser_id: Option<Uuid>,
    pub winner_score: Option<i16>,
    pub loser_score: Option<i16>,
    pub next_match_id: Option<Uuid>,
    pub next_match_slot: Option<String>,
    pub court_id: Option<Uuid>,
    pub points_to_win: Option<i16>,
    pub shuttles_used: Option<i16>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub status: String,
    pub walkover_reason: Option<String>,
    pub player_a_id: Option<Uuid>,
    pub player_a2_id: Option<Uuid>,
    pub player_b_id: Option<Uuid>,
    pub player_b2_id: Option<Uuid>,
    pub community_a_id: Option<Uuid>,
    pub community_b_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct MatchDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub round_id: RoundDto,
    pub pair_a: Option<PairDto>,
    pub pair_b: Option<PairDto>,
    pub winner_id: Option<Uuid>,
    pub loser_id: Option<Uuid>,
    pub winner_score: Option<i16>,
    pub loser_score: Option<i16>,
    pub next_match_id: Option<Uuid>,
    pub next_match_slot: Option<String>,
    pub court: Option<CourtDto>,
    pub points_to_win: Option<i16>,
    pub shuttles_used: Option<i16>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub status: String,
    pub walkover_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct CreateMatchDto {
    pub round_id: Uuid,
    pub next_match_id: Option<Uuid>,
    pub next_match_slot: Option<String>,
    pub pair_a_id: Option<Uuid>,
    pub pair_b_id: Option<Uuid>,
    pub court_id: Option<Uuid>,
    pub points_to_win: Option<i16>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub shuttles_used: Option<i16>,
}

#[derive(Deserialize)]
pub struct UpdateMatchDto {
    pub court_id: Option<Uuid>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub points_to_win: Option<i16>,
    pub shuttles_used: Option<i16>,
}

#[derive(Deserialize)]
pub struct SeedMatchDto {
    pub pair_a_id: Option<Uuid>,
    pub pair_b_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct CompleteMatchDto {
    pub winner_id: Uuid,
    pub winner_score: i16,
    pub loser_score: i16,
    pub shuttles_used: Option<i16>,
}

#[derive(Deserialize)]
pub struct CorrectScoreDto {
    pub winner_id: Uuid,
    pub winner_score: i16,
    pub loser_score: i16,
    pub shuttles_used: Option<i16>,
}

#[derive(Deserialize)]
pub struct WalkoverMatchDto {
    pub winner_id: Uuid,
    pub walkover_reason: String,
    pub shuttles_used: Option<i16>,
}

#[derive(Serialize)]
pub struct CorrectedMatchDto {
    #[serde(flatten)]
    pub match_: MatchListDto,
    pub manual_prize_review_required: bool,
}

#[derive(Deserialize)]
pub struct GenerateBracketDto {
    pub phase_id: Uuid,
    pub rounds: Vec<BracketRoundDto>,
    pub second_place_slots: i16,
    pub include_third_place_match: bool,
}

#[derive(Deserialize)]
pub struct BracketRoundDto {
    pub name: String,
    pub sequence: i16,
    pub match_count: i16,
    pub points_to_win: i16,
}

#[derive(Serialize)]
pub struct GeneratedBracketDto {
    pub phase_id: Uuid,
    pub rounds_created: i16,
    pub matches_created: i16,
    pub rounds: Vec<GeneratedRoundDto>,
}

#[derive(Serialize)]
pub struct GeneratedRoundDto {
    pub id: Uuid,
    pub name: String,
    pub sequence: i16,
    pub matches: Vec<GeneratedMatchDto>,
}

#[derive(Serialize)]
pub struct GeneratedMatchDto {
    pub id: Uuid,
    pub next_match_id: Option<Uuid>,
    pub next_match_slot: Option<String>,
}
