use std::collections::HashMap;
use std::sync::Arc;

use crate::api::dto::billing_dto::*;
use crate::domain::models::transaction_type::TransactionType;
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::player_repository::PlayerRepository;
use crate::domain::repositories::transaction_repository::TransactionRepository;
use crate::domain::repositories::transaction_type_repository::TransactionTypeRepository;
use crate::error::AppError;

pub struct BillingService {
    pub transaction_repo: Arc<dyn TransactionRepository>,
    pub player_repo: Arc<dyn PlayerRepository>,
    pub community_repo: Arc<dyn CommunityRepository>,
    pub transaction_type_repo: Arc<dyn TransactionTypeRepository>,
}

impl BillingService {
    pub fn new(
        transaction_repo: Arc<dyn TransactionRepository>,
        player_repo: Arc<dyn PlayerRepository>,
        community_repo: Arc<dyn CommunityRepository>,
        transaction_type_repo: Arc<dyn TransactionTypeRepository>,
    ) -> Self {
        Self {
            transaction_repo,
            player_repo,
            community_repo,
            transaction_type_repo,
        }
    }

    // Player Billing Methods

    pub async fn get_player_outstanding(
        &self,
        tournament_id: uuid::Uuid,
        player_id: uuid::Uuid,
        community_id: uuid::Uuid,
    ) -> Result<PlayerOutstandingDto, AppError> {
        let player = self.player_repo.find_by_id(player_id).await?;
        let community = self.community_repo.find_by_id(community_id).await?;

        // Get all transactions for this player
        let transactions = self
            .transaction_repo
            .list(
                crate::domain::repositories::transaction_repository::TransactionListParams {
                    page: 1,
                    page_size: 1000,
                    search: None,
                    include_deleted: false,
                    tournament_id,
                    player_id: Some(player_id),
                    community_id: Some(community_id),
                    transaction_type: None,
                },
            )
            .await?;

        // Get transaction types for mapping
        let type_ids: Vec<i16> = transactions
            .iter()
            .map(|t| t.transaction_type as i16)
            .collect();
        let transaction_types = self.transaction_type_repo.find_by_ids(type_ids).await?;
        let _type_map: HashMap<i16, TransactionType> = transaction_types
            .into_iter()
            .map(|tt| (tt.id, tt))
            .collect();

        let mut outstanding_items = Vec::new();
        let mut total_outstanding = 0;

        // Check registration fee (type 1)
        let has_registration_fee = transactions
            .iter()
            .any(|t| t.transaction_type == 1 && t.amount > 0);

        if !has_registration_fee {
            let registration_fee = 50000; // Default tournament fee
            outstanding_items.push(OutstandingItemDto {
                item_type: "registration_fee".to_string(),
                amount: registration_fee,
                description: "Tournament registration fee".to_string(),
                due_date: Some(chrono::Utc::now().date_naive()),
            });
            total_outstanding += registration_fee;
        }

        // Check shuttle deposit (type 2)
        let shuttle_deposits: i32 = transactions
            .iter()
            .filter(|t| t.transaction_type == 2 && t.amount > 0)
            .map(|t| t.amount)
            .sum();

        if shuttle_deposits < 20000 {
            let outstanding_deposit = 20000 - shuttle_deposits;
            outstanding_items.push(OutstandingItemDto {
                item_type: "shuttle_deposit".to_string(),
                amount: outstanding_deposit,
                description: "Shuttle cock deposit".to_string(),
                due_date: Some(chrono::Utc::now().date_naive()),
            });
            total_outstanding += outstanding_deposit;
        }

        Ok(PlayerOutstandingDto {
            player_id: player.id,
            player_name: player.name.clone(),
            community_id: community.id,
            community_name: community.name,
            outstanding_items,
            total_outstanding,
        })
    }

