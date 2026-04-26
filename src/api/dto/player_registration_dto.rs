use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, Clone)]
pub struct RegistrationStatusDto {
    pub registered: bool,
    pub registered_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Default)]
pub struct RegisterPlayerDto {
    #[serde(default)]
    pub device_info: Option<String>,
}

#[derive(Serialize)]
pub struct RegistrationDto {
    pub player_id: Uuid,
    pub tournament_id: Uuid,
    pub registered_at: DateTime<Utc>,
    pub registered_by: String,
    pub device_info: Option<String>,
}

#[derive(Serialize)]
pub struct TournamentPlayerDto {
    pub id: Uuid,
    pub name: String,
    pub community: Option<String>,
    pub registration: RegistrationStatusDto,
}

#[derive(Serialize)]
pub struct TournamentPlayerDetailDto {
    pub id: Uuid,
    pub name: String,
    pub community: Option<String>,
    pub tournament: TournamentInfoDto,
    pub registration: RegistrationStatusDto,
}

#[derive(Serialize)]
pub struct TournamentInfoDto {
    pub id: Uuid,
    pub name: String,
}

#[derive(Serialize)]
pub struct RegistrationSummaryDto {
    pub total_players: u64,
    pub registered: u64,
    pub unregistered: u64,
    pub registration_rate: f64,
}

#[derive(Deserialize)]
pub struct TournamentPlayersQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub include_deleted: bool,
}
