use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::phase::PhaseType;

#[derive(Deserialize)]
pub struct PhaseQueryParams {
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
    pub tournament_id: Uuid,
    pub phase_type: PhaseType,
    pub name: String,
    pub sequence: i16,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub second_place_slots: Option<i16>,
}

#[derive(Deserialize)]
pub struct CreatePhaseDto {
    pub phase_type: PhaseType,
    pub name: String,
    pub sequence: i16,
}

#[derive(Deserialize)]
pub struct UpdatePhaseDto {
    pub phase_type: Option<PhaseType>,
    pub name: Option<String>,
    pub sequence: Option<i16>,
    pub second_place_slots: Option<i16>,
}