    pub async fn get_player_receipts(
        &self,
        tournament_id: uuid::Uuid,
        player_id: uuid::Uuid,
        community_id: uuid::Uuid,
    ) -> Result<PlayerReceiptsDto, AppError> {
        let player = self.player_repo.find_by_id(player_id).await?;
        let community = self.community_repo.find_by_id(community_id).await?;

        // Get all transactions for this player
        let transactions = self
            .transaction_repo
            .list(
                crate::domain::repositories::transaction_repository::TransactionListParams {
                    page: 1,
                    page_size: 1000,
                    search: None,
                    include_deleted: false,
                    tournament_id,
                    player_id: Some(player_id),
                    community_id: Some(community_id),
                    transaction_type: None,
                },
            )
            .await?;

        // Get transaction types for mapping
        let type_ids: Vec<i16> = transactions
            .iter()
            .map(|t| t.transaction_type as i16)
            .collect();
        let transaction_types = self.transaction_type_repo.find_by_ids(type_ids).await?;
        let type_map: HashMap<i16, TransactionType> = transaction_types
            .into_iter()
            .map(|tt| (tt.id, tt))
            .collect();

        let mut receipts = Vec::new();
        let mut total_paid = 0;

        for transaction in transactions {
            if transaction.amount > 0 {
                // Only positive amounts are receipts
                let transaction_type_name = type_map
                    .get(&(transaction.transaction_type as i16))
                    .map(|tt| tt.name.clone())
                    .unwrap_or_else(|| "Unknown".to_string());

                receipts.push(ReceiptItemDto {
                    transaction_id: transaction.id,
                    item_type: transaction_type_name,
                    amount: transaction.amount,
                    payment_method: transaction.payment_method.clone(),
                    paid_at: transaction.transacted_at,
                    notes: transaction.notes.clone(),
                });
                total_paid += transaction.amount;
            }
        }

        Ok(PlayerReceiptsDto {
            player_id: player.id,
            player_name: player.name.clone(),
            community_id: community.id,
            community_name: community.name,
            receipts,
            total_paid,
        })
    }

    pub async fn get_player_billing_summary(
        &self,
        tournament_id: uuid::Uuid,
        player_id: uuid::Uuid,
        community_id: uuid::Uuid,
    ) -> Result<PlayerBillingSummaryDto, AppError> {
        let player = self.player_repo.find_by_id(player_id).await?;
        let community = self.community_repo.find_by_id(community_id).await?;

        // Get all transactions for this player
        let transactions = self
            .transaction_repo
            .list(
                crate::domain::repositories::transaction_repository::TransactionListParams {
                    page: 1,
                    page_size: 1000,
                    search: None,
                    include_deleted: false,
                    tournament_id,
                    player_id: Some(player_id),
                    community_id: Some(community_id),
                    transaction_type: None,
                },
            )
            .await?;

        // Calculate registration fee
        let registration_fee_paid: i32 = transactions
            .iter()
            .filter(|t| t.transaction_type == 1 && t.amount > 0)
            .map(|t| t.amount)
            .sum();
        let registration_fee_required = 50000;
        let registration_fee_outstanding = registration_fee_required - registration_fee_paid;
        let registration_fee_status = if registration_fee_outstanding <= 0 {
            "paid".to_string()
        } else if registration_fee_paid > 0 {
            "partially_paid".to_string()
        } else {
            "unpaid".to_string()
        };

        // Calculate shuttle cock usage
        let shuttle_deposit_paid: i32 = transactions
            .iter()
            .filter(|t| t.transaction_type == 2 && t.amount > 0)
            .map(|t| t.amount)
            .sum();
        let shuttle_deposit_used: i32 = transactions
            .iter()
            .filter(|t| t.transaction_type == 5 && t.amount < 0) // Usage deductions
            .map(|t| t.amount.abs())
            .sum();
        let overflow_payment: i32 = transactions
            .iter()
            .filter(|t| t.transaction_type == 5 && t.amount > 0) // Overflow payments
            .map(|t| t.amount)
            .sum();
        let shuttle_deposit_required = 20000;
        let remaining_deposit = shuttle_deposit_paid - shuttle_deposit_used;
        let shuttle_status = if remaining_deposit >= 0 {
            "active".to_string()
        } else {
            "insufficient".to_string()
        };

        // Calculate overall balance
        let total_required = registration_fee_required + shuttle_deposit_required;
        let total_paid = registration_fee_paid + shuttle_deposit_paid + overflow_payment;
        let total_outstanding = total_required - total_paid;
        let overall_status = if total_outstanding <= 0 {
            "fully_paid".to_string()
        } else if total_paid > 0 {
            "partially_paid".to_string()
        } else {
            "unpaid".to_string()
        };

        Ok(PlayerBillingSummaryDto {
            player_id: player.id,
            player_name: player.name.clone(),
            community_id: community.id,
            community_name: community.name,
            registration_fee: RegistrationFeeDto {
                required: registration_fee_required,
                paid: registration_fee_paid,
                outstanding: registration_fee_outstanding,
                status: registration_fee_status,
            },
            shuttle_cock_usage: ShuttleCockUsageDto {
                deposit_required: shuttle_deposit_required,
                deposit_paid: shuttle_deposit_paid,
                deposit_used: shuttle_deposit_used,
                overflow_payment,
                remaining_deposit,
                status: shuttle_status,
            },
            overall_balance: OverallBalanceDto {
                total_required,
                total_paid,
                total_outstanding,
                status: overall_status,
            },
        })
    }

