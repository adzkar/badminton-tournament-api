use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TiebreakMethod {
    Normal,
    Arbitrary,
}

impl TiebreakMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            TiebreakMethod::Normal => "normal",
            TiebreakMethod::Arbitrary => "arbitrary",
        }
    }
}

impl std::str::FromStr for TiebreakMethod {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "normal" => Ok(TiebreakMethod::Normal),
            "arbitrary" => Ok(TiebreakMethod::Arbitrary),
            _ => Err(format!(
                "Invalid tiebreak_method: {}. Must be one of: normal, arbitrary",
                s
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GroupStanding {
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
    pub tiebreak_method: Option<TiebreakMethod>,
    pub updated_at: DateTime<Utc>,
}
