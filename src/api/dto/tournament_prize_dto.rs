use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct TournamentPrizeQueryParams {
    #[serde(default)]
    pub include_deleted: bool,
}

#[derive(Serialize)]
pub struct TournamentPrizeDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub rank: i32,
    pub amount: i32,
    pub max_pairs: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

fn default_max_pairs() -> i32 {
    1
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TournamentPrizeCreateDto {
    pub rank: i32,
    pub amount: i32,
    #[serde(default = "default_max_pairs")]
    pub max_pairs: i32,
}

/// Rank is the configuration's identity and cannot be changed; delete and
/// recreate the configuration to move it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TournamentPrizeUpdateDto {
    pub amount: Option<i32>,
    pub max_pairs: Option<i32>,
}
