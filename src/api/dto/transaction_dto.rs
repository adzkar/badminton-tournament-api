use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct TransactionQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub include_deleted: bool,
    #[serde(default)]
    pub player_id: Option<Uuid>,
    #[serde(default)]
    pub community_id: Option<Uuid>,
    #[serde(default)]
    pub transaction_type: Option<i32>,
}

#[derive(Serialize)]
pub struct TransactionDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player_id: Uuid,
    pub player_name: String,
    pub community_name: String,
    pub transaction_type: i16,
    pub transaction_type_name: String,
    pub payment_method: String,
    pub amount: i32,
    pub running_balance: Option<i64>,
    pub notes: Option<String>,
    pub transacted_at: NaiveDate,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    /// Prize rank whose payout wrote this row (ADR-0014); such rows change
    /// only through mark-as-paid and void.
    pub prize_rank_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct CreateTransactionDto {
    pub player_id: Uuid,
    pub transaction_type: i32,
    pub payment_method: String,
    pub amount: i32,
    pub notes: Option<String>,
    pub transacted_at: NaiveDate,
}

#[derive(Deserialize)]
pub struct UpdateTransactionDto {
    pub player_id: Option<Uuid>,
    pub transaction_type: Option<i32>,
    pub payment_method: Option<String>,
    pub amount: Option<i32>,
    pub notes: Option<String>,
    pub transacted_at: Option<NaiveDate>,
}
