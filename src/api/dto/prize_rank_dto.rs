use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct PrizeRankQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub include_deleted: bool,
}

#[derive(Serialize)]
pub struct PlayerInfoDto {
    pub id: Uuid,
    pub name: String,
    pub community: String,
}

#[derive(Serialize)]
pub struct PrizeRankDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub rank: i32,
    pub pair_id: Uuid,
    pub player1: PlayerInfoDto,
    pub player2: PlayerInfoDto,
    pub gross_amount: i32,
    pub shuttle_deduction: i32,
    pub net_amount: i32,
    pub created_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct PrizeRankCreateDto {
    pub rank: i32,
    pub pair_id: Uuid,
    pub gross_amount: i32,
    pub shuttle_deduction: Option<i32>,
}

#[derive(Deserialize)]
pub struct PrizeRankUpdateDto {
    pub rank: Option<i32>,
    pub pair_id: Option<Uuid>,
    pub gross_amount: Option<i32>,
    pub shuttle_deduction: Option<i32>,
}
