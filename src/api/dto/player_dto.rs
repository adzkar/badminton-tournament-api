use super::common_dto::{default_page, default_page_size};
use super::player_registration_dto::RegistrationStatusDto;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct PlayerQueryParams {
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
pub struct CommunityDto {
    pub id: Uuid,
    pub name: String,
}

#[derive(Serialize)]
pub struct PlayerDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub community: CommunityDto,
    pub name: String,
    pub phone: Option<String>,
    pub registration: RegistrationStatusDto,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct CreatePlayerDto {
    pub community_id: Uuid,
    pub name: String,
    pub phone: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdatePlayerDto {
    pub community_id: Option<Uuid>,
    pub name: Option<String>,
    pub phone: Option<String>,
}
