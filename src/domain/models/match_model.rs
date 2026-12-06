use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MatchStatus {
    Created,
    Pending,
    Ongoing,
    Completed,
    Walkover,
}

impl MatchStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            MatchStatus::Created => "created",
            MatchStatus::Pending => "pending",
            MatchStatus::Ongoing => "ongoing",
            MatchStatus::Completed => "completed",
            MatchStatus::Walkover => "walkover",
        }
    }
}

impl std::str::FromStr for MatchStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "created" => Ok(MatchStatus::Created),
            "pending" => Ok(MatchStatus::Pending),
            "ongoing" => Ok(MatchStatus::Ongoing),
            "completed" => Ok(MatchStatus::Completed),
            "walkover" => Ok(MatchStatus::Walkover),
            _ => Err(format!(
                "Invalid match_status: {}. Must be one of: created, pending, ongoing, completed, walkover",
                s
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NextMatchSlot {
    PairA,
    PairB,
}

impl NextMatchSlot {
    pub fn as_str(&self) -> &'static str {
        match self {
            NextMatchSlot::PairA => "pair_a",
            NextMatchSlot::PairB => "pair_b",
        }
    }
}

impl std::str::FromStr for NextMatchSlot {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "pair_a" => Ok(NextMatchSlot::PairA),
            "pair_b" => Ok(NextMatchSlot::PairB),
            _ => Err(format!(
                "Invalid next_match_slot: {}. Must be one of: pair_a, pair_b",
                s
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Match {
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
    pub next_match_slot: Option<NextMatchSlot>,
    pub court_id: Option<Uuid>,
    pub points_to_win: Option<i16>,
    pub shuttles_used: Option<i16>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub status: MatchStatus,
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

#[derive(Debug, Clone)]
pub struct MatchWithDetails {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub round_id: Uuid,
    pub round_name: String,
    pub pair_a_id: Option<Uuid>,
    pub pair_b_id: Option<Uuid>,
    pub pair_a_details: Option<PairDetails>,
    pub pair_b_details: Option<PairDetails>,
    pub winner_id: Option<Uuid>,
    pub loser_id: Option<Uuid>,
    pub winner_score: Option<i16>,
    pub loser_score: Option<i16>,
    pub next_match_id: Option<Uuid>,
    pub next_match_slot: Option<NextMatchSlot>,
    pub court_id: Option<Uuid>,
    pub court_name: Option<String>,
    pub points_to_win: Option<i16>,
    pub shuttles_used: Option<i16>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub status: MatchStatus,
    pub walkover_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PairDetails {
    pub player1_id: Uuid,
    pub player1_name: String,
    pub player1_community_id: Uuid,
    pub player1_community_name: String,
    pub player2_id: Uuid,
    pub player2_name: String,
    pub player2_community_id: Uuid,
    pub player2_community_name: String,
    pub group_id: Option<Uuid>,
    pub group_name: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::NextMatchSlot;

    #[test]
    fn next_match_slot_uses_documented_snake_case_wire_values() {
        assert_eq!(
            serde_json::to_string(&NextMatchSlot::PairA).expect("serialize next match slot"),
            "\"pair_a\""
        );
        assert_eq!(
            serde_json::to_string(&NextMatchSlot::PairB).expect("serialize next match slot"),
            "\"pair_b\""
        );
        assert_eq!(
            serde_json::from_str::<NextMatchSlot>("\"pair_a\"")
                .expect("deserialize next match slot"),
            NextMatchSlot::PairA
        );
    }
}
