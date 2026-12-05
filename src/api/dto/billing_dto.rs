use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// Player Billing DTOs

#[derive(Serialize)]
pub struct PlayerOutstandingDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub community_id: Uuid,
    pub community_name: String,
    pub outstanding_items: Vec<OutstandingItemDto>,
    pub total_outstanding: i64,
    pub total_credit: i64,
}

#[derive(Serialize)]
pub struct PlayerReceiptsDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub community_id: Uuid,
    pub community_name: String,
    pub receipts: Vec<ReceiptItemDto>,
    pub total_paid: i64,
    pub total_credit: i64,
}

#[derive(Serialize)]
pub struct PlayerBillingSummaryDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub community_id: Uuid,
    pub community_name: String,
    pub registration_fee: RegistrationFeeDto,
    pub shuttle_cock_usage: ShuttleCockUsageDto,
    pub overall_balance: OverallBalanceDto,
}

// Community Billing DTOs

#[derive(Deserialize)]
pub struct CommunityBillingQueryParams {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

impl Default for CommunityBillingQueryParams {
    fn default() -> Self {
        Self {
            page: Some(1),
            page_size: Some(20),
        }
    }
}

#[derive(Serialize)]
pub struct CommunityOutstandingDto {
    pub community_id: Uuid,
    pub community_name: String,
    pub summary: CommunityOutstandingSummaryDto,
    pub players: Vec<PlayerOutstandingItemDto>,
    pub pagination: BillingPaginationDto,
}

#[derive(Serialize)]
pub struct CommunityReceiptsDto {
    pub community_id: Uuid,
    pub community_name: String,
    pub summary: CommunityReceiptsSummaryDto,
    pub players: Vec<PlayerReceiptsItemDto>,
    pub pagination: BillingPaginationDto,
}

#[derive(Serialize)]
pub struct CommunityBillingSummaryDto {
    pub community_id: Uuid,
    pub community_name: String,
    pub summary: CommunityDetailedSummaryDto,
    pub players: Vec<PlayerSummaryItemDto>,
}

// Common DTOs

#[derive(Serialize)]
pub struct OutstandingItemDto {
    #[serde(rename = "type")]
    pub item_type: String,
    pub amount: i64,
    pub description: String,
    pub due_date: Option<NaiveDate>,
}

#[derive(Serialize)]
pub struct ReceiptItemDto {
    pub transaction_id: Uuid,
    #[serde(rename = "type")]
    pub item_type: String,
    pub amount: i32,
    pub payment_method: String,
    pub paid_at: NaiveDate,
    pub notes: Option<String>,
}

#[derive(Serialize)]
pub struct RegistrationFeeDto {
    pub required: i64,
    pub paid: i64,
    pub outstanding: i64,
    pub credit: i64,
    pub status: String,
}

#[derive(Serialize)]
pub struct ShuttleCockUsageDto {
    pub deposit_required: i64,
    pub deposit_paid: i64,
    pub shuttles_used: i64,
    pub deposit_used: i64,
    pub overflow_payment: i64,
    pub remaining_deposit: i64,
    pub credit: i64,
    pub status: String,
}

#[derive(Serialize)]
pub struct OverallBalanceDto {
    pub total_required: i64,
    pub total_paid: i64,
    pub total_outstanding: i64,
    pub total_credit: i64,
    pub status: String,
}

#[derive(Serialize)]
pub struct CommunityOutstandingSummaryDto {
    pub total_players: u64,
    pub players_with_outstanding: u64,
    pub total_outstanding_amount: i64,
    pub total_credit_amount: i64,
}

#[derive(Serialize)]
pub struct CommunityReceiptsSummaryDto {
    pub total_players: u64,
    pub players_with_payments: u64,
    pub total_paid_amount: i64,
    pub total_credit_amount: i64,
}

#[derive(Serialize)]
pub struct PlayerOutstandingItemDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub total_outstanding: i64,
    pub total_credit: i64,
    pub items: Vec<OutstandingItemDto>,
}

#[derive(Serialize)]
pub struct PlayerReceiptsItemDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub total_paid: i64,
    pub total_credit: i64,
    pub receipts: Vec<ReceiptItemDto>,
}

#[derive(Serialize)]
pub struct CommunityDetailedSummaryDto {
    pub total_players: u64,
    pub registration_fees: RegistrationFeeSummaryDto,
    pub shuttle_deposits: ShuttleDepositSummaryDto,
    pub overall_balance: OverallBalanceSummaryDto,
}

#[derive(Serialize)]
pub struct RegistrationFeeSummaryDto {
    pub total_required: i64,
    pub total_paid: i64,
    pub total_outstanding: i64,
    pub total_credit: i64,
}

#[derive(Serialize)]
pub struct ShuttleDepositSummaryDto {
    pub total_deposits_paid: i64,
    pub total_deposits_used: i64,
    pub total_overflow_payments: i64,
    pub total_remaining: i64,
    pub total_credit: i64,
}

#[derive(Serialize)]
pub struct OverallBalanceSummaryDto {
    pub total_required: i64,
    pub total_paid: i64,
    pub total_outstanding: i64,
    pub total_credit: i64,
}

#[derive(Serialize)]
pub struct PlayerSummaryItemDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub status: String,
    pub total_paid: i64,
    pub total_outstanding: i64,
    pub total_credit: i64,
}

#[derive(Serialize)]
pub struct BillingPaginationDto {
    pub page: u64,
    pub page_size: u64,
    pub total_items: u64,
    pub total_pages: u64,
}

// Response wrappers

#[derive(Serialize)]
pub struct PlayerOutstandingResponse {
    pub data: PlayerOutstandingDto,
}

#[derive(Serialize)]
pub struct PlayerReceiptsResponse {
    pub data: PlayerReceiptsDto,
}

#[derive(Serialize)]
pub struct PlayerBillingSummaryResponse {
    pub data: PlayerBillingSummaryDto,
}

#[derive(Serialize)]
pub struct CommunityOutstandingResponse {
    pub data: CommunityOutstandingDto,
}

#[derive(Serialize)]
pub struct CommunityReceiptsResponse {
    pub data: CommunityReceiptsDto,
}

#[derive(Serialize)]
pub struct CommunityBillingSummaryResponse {
    pub data: CommunityBillingSummaryDto,
}
