use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct TournamentListQueryParams {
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
pub struct TournamentListDto {
    pub id: Uuid,
    pub name: String,
    pub started_at: Option<NaiveDate>,
    pub ended_at: Option<NaiveDate>,
    pub registration_fee: i32,
    pub shuttle_deposit: i32,
    pub shuttle_price: i32,
    pub status: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct CreateTournamentDto {
    pub name: String,
    pub started_at: Option<NaiveDate>,
    pub ended_at: Option<NaiveDate>,
    #[serde(default)]
    pub registration_fee: i32,
    #[serde(default)]
    pub shuttle_deposit: i32,
    #[serde(default)]
    pub shuttle_price: i32,
    #[serde(default = "default_status")]
    pub status: String,
    pub created_by: Option<Uuid>,
}

fn default_status() -> String {
    "draft".to_string()
}

#[derive(Deserialize)]
pub struct UpdateTournamentDto {
    pub name: Option<String>,
    pub started_at: Option<Option<NaiveDate>>,
    pub ended_at: Option<Option<NaiveDate>>,
    pub registration_fee: Option<i32>,
    pub shuttle_deposit: Option<i32>,
    pub shuttle_price: Option<i32>,
    pub status: Option<String>,
}

#[derive(Serialize)]
pub struct TournamentDetailDto {
    pub id: Uuid,
    pub name: String,
    pub started_at: Option<NaiveDate>,
    pub ended_at: Option<NaiveDate>,
    pub registration_fee: i32,
    pub shuttle_deposit: i32,
    pub shuttle_price: i32,
    pub status: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
