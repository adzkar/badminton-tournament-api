use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Advancement {
    DirectKnockout,
    Playoff,
    Eliminated,
}

impl Advancement {
    pub fn as_str(&self) -> &'static str {
        match self {
            Advancement::DirectKnockout => "direct_knockout",
            Advancement::Playoff => "playoff",
            Advancement::Eliminated => "eliminated",
        }
    }
}

impl std::str::FromStr for Advancement {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "direct_knockout" => Ok(Advancement::DirectKnockout),
            "playoff" => Ok(Advancement::Playoff),
            "eliminated" => Ok(Advancement::Eliminated),
            _ => Err(format!(
                "Invalid advancement: {}. Must be one of: direct_knockout, playoff, eliminated",
                s
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SecondPlaceRanking {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub pair_id: Uuid,
    pub group_id: Uuid,
    pub rank: Option<i16>,
    pub advancement: Option<Advancement>,
    #[allow(dead_code)]
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PlayerInfo {
    pub id: Uuid,
    pub name: String,
    pub community: String,
}

#[derive(Debug, Clone)]
pub struct SecondPlaceRankingWithEnrichment {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub pair_id: Uuid,
    pub group_id: Uuid,
    pub group_name: String,
    pub rank: Option<i16>,
    pub advancement: Option<Advancement>,
    pub player1: PlayerInfo,
    pub player2: PlayerInfo,
    pub updated_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::Advancement;

    #[test]
    fn advancement_uses_documented_snake_case_wire_values() {
        assert_eq!(
            serde_json::to_string(&Advancement::DirectKnockout).expect("serialize advancement"),
            "\"direct_knockout\""
        );
        assert_eq!(
            serde_json::to_string(&Advancement::Playoff).expect("serialize advancement"),
            "\"playoff\""
        );
        assert_eq!(
            serde_json::to_string(&Advancement::Eliminated).expect("serialize advancement"),
            "\"eliminated\""
        );
        assert_eq!(
            serde_json::from_str::<Advancement>("\"direct_knockout\"")
                .expect("deserialize advancement"),
            Advancement::DirectKnockout
        );
    }
}
