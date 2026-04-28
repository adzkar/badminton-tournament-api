use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

#[derive(Serialize)]
pub struct GroupStandingDto {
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
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct AllGroupStandingsDto {
    pub group_id: Uuid,
    pub group_name: String,
    pub standings: Vec<GroupStandingDto>,
}
