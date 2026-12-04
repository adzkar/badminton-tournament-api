use std::collections::HashMap;
use std::sync::Arc;

use crate::api::dto::billing_dto::*;
use crate::domain::models::community::Community;
use crate::domain::models::player::Player;
use crate::domain::models::transaction::Transaction;
use crate::domain::models::transaction_type::TransactionType;
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::match_repository::MatchRepository;
use crate::domain::repositories::player_repository::PlayerRepository;
use crate::domain::repositories::transaction_repository::TransactionRepository;
use crate::domain::repositories::transaction_type_repository::TransactionTypeRepository;
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};
use crate::services::tournament_service::TournamentService;

/// Tournament-scoped billing operation context.
#[derive(Debug, Clone, Copy)]
pub struct BillingOperationContext {
    pub tournament_id: uuid::Uuid,
    pub actor: TournamentActor,
}

struct PlayerBillingParty<'a> {
    player_id: uuid::Uuid,
    player_name: &'a str,
    community_id: uuid::Uuid,
    community_name: &'a str,
    transactions: &'a [Transaction],
}

struct PlayerBillingRates {
    registration_fee_required: i64,
    shuttle_deposit_required: i64,
    shuttle_usage_cost: i64,
}

pub struct BillingService {
    transaction_repo: Arc<dyn TransactionRepository>,
    player_repo: Arc<dyn PlayerRepository>,
    community_repo: Arc<dyn CommunityRepository>,
    transaction_type_repo: Arc<dyn TransactionTypeRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
    tournament_service: Arc<TournamentService>,
    match_repo: Arc<dyn MatchRepository>,
}

impl BillingService {
    pub fn new(
        transaction_repo: Arc<dyn TransactionRepository>,
        player_repo: Arc<dyn PlayerRepository>,
        community_repo: Arc<dyn CommunityRepository>,
        transaction_type_repo: Arc<dyn TransactionTypeRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
        tournament_service: Arc<TournamentService>,
        match_repo: Arc<dyn MatchRepository>,
    ) -> Self {
        Self {
            transaction_repo,
            player_repo,
            community_repo,
            transaction_type_repo,
            access_policy,
            tournament_service,
            match_repo,
        }
    }

