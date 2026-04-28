use super::common_dto::{default_page, default_page_size};
use super::community_dto::CommunitySummaryDto;
use super::player_registration_dto::RegistrationStatusDto;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum PlayerPairStatus {
    Active,
    Disqualified,
}

#[derive(Serialize)]
pub struct PlayerSummaryDto {
    pub id: String,
    pub name: String,
    pub registration: RegistrationStatusDto,
    pub community: CommunitySummaryDto,
}

#[derive(Deserialize)]
pub struct PlayerPairQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub include_deleted: bool,
    #[serde(default)]
    pub community_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct PlayerPairDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player1: PlayerSummaryDto,
    pub player2: PlayerSummaryDto,
    pub status: PlayerPairStatus,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct CreatePlayerPairDto {
    pub player1_id: Uuid,
    pub player2_id: Uuid,
    pub status: PlayerPairStatus,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdatePlayerPairDto {
    pub player1_id: Option<Uuid>,
    pub player2_id: Option<Uuid>,
    pub status: Option<PlayerPairStatus>,
    pub notes: Option<String>,
}
