use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct CourtQueryParams {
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
pub struct CourtDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub name: String,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct CreateCourtDto {
    pub tournament_id: Uuid,
    pub name: String,
}

#[derive(Deserialize)]
pub struct UpdateCourtDto {
    pub name: Option<String>,
}
