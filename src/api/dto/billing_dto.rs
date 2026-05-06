use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// Player Billing DTOs

#[derive(Deserialize)]
pub struct PlayerBillingQueryParams {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

impl Default for PlayerBillingQueryParams {
    fn default() -> Self {
        Self {
            page: Some(1),
            page_size: Some(20),
        }
    }
}

#[derive(Serialize)]
pub struct PlayerOutstandingDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub community_id: Uuid,
    pub community_name: String,
    pub outstanding_items: Vec<OutstandingItemDto>,
    pub total_outstanding: i32,
}

#[derive(Serialize)]
pub struct PlayerReceiptsDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub community_id: Uuid,
    pub community_name: String,
    pub receipts: Vec<ReceiptItemDto>,
    pub total_paid: i32,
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
    pub summary: CommunitySummaryDto,
    pub players: Vec<PlayerOutstandingItemDto>,
    pub pagination: BillingPaginationDto,
}

#[derive(Serialize)]
pub struct CommunityReceiptsDto {
    pub community_id: Uuid,
    pub community_name: String,
    pub summary: CommunitySummaryDto,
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
    pub amount: i32,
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
    pub required: i32,
    pub paid: i32,
    pub outstanding: i32,
    pub status: String,
}

#[derive(Serialize)]
pub struct ShuttleCockUsageDto {
    pub deposit_required: i32,
    pub deposit_paid: i32,
    pub deposit_used: i32,
    pub overflow_payment: i32,
    pub remaining_deposit: i32,
    pub status: String,
}

#[derive(Serialize)]
pub struct OverallBalanceDto {
    pub total_required: i32,
    pub total_paid: i32,
    pub total_outstanding: i32,
    pub status: String,
}

#[derive(Serialize)]
pub struct CommunitySummaryDto {
    pub total_players: i32,
    pub players_with_outstanding: i32,
    pub total_outstanding_amount: i32,
}

#[derive(Serialize)]
pub struct PlayerOutstandingItemDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub total_outstanding: i32,
    pub items: Vec<OutstandingItemDto>,
}

#[derive(Serialize)]
pub struct PlayerReceiptsItemDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub total_paid: i32,
    pub receipts: Vec<ReceiptItemDto>,
}

#[derive(Serialize)]
pub struct CommunityDetailedSummaryDto {
    pub total_players: i32,
    pub registration_fees: RegistrationFeeSummaryDto,
    pub shuttle_deposits: ShuttleDepositSummaryDto,
    pub overall_balance: OverallBalanceSummaryDto,
}

#[derive(Serialize)]
pub struct RegistrationFeeSummaryDto {
    pub total_required: i32,
    pub total_paid: i32,
    pub total_outstanding: i32,
}

#[derive(Serialize)]
pub struct ShuttleDepositSummaryDto {
    pub total_deposits_paid: i32,
    pub total_deposits_used: i32,
    pub total_remaining: i32,
}

#[derive(Serialize)]
pub struct OverallBalanceSummaryDto {
    pub total_required: i32,
    pub total_paid: i32,
    pub total_outstanding: i32,
}

#[derive(Serialize)]
pub struct PlayerSummaryItemDto {
    pub player_id: Uuid,
    pub player_name: String,
    pub status: String,
    pub total_paid: i32,
    pub total_outstanding: i32,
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
