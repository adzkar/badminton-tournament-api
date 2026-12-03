use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct RoundQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub include_deleted: bool,
}

#[derive(Serialize)]
pub struct PhaseDto {
    pub id: Uuid,
    pub name: String,
}

#[derive(Serialize)]
pub struct RoundDto {
    pub id: Uuid,
    pub phase: PhaseDto,
    pub name: String,
    pub sequence: i16,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct CreateRoundDto {
    pub name: String,
    pub sequence: i16,
}

#[derive(Deserialize)]
pub struct UpdateRoundDto {
    pub name: Option<String>,
    pub sequence: Option<i16>,
}
