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
    /// Set while the payout is frozen (ADR-0014); the row is then locked.
    pub paid_at: Option<DateTime<Utc>>,
    pub paid_by: Option<Uuid>,
    /// Set by the last void; cleared when the rank is marked as paid again.
    pub voided_at: Option<DateTime<Utc>>,
    pub voided_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Prize placement request. Money fields are system-calculated (ADR-0011):
/// `gross_amount` and `shuttle_deduction` are rejected as unknown fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrizeRankCreateDto {
    pub rank: i32,
    pub pair_id: Uuid,
}

/// Partial placement update. Money fields are rejected as unknown fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrizeRankUpdateDto {
    pub rank: Option<i32>,
    pub pair_id: Option<Uuid>,
}

/// Mark-as-paid request (ADR-0014). Amounts are system-calculated; only the
/// payment method of the payout rows is client input.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrizeRankMarkPaidDto {
    pub payment_method: String,
}
