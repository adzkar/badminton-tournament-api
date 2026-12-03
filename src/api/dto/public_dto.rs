use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::api::dto::match_dto::{CourtDto, PairDto, RoundDto as MatchRoundDto};
use crate::api::dto::player_dto::CommunityDto as PlayerCommunityDto;
use crate::domain::models::phase::PhaseType;

/// Public tournament detail containing only the fields needed by the viewer schedule.
#[derive(Serialize)]
pub struct PublicTournamentDto {
    pub id: Uuid,
    pub name: String,
    pub started_at: Option<NaiveDate>,
    pub ended_at: Option<NaiveDate>,
    pub status: String,
}

/// Public community reference without administrative metadata.
#[derive(Serialize)]
pub struct PublicCommunityDto {
    pub id: Uuid,
    pub name: String,
}

/// Public court reference without deletion or administrative metadata.
#[derive(Serialize)]
pub struct PublicCourtDto {
    pub id: Uuid,
    pub name: String,
}

/// Public phase summary used to organize the viewer schedule.
#[derive(Serialize)]
pub struct PublicPhaseDto {
    pub id: Uuid,
    pub name: String,
    pub sequence: i16,
    pub phase_type: PhaseType,
}

/// Public round parent-phase reference.
#[derive(Serialize)]
pub struct PublicRoundPhaseDto {
    pub id: Uuid,
    pub name: String,
}

/// Public round summary used by the viewer bracket and schedule.
#[derive(Serialize)]
pub struct PublicRoundDto {
    pub id: Uuid,
    pub phase: PublicRoundPhaseDto,
    pub name: String,
    pub sequence: i16,
}

/// Public player list entry without phone numbers, registration state, or administrative metadata.
#[derive(Serialize)]
pub struct PublicPlayerDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub community: PlayerCommunityDto,
    pub name: String,
}

/// Public player reference inside a player pair.
#[derive(Serialize)]
pub struct PublicPairPlayerDto {
    pub id: Uuid,
    pub name: String,
    pub community: crate::api::dto::community_dto::CommunitySummaryDto,
}

/// Public player-pair list entry without administrative notes, registration state, or metadata.
#[derive(Serialize)]
pub struct PublicPlayerPairDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player1: PublicPairPlayerDto,
    pub player2: PublicPairPlayerDto,
    pub status: crate::api::dto::player_pair_dto::PlayerPairStatus,
}

/// Public player reference inside a group member.
#[derive(Serialize)]
pub struct PublicGroupPlayerDto {
    pub id: Uuid,
    pub name: String,
    pub community: String,
}

/// Public group membership entry.
#[derive(Serialize)]
pub struct PublicGroupMemberDto {
    pub id: Uuid,
    pub pair_id: Uuid,
    pub player1: PublicGroupPlayerDto,
    pub player2: PublicGroupPlayerDto,
}

/// Public group summary without administrative metadata.
#[derive(Serialize)]
pub struct PublicGroupDto {
    pub id: Uuid,
    pub name: String,
    pub members: Vec<PublicGroupMemberDto>,
}

/// Public match representation containing schedule and score data without administrative metadata.
#[derive(Serialize)]
pub struct PublicMatchDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub round_id: MatchRoundDto,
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
}

/// Public group-standing row without administrative update metadata.
#[derive(Serialize)]
pub struct PublicGroupStandingDto {
    pub id: Uuid,
    pub group_id: Uuid,
    pub pair_id: Uuid,
    pub matches_played: i16,
    pub wins: i16,
    pub losses: i16,
    pub pf: i16,
    pub pa: i16,
    pub pd: i16,
    pub position: Option<i16>,
    pub tiebreak_method: Option<String>,
}

/// Public standings for one group.
#[derive(Serialize)]
pub struct PublicAllGroupStandingsDto {
    pub group_id: Uuid,
    pub group_name: String,
    pub standings: Vec<PublicGroupStandingDto>,
}

/// Public player reference inside second-place rankings.
#[derive(Serialize)]
pub struct PublicRankingPlayerDto {
    pub id: Uuid,
    pub name: String,
    pub community: String,
}

/// Public second-place ranking without administrative metadata.
#[derive(Serialize)]
pub struct PublicSecondPlaceRankingDto {
    pub pair_id: Uuid,
    pub group_id: Uuid,
    pub group_name: String,
    pub rank: Option<i16>,
    pub advancement: Option<String>,
    pub player1: PublicRankingPlayerDto,
    pub player2: PublicRankingPlayerDto,
}

/// Public QR-registration confirmation without device information or attribution details.
#[derive(Serialize)]
pub struct PublicRegistrationDto {
    pub player_id: Uuid,
    pub tournament_id: Uuid,
    pub registered_at: DateTime<Utc>,
}
