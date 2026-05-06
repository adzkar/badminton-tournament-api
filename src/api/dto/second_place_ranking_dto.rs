use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

#[derive(Serialize)]
pub struct PlayerInfoDto {
    pub id: Uuid,
    pub name: String,
    pub community: String,
}

#[derive(Serialize)]
pub struct SecondPlaceRankingDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub pair_id: Uuid,
    pub group_id: Uuid,
    pub group_name: String,
    pub rank: Option<i16>,
    pub advancement: Option<String>,
    pub player1: PlayerInfoDto,
    pub player2: PlayerInfoDto,
    pub updated_at: DateTime<Utc>,
}
