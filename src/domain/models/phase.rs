use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PhaseType {
    Group,
    Playoff,
    Knockout,
}

impl PhaseType {
    pub fn as_str(&self) -> &'static str {
        match self {
            PhaseType::Group => "group",
            PhaseType::Playoff => "playoff",
            PhaseType::Knockout => "knockout",
        }
    }
}

impl std::str::FromStr for PhaseType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "group" => Ok(PhaseType::Group),
            "playoff" => Ok(PhaseType::Playoff),
            "knockout" => Ok(PhaseType::Knockout),
            _ => Err(format!(
                "Invalid phase_type: {}. Must be one of: group, playoff, knockout",
                s
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Phase {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub phase_type: PhaseType,
    pub name: String,
    pub sequence: i16,
    // TODO: Field is used in infrastructure layer mapping but not directly in domain model
    #[allow(dead_code)]
    pub second_place_slots: Option<i16>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