    // Community Billing Methods

    pub async fn get_community_outstanding(
        &self,
        tournament_id: uuid::Uuid,
        community_id: uuid::Uuid,
        page: u64,
        page_size: u64,
    ) -> Result<CommunityOutstandingDto, AppError> {
        let community = self.community_repo.find_by_id(community_id).await?;

        // Get all players in this community
        let players = self
            .player_repo
            .list(
                crate::domain::repositories::player_repository::PlayerListParams {
                    page,
                    page_size,
                    search: None,
                    include_deleted: false,
                    tournament_id: Some(tournament_id),
                    community_id: Some(community_id),
                },
            )
            .await?;

        let total_players = self
            .player_repo
            .count(None, Some(community_id), Some(tournament_id))
            .await?;

        let mut player_outstanding_items = Vec::new();
        let mut players_with_outstanding = 0;
        let mut total_outstanding_amount = 0;

        for player in &players {
            let outstanding = self
                .get_player_outstanding(tournament_id, player.id, community_id)
                .await?;

            if outstanding.total_outstanding > 0 {
                players_with_outstanding += 1;
                total_outstanding_amount += outstanding.total_outstanding;
            }

            player_outstanding_items.push(PlayerOutstandingItemDto {
                player_id: player.id,
                player_name: player.name.clone(),
                total_outstanding: outstanding.total_outstanding,
                items: outstanding.outstanding_items,
            });
        }

        let total_pages = (total_players as f64 / page_size as f64).ceil() as u64;

        Ok(CommunityOutstandingDto {
            community_id: community.id,
            community_name: community.name,
            summary: CommunitySummaryDto {
                total_players: total_players as i32,
                players_with_outstanding,
                total_outstanding_amount,
            },
            players: player_outstanding_items,
            pagination: BillingPaginationDto {
                page,
                page_size,
                total_items: total_players,
                total_pages,
            },
        })
    }

