use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize)]
pub struct SecondPlaceRankingDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub pair_id: Uuid,
    pub group_id: Uuid,
    pub rank: Option<i16>,
    pub advancement: Option<String>,
    pub updated_at: DateTime<Utc>,
}
