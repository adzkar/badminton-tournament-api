use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct PlayerPairListQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub include_deleted: bool,
    #[serde(default)]
    pub tournament_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct PlayerPairListDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player1_id: Uuid,
    pub player2_id: Uuid,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct CreatePlayerPairDto {
    pub tournament_id: Uuid,
    pub player1_id: Uuid,
    pub player2_id: Uuid,
    pub status: String,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdatePlayerPairDto {
    pub player1_id: Option<Uuid>,
    pub player2_id: Option<Uuid>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Serialize)]
pub struct PlayerPairDetailDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player1_id: Uuid,
    pub player2_id: Uuid,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