    pub async fn get_community_receipts(
        &self,
        tournament_id: uuid::Uuid,
        community_id: uuid::Uuid,
        page: u64,
        page_size: u64,
    ) -> Result<CommunityReceiptsDto, AppError> {
        let community = self.community_repo.find_by_id(community_id).await?;

        // Get all players in this community
        let players = self
            .player_repo
            .list(
                crate::domain::repositories::player_repository::PlayerListParams {
                    page,
                    page_size,
                    search: None,
                    include_deleted: false,
                    tournament_id: Some(tournament_id),
                    community_id: Some(community_id),
                },
            )
            .await?;

        let total_players = self
            .player_repo
            .count(None, Some(community_id), Some(tournament_id))
            .await?;

        let mut player_receipts_items = Vec::new();
        let mut players_with_payments = 0;
        let mut total_paid_amount = 0;

        for player in &players {
            let receipts = self
                .get_player_receipts(tournament_id, player.id, community_id)
                .await?;

            if receipts.total_paid > 0 {
                players_with_payments += 1;
                total_paid_amount += receipts.total_paid;
            }

            player_receipts_items.push(PlayerReceiptsItemDto {
                player_id: player.id,
                player_name: player.name.clone(),
                total_paid: receipts.total_paid,
                receipts: receipts.receipts,
            });
        }

        let total_pages = (total_players as f64 / page_size as f64).ceil() as u64;

        Ok(CommunityReceiptsDto {
            community_id: community.id,
            community_name: community.name,
            summary: CommunitySummaryDto {
                total_players: total_players as i32,
                players_with_outstanding: players_with_payments, // Reuse for payments
                total_outstanding_amount: total_paid_amount,     // Reuse for paid amount
            },
            players: player_receipts_items,
            pagination: BillingPaginationDto {
                page,
                page_size,
                total_items: total_players,
                total_pages,
            },
        })
    }

    pub async fn get_community_billing_summary(
        &self,
        tournament_id: uuid::Uuid,
        community_id: uuid::Uuid,
    ) -> Result<CommunityBillingSummaryDto, AppError> {
        let community = self.community_repo.find_by_id(community_id).await?;

        // Get all players in this community
        let players = self
            .player_repo
            .list(
                crate::domain::repositories::player_repository::PlayerListParams {
                    page: 1,
                    page_size: 1000,
                    search: None,
                    include_deleted: false,
                    tournament_id: Some(tournament_id),
                    community_id: Some(community_id),
                },
            )
            .await?;

        let mut player_summary_items = Vec::new();
        let mut total_registration_required = 0;
        let mut total_registration_paid = 0;
        let mut total_shuttle_deposits_paid = 0;
        let mut total_shuttle_deposits_used = 0;

        for player in &players {
            let summary = self
                .get_player_billing_summary(tournament_id, player.id, community_id)
                .await?;

            total_registration_required += summary.registration_fee.required;
            total_registration_paid += summary.registration_fee.paid;
            total_shuttle_deposits_paid += summary.shuttle_cock_usage.deposit_paid;
            total_shuttle_deposits_used += summary.shuttle_cock_usage.deposit_used;

            player_summary_items.push(PlayerSummaryItemDto {
                player_id: player.id,
                player_name: player.name.clone(),
                status: summary.overall_balance.status,
                total_paid: summary.overall_balance.total_paid,
                total_outstanding: summary.overall_balance.total_outstanding,
            });
        }

        let total_registration_outstanding = total_registration_required - total_registration_paid;
        let total_shuttle_remaining = total_shuttle_deposits_paid - total_shuttle_deposits_used;
        let total_required = total_registration_required + 20000 * players.len() as i32; // Shuttle deposit per player
        let total_paid = total_registration_paid + total_shuttle_deposits_paid;
        let total_outstanding = total_required - total_paid;

        Ok(CommunityBillingSummaryDto {
            community_id: community.id,
            community_name: community.name,
            summary: CommunityDetailedSummaryDto {
                total_players: players.len() as i32,
                registration_fees: RegistrationFeeSummaryDto {
                    total_required: total_registration_required,
                    total_paid: total_registration_paid,
                    total_outstanding: total_registration_outstanding,
                },
                shuttle_deposits: ShuttleDepositSummaryDto {
                    total_deposits_paid: total_shuttle_deposits_paid,
                    total_deposits_used: total_shuttle_deposits_used,
                    total_remaining: total_shuttle_remaining,
                },
                overall_balance: OverallBalanceSummaryDto {
                    total_required,
                    total_paid,
                    total_outstanding,
                },
            },
            players: player_summary_items,
        })
    }
}