    async fn authorize_player(
        &self,
        context: BillingOperationContext,
        player_id: uuid::Uuid,
    ) -> Result<Player, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let player = self.player_repo.find_by_id(player_id).await?;
        if player.tournament_id != context.tournament_id {
            return Err(AppError::PlayerNotFound(player_id));
        }
        Ok(player)
    }

    async fn authorize_community(
        &self,
        context: BillingOperationContext,
        community_id: uuid::Uuid,
    ) -> Result<Community, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let community = self.community_repo.find_by_id(community_id).await?;
        if community.tournament_id != context.tournament_id {
            return Err(AppError::CommunityNotFound(community_id));
        }
        Ok(community)
    }

    // Player Billing Methods

    fn compute_player_outstanding(
        &self,
        party: PlayerBillingParty<'_>,
        rates: PlayerBillingRates,
    ) -> PlayerOutstandingDto {
        let PlayerBillingParty {
            player_id,
            player_name,
            community_id,
            community_name,
            transactions,
        } = party;
        let PlayerBillingRates {
            registration_fee_required,
            shuttle_deposit_required,
            shuttle_usage_cost,
        } = rates;
        let mut outstanding_items = Vec::new();
        let mut total_outstanding = 0;

        let registration_fee_paid: i64 = transactions
            .iter()
            .filter(|t| t.transaction_type == 1)
            .map(|t| i64::from(t.amount))
            .sum();
        let registration_outstanding = (registration_fee_required - registration_fee_paid).max(0);
        if registration_outstanding > 0 {
            outstanding_items.push(OutstandingItemDto {
                item_type: "registration_fee".to_string(),
                amount: registration_outstanding,
                description: "Tournament registration fee".to_string(),
                due_date: Some(chrono::Utc::now().date_naive()),
            });
            total_outstanding += registration_outstanding;
        }

        let shuttle_deposits_paid: i64 = transactions
            .iter()
            .filter(|t| t.transaction_type == 2)
            .map(|t| i64::from(t.amount))
            .sum();
        let shuttle_net_outstanding =
            (shuttle_deposit_required + shuttle_usage_cost - shuttle_deposits_paid).max(0);
        if shuttle_net_outstanding > 0 {
            outstanding_items.push(OutstandingItemDto {
                item_type: "shuttle_deposit".to_string(),
                amount: shuttle_net_outstanding,
                description: "Shuttle cock deposit".to_string(),
                due_date: Some(chrono::Utc::now().date_naive()),
            });
            total_outstanding += shuttle_net_outstanding;
        }

        PlayerOutstandingDto {
            player_id,
            player_name: player_name.to_string(),
            community_id,
            community_name: community_name.to_string(),
            outstanding_items,
            total_outstanding,
        }
    }

    fn compute_player_receipts(
        &self,
        party: PlayerBillingParty<'_>,
        type_map: &HashMap<i16, TransactionType>,
    ) -> PlayerReceiptsDto {
        let PlayerBillingParty {
            player_id,
            player_name,
            community_id,
            community_name,
            transactions,
        } = party;
        let mut receipts = Vec::new();
        let mut total_paid = 0;

        for transaction in transactions {
            if transaction.amount > 0 {
                let transaction_type_name = type_map
                    .get(&(transaction.transaction_type))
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
                total_paid += i64::from(transaction.amount);
            }
        }

        PlayerReceiptsDto {
            player_id,
            player_name: player_name.to_string(),
            community_id,
            community_name: community_name.to_string(),
            receipts,
            total_paid,
        }
    }

    fn compute_player_summary(
        &self,
        party: PlayerBillingParty<'_>,
        rates: PlayerBillingRates,
        shuttles_used_count: i64,
    ) -> PlayerBillingSummaryDto {
        let PlayerBillingParty {
            player_id,
            player_name,
            community_id,
            community_name,
            transactions,
        } = party;
        let PlayerBillingRates {
            registration_fee_required,
            shuttle_deposit_required,
            shuttle_usage_cost,
        } = rates;
        let registration_fee_paid: i64 = transactions
            .iter()
            .filter(|t| t.transaction_type == 1)
            .map(|t| i64::from(t.amount))
            .sum();
        let registration_fee_outstanding = registration_fee_required - registration_fee_paid;
        let registration_fee_status = if registration_fee_outstanding <= 0 {
            "paid".to_string()
        } else if registration_fee_paid > 0 {
            "partially_paid".to_string()
        } else {
            "unpaid".to_string()
        };

        let shuttle_deposit_paid: i64 = transactions
            .iter()
            .filter(|t| t.transaction_type == 2)
            .map(|t| i64::from(t.amount))
            .sum();
        let remaining_deposit = shuttle_deposit_paid - shuttle_usage_cost;
        let shuttle_status = if remaining_deposit >= 0 {
            "active".to_string()
        } else {
            "insufficient".to_string()
        };

        let total_required =
            registration_fee_required + shuttle_deposit_required + shuttle_usage_cost;
        let total_paid = registration_fee_paid + shuttle_deposit_paid;
        let total_outstanding = total_required - total_paid;
        let overall_status = if total_outstanding <= 0 {
            "fully_paid".to_string()
        } else if total_paid > 0 {
            "partially_paid".to_string()
        } else {
            "unpaid".to_string()
        };

        PlayerBillingSummaryDto {
            player_id,
            player_name: player_name.to_string(),
            community_id,
            community_name: community_name.to_string(),
            registration_fee: RegistrationFeeDto {
                required: registration_fee_required,
                paid: registration_fee_paid,
                outstanding: registration_fee_outstanding,
                status: registration_fee_status,
            },
            shuttle_cock_usage: ShuttleCockUsageDto {
                deposit_required: shuttle_deposit_required,
                deposit_paid: shuttle_deposit_paid,
                shuttles_used: shuttles_used_count,
                deposit_used: shuttle_usage_cost,
                overflow_payment: 0,
                remaining_deposit,
                status: shuttle_status,
            },
            overall_balance: OverallBalanceDto {
                total_required,
                total_paid,
                total_outstanding,
                status: overall_status,
            },
        }
    }

    pub async fn get_player_outstanding(
        &self,
        context: BillingOperationContext,
        player_id: uuid::Uuid,
    ) -> Result<PlayerOutstandingDto, AppError> {
        let tournament_id = context.tournament_id;
        let tournament = self
            .tournament_service
            .find_by_id(tournament_id, context.actor)
            .await?;
        let player = self.authorize_player(context, player_id).await?;
        let community = self
            .authorize_community(context, player.community_id)
            .await?;

        let ids = [player_id];
        let (transactions, shuttles_map) = tokio::join!(
            self.transaction_repo
                .list_by_player_ids(&ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&ids, tournament_id),
        );
        let transactions = transactions?;
        let shuttles_map = shuttles_map?;
        let shuttle_usage_cost = shuttles_map.get(&player_id).copied().unwrap_or(0)
            * i64::from(tournament.shuttle_price);

        Ok(self.compute_player_outstanding(
            PlayerBillingParty {
                player_id: player.id,
                player_name: &player.name,
                community_id: community.id,
                community_name: &community.name,
                transactions: &transactions,
            },
            PlayerBillingRates {
                registration_fee_required: i64::from(tournament.registration_fee),
                shuttle_deposit_required: i64::from(tournament.shuttle_deposit),
                shuttle_usage_cost,
            },
        ))
    }

    pub async fn get_player_receipts(
        &self,
        context: BillingOperationContext,
        player_id: uuid::Uuid,
    ) -> Result<PlayerReceiptsDto, AppError> {
        let tournament_id = context.tournament_id;
        let player = self.authorize_player(context, player_id).await?;
        let community = self
            .authorize_community(context, player.community_id)
            .await?;

        let ids = [player_id];
        let transactions = self
            .transaction_repo
            .list_by_player_ids(&ids, tournament_id)
            .await?;

        let type_ids: Vec<i16> = transactions.iter().map(|t| t.transaction_type).collect();
        let transaction_types = self.transaction_type_repo.find_by_ids(type_ids).await?;
        let type_map: HashMap<i16, TransactionType> = transaction_types
            .into_iter()
            .map(|tt| (tt.id, tt))
            .collect();

        Ok(self.compute_player_receipts(
            PlayerBillingParty {
                player_id: player.id,
                player_name: &player.name,
                community_id: community.id,
                community_name: &community.name,
                transactions: &transactions,
            },
            &type_map,
        ))
    }

    pub async fn get_player_billing_summary(
        &self,
        context: BillingOperationContext,
        player_id: uuid::Uuid,
    ) -> Result<PlayerBillingSummaryDto, AppError> {
        let tournament_id = context.tournament_id;
        let tournament = self
            .tournament_service
            .find_by_id(tournament_id, context.actor)
            .await?;
        let player = self.authorize_player(context, player_id).await?;
        let community = self
            .authorize_community(context, player.community_id)
            .await?;

        let ids = [player_id];
        let (transactions, shuttles_map) = tokio::join!(
            self.transaction_repo
                .list_by_player_ids(&ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&ids, tournament_id),
        );
        let transactions = transactions?;
        let shuttles_map = shuttles_map?;
        let shuttles_used_count = shuttles_map.get(&player_id).copied().unwrap_or(0);
        let shuttle_usage_cost = shuttles_used_count * i64::from(tournament.shuttle_price);

        Ok(self.compute_player_summary(
            PlayerBillingParty {
                player_id: player.id,
                player_name: &player.name,
                community_id: community.id,
                community_name: &community.name,
                transactions: &transactions,
            },
            PlayerBillingRates {
                registration_fee_required: i64::from(tournament.registration_fee),
                shuttle_deposit_required: i64::from(tournament.shuttle_deposit),
                shuttle_usage_cost,
            },
            shuttles_used_count,
        ))
    }

    // Community Billing Methods

    pub async fn get_community_outstanding(
        &self,
        context: BillingOperationContext,
        community_id: uuid::Uuid,
        page: u64,
        page_size: u64,
    ) -> Result<CommunityOutstandingDto, AppError> {
        let tournament_id = context.tournament_id;
        let tournament = self
            .tournament_service
            .find_by_id(tournament_id, context.actor)
            .await?;
        let community = self.authorize_community(context, community_id).await?;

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
            .count(None, Some(community_id), Some(tournament_id), false)
            .await?;

        let player_ids: Vec<uuid::Uuid> = players.iter().map(|p| p.id).collect();
        let (all_transactions, shuttles_map) = tokio::join!(
            self.transaction_repo
                .list_by_player_ids(&player_ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&player_ids, tournament_id),
        );
        let all_transactions = all_transactions?;
        let shuttles_map = shuttles_map?;

        let mut tx_by_player: HashMap<uuid::Uuid, Vec<Transaction>> = HashMap::new();
        for tx in all_transactions {
            tx_by_player.entry(tx.player_id).or_default().push(tx);
        }

        let mut player_outstanding_items = Vec::new();
        let mut players_with_outstanding = 0;
        let mut total_outstanding_amount = 0;

        for player in &players {
            let player_txs = tx_by_player
                .get(&player.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let shuttle_usage_cost = shuttles_map.get(&player.id).copied().unwrap_or(0)
                * i64::from(tournament.shuttle_price);
            let outstanding = self.compute_player_outstanding(
                PlayerBillingParty {
                    player_id: player.id,
                    player_name: &player.name,
                    community_id: community.id,
                    community_name: &community.name,
                    transactions: player_txs,
                },
                PlayerBillingRates {
                    registration_fee_required: i64::from(tournament.registration_fee),
                    shuttle_deposit_required: i64::from(tournament.shuttle_deposit),
                    shuttle_usage_cost,
                },
            );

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
                total_players,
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
        context: BillingOperationContext,
        community_id: uuid::Uuid,
        page: u64,
        page_size: u64,
    ) -> Result<CommunityReceiptsDto, AppError> {
        let tournament_id = context.tournament_id;
        let community = self.authorize_community(context, community_id).await?;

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
            .count(None, Some(community_id), Some(tournament_id), false)
            .await?;

        let player_ids: Vec<uuid::Uuid> = players.iter().map(|p| p.id).collect();
        let all_transactions = self
            .transaction_repo
            .list_by_player_ids(&player_ids, tournament_id)
            .await?;

        let type_ids: Vec<i16> = all_transactions
            .iter()
            .map(|t| t.transaction_type)
            .collect();
        let transaction_types = self.transaction_type_repo.find_by_ids(type_ids).await?;
        let type_map: HashMap<i16, TransactionType> = transaction_types
            .into_iter()
            .map(|tt| (tt.id, tt))
            .collect();

        let mut tx_by_player: HashMap<uuid::Uuid, Vec<Transaction>> = HashMap::new();
        for tx in all_transactions {
            tx_by_player.entry(tx.player_id).or_default().push(tx);
        }
        // Receipts endpoint doesn't need shuttle usage — no match_repo call here

        let mut player_receipts_items = Vec::new();
        let mut players_with_payments = 0;
        let mut total_paid_amount = 0;

        for player in &players {
            let player_txs = tx_by_player
                .get(&player.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let receipts = self.compute_player_receipts(
                PlayerBillingParty {
                    player_id: player.id,
                    player_name: &player.name,
                    community_id: community.id,
                    community_name: &community.name,
                    transactions: player_txs,
                },
                &type_map,
            );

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
                total_players,
                players_with_outstanding: players_with_payments,
                total_outstanding_amount: total_paid_amount,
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
        context: BillingOperationContext,
        community_id: uuid::Uuid,
    ) -> Result<CommunityBillingSummaryDto, AppError> {
        let tournament_id = context.tournament_id;
        let tournament = self
            .tournament_service
            .find_by_id(tournament_id, context.actor)
            .await?;
        let community = self.authorize_community(context, community_id).await?;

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

        let player_ids: Vec<uuid::Uuid> = players.iter().map(|p| p.id).collect();
        let (all_transactions, shuttles_map) = tokio::join!(
            self.transaction_repo
                .list_by_player_ids(&player_ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&player_ids, tournament_id),
        );
        let all_transactions = all_transactions?;
        let shuttles_map = shuttles_map?;

        let mut tx_by_player: HashMap<uuid::Uuid, Vec<Transaction>> = HashMap::new();
        for tx in all_transactions {
            tx_by_player.entry(tx.player_id).or_default().push(tx);
        }

        let mut player_summary_items = Vec::new();
        let mut total_registration_required = 0;
        let mut total_registration_paid = 0;
        let mut total_shuttle_deposit_required = 0;
        let mut total_shuttle_deposits_paid = 0;
        let mut total_shuttle_deposits_used = 0;

        for player in &players {
            let player_txs = tx_by_player
                .get(&player.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let shuttles_used_count = shuttles_map.get(&player.id).copied().unwrap_or(0);
            let shuttle_usage_cost = shuttles_used_count * i64::from(tournament.shuttle_price);
            let summary = self.compute_player_summary(
                PlayerBillingParty {
                    player_id: player.id,
                    player_name: &player.name,
                    community_id: community.id,
                    community_name: &community.name,
                    transactions: player_txs,
                },
                PlayerBillingRates {
                    registration_fee_required: i64::from(tournament.registration_fee),
                    shuttle_deposit_required: i64::from(tournament.shuttle_deposit),
                    shuttle_usage_cost,
                },
                shuttles_used_count,
            );

            total_registration_required += summary.registration_fee.required;
            total_registration_paid += summary.registration_fee.paid;
            total_shuttle_deposit_required += summary.shuttle_cock_usage.deposit_required;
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
        let total_required = total_registration_required
            + total_shuttle_deposit_required
            + shuttles_map.values().sum::<i64>() * i64::from(tournament.shuttle_price);
        let total_paid = total_registration_paid + total_shuttle_deposits_paid;
        let total_outstanding = total_required - total_paid;

        Ok(CommunityBillingSummaryDto {
            community_id: community.id,
            community_name: community.name,
            summary: CommunityDetailedSummaryDto {
                total_players: players.len() as u64,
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
