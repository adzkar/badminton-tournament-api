use std::collections::HashMap;
use std::sync::Arc;

use crate::api::dto::billing_dto::*;
use crate::domain::models::community::Community;
use crate::domain::models::player::Player;
use crate::domain::models::shuttle_account::{
    ShuttleAccount, OVERFLOW_PAYMENT_TYPE, SHUTTLE_DEPOSIT_TYPE,
};
use crate::domain::models::transaction::Transaction;
use crate::domain::models::transaction_type::TransactionType;
use crate::domain::pagination;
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

#[derive(Clone, Copy)]
struct PlayerBillingRates {
    registration_fee_required: i64,
    shuttle_deposit_required: i64,
    shuttle_usage_cost: i64,
}

#[derive(Clone, Copy, Default)]
struct PaymentTotals {
    registration_fee_paid: i64,
    shuttle_deposit_paid: i64,
    shuttle_overflow_payment: i64,
    total_positive_paid: i64,
}

#[derive(Clone, Copy)]
struct PaymentBucket {
    required: i64,
    paid: i64,
    outstanding: i64,
    credit: i64,
}

#[derive(Clone, Copy)]
struct ShuttlePaymentBreakdown {
    deposit_required: i64,
    deposit_paid: i64,
    overflow_payment: i64,
    usage_cost: i64,
    remaining_deposit: i64,
    account: ShuttleAccount,
    bucket: PaymentBucket,
}

#[derive(Clone, Copy)]
struct PlayerPaymentBreakdown {
    registration: PaymentBucket,
    shuttle: ShuttlePaymentBreakdown,
    overall: PaymentBucket,
}

fn payment_bucket(required: i64, paid: i64) -> PaymentBucket {
    PaymentBucket {
        required,
        paid,
        outstanding: (required - paid).max(0),
        credit: (paid - required).max(0),
    }
}

fn payment_totals_from_type_amounts(type_amounts: Option<&HashMap<i16, i64>>) -> PaymentTotals {
    let amount_of = |transaction_type| {
        type_amounts
            .and_then(|amounts| amounts.get(&transaction_type))
            .copied()
            .unwrap_or(0)
    };
    PaymentTotals {
        registration_fee_paid: amount_of(1),
        shuttle_deposit_paid: amount_of(SHUTTLE_DEPOSIT_TYPE),
        shuttle_overflow_payment: amount_of(OVERFLOW_PAYMENT_TYPE),
        total_positive_paid: type_amounts
            .map(|amounts| amounts.values().sum())
            .unwrap_or(0),
    }
}

fn payment_totals(transactions: &[Transaction]) -> PaymentTotals {
    let mut totals = PaymentTotals::default();
    for transaction in transactions {
        if transaction.amount <= 0 {
            continue;
        }
        let amount = i64::from(transaction.amount);
        totals.total_positive_paid += amount;
        match transaction.transaction_type {
            1 => totals.registration_fee_paid += amount,
            SHUTTLE_DEPOSIT_TYPE => totals.shuttle_deposit_paid += amount,
            OVERFLOW_PAYMENT_TYPE => totals.shuttle_overflow_payment += amount,
            _ => {}
        }
    }
    totals
}

fn payment_breakdown_for_player(
    player_id: uuid::Uuid,
    registration_fee_required: i64,
    shuttle_deposit_required: i64,
    shuttle_price: i64,
    totals_by_player: &HashMap<uuid::Uuid, HashMap<i16, i64>>,
    shuttles_by_player: &HashMap<uuid::Uuid, i64>,
) -> PlayerPaymentBreakdown {
    let type_totals = totals_by_player.get(&player_id);
    let totals = payment_totals_from_type_amounts(type_totals);
    let shuttle_usage_cost = ShuttleAccount::from_type_totals(
        type_totals,
        shuttles_by_player.get(&player_id).copied().unwrap_or(0),
        shuttle_price,
    )
    .usage_cost;
    payment_breakdown(
        totals,
        PlayerBillingRates {
            registration_fee_required,
            shuttle_deposit_required,
            shuttle_usage_cost,
        },
    )
}

fn payment_breakdown(totals: PaymentTotals, rates: PlayerBillingRates) -> PlayerPaymentBreakdown {
    let registration = payment_bucket(
        rates.registration_fee_required,
        totals.registration_fee_paid,
    );
    let account = ShuttleAccount {
        deposit_paid: totals.shuttle_deposit_paid,
        overflow_payment: totals.shuttle_overflow_payment,
        usage_cost: rates.shuttle_usage_cost,
    };
    let shuttle_paid = account.paid();
    // Billing's "required" still adds the tournament's fixed deposit (#96);
    // the prize deduction uses `account.unsettled_usage()` instead (ADR-0014).
    let shuttle_required = rates.shuttle_deposit_required + rates.shuttle_usage_cost;
    let shuttle_bucket = payment_bucket(shuttle_required, shuttle_paid);
    let shuttle = ShuttlePaymentBreakdown {
        deposit_required: rates.shuttle_deposit_required,
        deposit_paid: account.deposit_paid,
        overflow_payment: account.overflow_payment,
        usage_cost: account.usage_cost,
        remaining_deposit: shuttle_paid - account.usage_cost,
        account,
        bucket: shuttle_bucket,
    };
    let overall = PaymentBucket {
        required: registration.required + shuttle_bucket.required,
        paid: registration.paid + shuttle_bucket.paid,
        outstanding: registration.outstanding + shuttle_bucket.outstanding,
        credit: registration.credit + shuttle_bucket.credit,
    };

    PlayerPaymentBreakdown {
        registration,
        shuttle,
        overall,
    }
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

    /// Unsettled shuttle usage per player, `max(usage_cost - shuttle_paid, 0)`,
    /// from the same payment breakdown the billing read models report.
    ///
    /// Prize ranks deduct the sum over a pair's two players (ADR-0014). This
    /// deliberately ignores the tournament's fixed deposit, which billing's
    /// shuttle `outstanding` still includes until #96.
    pub async fn unsettled_shuttle_usage_by_player(
        &self,
        context: BillingOperationContext,
        player_ids: &[uuid::Uuid],
    ) -> Result<HashMap<uuid::Uuid, i64>, AppError> {
        let tournament_id = context.tournament_id;
        let tournament = self
            .tournament_service
            .find_by_id(tournament_id, context.actor)
            .await?;
        if player_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let (totals_by_player, shuttles_by_player) = tokio::join!(
            self.transaction_repo
                .sum_positive_amounts_by_player_and_type(player_ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(player_ids, tournament_id),
        );
        let totals_by_player = totals_by_player?;
        let shuttles_by_player = shuttles_by_player?;

        Ok(player_ids
            .iter()
            .map(|player_id| {
                let breakdown = payment_breakdown_for_player(
                    *player_id,
                    i64::from(tournament.registration_fee),
                    i64::from(tournament.shuttle_deposit),
                    i64::from(tournament.shuttle_price),
                    &totals_by_player,
                    &shuttles_by_player,
                );
                (*player_id, breakdown.shuttle.account.unsettled_usage())
            })
            .collect())
    }

    // Player Billing Methods

    fn compute_player_outstanding(
        &self,
        party: PlayerBillingParty<'_>,
        breakdown: PlayerPaymentBreakdown,
    ) -> PlayerOutstandingDto {
        let PlayerBillingParty {
            player_id,
            player_name,
            community_id,
            community_name,
            transactions: _,
        } = party;
        let mut outstanding_items = Vec::new();

        if breakdown.registration.outstanding > 0 {
            outstanding_items.push(OutstandingItemDto {
                item_type: "registration_fee".to_string(),
                amount: breakdown.registration.outstanding,
                description: "Tournament registration fee".to_string(),
                due_date: None,
            });
        }

        if breakdown.shuttle.bucket.outstanding > 0 {
            outstanding_items.push(OutstandingItemDto {
                item_type: "shuttle_deposit".to_string(),
                amount: breakdown.shuttle.bucket.outstanding,
                description: "Shuttle cock deposit".to_string(),
                due_date: None,
            });
        }

        PlayerOutstandingDto {
            player_id,
            player_name: player_name.to_string(),
            community_id,
            community_name: community_name.to_string(),
            outstanding_items,
            total_outstanding: breakdown.overall.outstanding,
            total_credit: breakdown.overall.credit,
        }
    }

    fn compute_player_receipts(
        &self,
        party: PlayerBillingParty<'_>,
        type_map: &HashMap<i16, TransactionType>,
        totals: PaymentTotals,
        breakdown: PlayerPaymentBreakdown,
    ) -> PlayerReceiptsDto {
        let PlayerBillingParty {
            player_id,
            player_name,
            community_id,
            community_name,
            transactions,
        } = party;
        let mut receipts = Vec::new();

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
            }
        }

        PlayerReceiptsDto {
            player_id,
            player_name: player_name.to_string(),
            community_id,
            community_name: community_name.to_string(),
            receipts,
            total_paid: totals.total_positive_paid,
            total_credit: breakdown.overall.credit,
        }
    }

    fn compute_player_summary(
        &self,
        party: PlayerBillingParty<'_>,
        breakdown: PlayerPaymentBreakdown,
        shuttles_used_count: i64,
    ) -> PlayerBillingSummaryDto {
        let PlayerBillingParty {
            player_id,
            player_name,
            community_id,
            community_name,
            transactions: _,
        } = party;
        let registration_fee_status = if breakdown.registration.outstanding == 0 {
            "paid".to_string()
        } else if breakdown.registration.paid > 0 {
            "partially_paid".to_string()
        } else {
            "unpaid".to_string()
        };
        let shuttle_status = if breakdown.shuttle.remaining_deposit >= 0 {
            "active".to_string()
        } else {
            "insufficient".to_string()
        };
        let overall_status = if breakdown.overall.outstanding == 0 {
            "fully_paid".to_string()
        } else if breakdown.overall.paid > 0 {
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
                required: breakdown.registration.required,
                paid: breakdown.registration.paid,
                outstanding: breakdown.registration.outstanding,
                credit: breakdown.registration.credit,
                status: registration_fee_status,
            },
            shuttle_cock_usage: ShuttleCockUsageDto {
                deposit_required: breakdown.shuttle.deposit_required,
                deposit_paid: breakdown.shuttle.deposit_paid,
                shuttles_used: shuttles_used_count,
                deposit_used: breakdown.shuttle.usage_cost,
                overflow_payment: breakdown.shuttle.overflow_payment,
                remaining_deposit: breakdown.shuttle.remaining_deposit,
                credit: breakdown.shuttle.bucket.credit,
                status: shuttle_status,
            },
            overall_balance: OverallBalanceDto {
                total_required: breakdown.overall.required,
                total_paid: breakdown.overall.paid,
                total_outstanding: breakdown.overall.outstanding,
                total_credit: breakdown.overall.credit,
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
        let (totals_by_player, shuttles_by_player) = tokio::join!(
            self.transaction_repo
                .sum_positive_amounts_by_player_and_type(&ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&ids, tournament_id),
        );
        let totals_by_player = totals_by_player?;
        let shuttles_by_player = shuttles_by_player?;
        let breakdown = payment_breakdown_for_player(
            player_id,
            i64::from(tournament.registration_fee),
            i64::from(tournament.shuttle_deposit),
            i64::from(tournament.shuttle_price),
            &totals_by_player,
            &shuttles_by_player,
        );

        Ok(self.compute_player_outstanding(
            PlayerBillingParty {
                player_id: player.id,
                player_name: &player.name,
                community_id: community.id,
                community_name: &community.name,
                transactions: &[],
            },
            breakdown,
        ))
    }

    pub async fn get_player_receipts(
        &self,
        context: BillingOperationContext,
        player_id: uuid::Uuid,
    ) -> Result<PlayerReceiptsDto, AppError> {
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
        let (transactions, shuttles_by_player) = tokio::join!(
            self.transaction_repo
                .list_by_player_ids(&ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&ids, tournament_id),
        );
        let transactions = transactions?;
        let shuttles_by_player = shuttles_by_player?;
        let totals = payment_totals(&transactions);
        let shuttle_usage_cost = shuttles_by_player.get(&player_id).copied().unwrap_or(0)
            * i64::from(tournament.shuttle_price);
        let breakdown = payment_breakdown(
            totals,
            PlayerBillingRates {
                registration_fee_required: i64::from(tournament.registration_fee),
                shuttle_deposit_required: i64::from(tournament.shuttle_deposit),
                shuttle_usage_cost,
            },
        );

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
            totals,
            breakdown,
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
        let (totals_by_player, shuttles_by_player) = tokio::join!(
            self.transaction_repo
                .sum_positive_amounts_by_player_and_type(&ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&ids, tournament_id),
        );
        let totals_by_player = totals_by_player?;
        let shuttles_by_player = shuttles_by_player?;
        let shuttles_used_count = shuttles_by_player.get(&player_id).copied().unwrap_or(0);
        let breakdown = payment_breakdown_for_player(
            player_id,
            i64::from(tournament.registration_fee),
            i64::from(tournament.shuttle_deposit),
            i64::from(tournament.shuttle_price),
            &totals_by_player,
            &shuttles_by_player,
        );

        Ok(self.compute_player_summary(
            PlayerBillingParty {
                player_id: player.id,
                player_name: &player.name,
                community_id: community.id,
                community_name: &community.name,
                transactions: &[],
            },
            breakdown,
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

        let (page, page_size) = pagination::normalize(page, page_size);
        let (players_result, all_player_ids_result) = tokio::join!(
            self.player_repo.list(
                crate::domain::repositories::player_repository::PlayerListParams {
                    page,
                    page_size,
                    search: None,
                    include_deleted: false,
                    tournament_id: Some(tournament_id),
                    community_id: Some(community_id),
                },
            ),
            self.player_repo
                .list_ids_for_community(tournament_id, community_id),
        );
        let players = players_result?;
        let all_player_ids = all_player_ids_result?;
        let total_players = all_player_ids.len() as u64;

        let (totals_by_player, shuttles_by_player) = tokio::join!(
            self.transaction_repo
                .sum_positive_amounts_by_player_and_type(&all_player_ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&all_player_ids, tournament_id),
        );
        let totals_by_player = totals_by_player?;
        let shuttles_by_player = shuttles_by_player?;
        let registration_fee_required = i64::from(tournament.registration_fee);
        let shuttle_deposit_required = i64::from(tournament.shuttle_deposit);
        let shuttle_price = i64::from(tournament.shuttle_price);

        let mut players_with_outstanding = 0;
        let mut total_outstanding_amount = 0;
        let mut total_credit_amount = 0;
        for player_id in &all_player_ids {
            let breakdown = payment_breakdown_for_player(
                *player_id,
                registration_fee_required,
                shuttle_deposit_required,
                shuttle_price,
                &totals_by_player,
                &shuttles_by_player,
            );
            if breakdown.overall.outstanding > 0 {
                players_with_outstanding += 1;
                total_outstanding_amount += breakdown.overall.outstanding;
            }
            total_credit_amount += breakdown.overall.credit;
        }

        let mut player_outstanding_items = Vec::new();
        for player in &players {
            let breakdown = payment_breakdown_for_player(
                player.id,
                registration_fee_required,
                shuttle_deposit_required,
                shuttle_price,
                &totals_by_player,
                &shuttles_by_player,
            );
            let outstanding = self.compute_player_outstanding(
                PlayerBillingParty {
                    player_id: player.id,
                    player_name: &player.name,
                    community_id: community.id,
                    community_name: &community.name,
                    transactions: &[],
                },
                breakdown,
            );

            player_outstanding_items.push(PlayerOutstandingItemDto {
                player_id: player.id,
                player_name: player.name.clone(),
                total_outstanding: outstanding.total_outstanding,
                total_credit: outstanding.total_credit,
                items: outstanding.outstanding_items,
            });
        }

        let total_pages = total_players.div_ceil(page_size);

        Ok(CommunityOutstandingDto {
            community_id: community.id,
            community_name: community.name,
            summary: CommunityOutstandingSummaryDto {
                total_players,
                players_with_outstanding,
                total_outstanding_amount,
                total_credit_amount,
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
        let tournament = self
            .tournament_service
            .find_by_id(tournament_id, context.actor)
            .await?;
        let community = self.authorize_community(context, community_id).await?;

        let (page, page_size) = pagination::normalize(page, page_size);
        let (players_result, all_player_ids_result) = tokio::join!(
            self.player_repo.list(
                crate::domain::repositories::player_repository::PlayerListParams {
                    page,
                    page_size,
                    search: None,
                    include_deleted: false,
                    tournament_id: Some(tournament_id),
                    community_id: Some(community_id),
                },
            ),
            self.player_repo
                .list_ids_for_community(tournament_id, community_id),
        );
        let players = players_result?;
        let all_player_ids = all_player_ids_result?;
        let total_players = all_player_ids.len() as u64;
        let page_player_ids: Vec<uuid::Uuid> = players.iter().map(|p| p.id).collect();

        let (page_transactions, totals_by_player, shuttles_by_player) = tokio::join!(
            self.transaction_repo
                .list_by_player_ids(&page_player_ids, tournament_id),
            self.transaction_repo
                .sum_positive_amounts_by_player_and_type(&all_player_ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&all_player_ids, tournament_id),
        );
        let page_transactions = page_transactions?;
        let totals_by_player = totals_by_player?;
        let shuttles_by_player = shuttles_by_player?;
        let registration_fee_required = i64::from(tournament.registration_fee);
        let shuttle_deposit_required = i64::from(tournament.shuttle_deposit);
        let shuttle_price = i64::from(tournament.shuttle_price);

        let type_ids: Vec<i16> = page_transactions
            .iter()
            .map(|t| t.transaction_type)
            .collect();
        let transaction_types = self.transaction_type_repo.find_by_ids(type_ids).await?;
        let type_map: HashMap<i16, TransactionType> = transaction_types
            .into_iter()
            .map(|tt| (tt.id, tt))
            .collect();

        let mut tx_by_player: HashMap<uuid::Uuid, Vec<Transaction>> = HashMap::new();
        for tx in page_transactions {
            tx_by_player.entry(tx.player_id).or_default().push(tx);
        }

        let mut players_with_payments = 0;
        let mut total_paid_amount = 0;
        let mut total_credit_amount = 0;
        for player_id in &all_player_ids {
            let totals = payment_totals_from_type_amounts(totals_by_player.get(player_id));
            let breakdown = payment_breakdown_for_player(
                *player_id,
                registration_fee_required,
                shuttle_deposit_required,
                shuttle_price,
                &totals_by_player,
                &shuttles_by_player,
            );
            if totals.total_positive_paid > 0 {
                players_with_payments += 1;
                total_paid_amount += totals.total_positive_paid;
            }
            total_credit_amount += breakdown.overall.credit;
        }

        let mut player_receipts_items = Vec::new();
        for player in &players {
            let player_txs = tx_by_player
                .get(&player.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let totals = payment_totals_from_type_amounts(totals_by_player.get(&player.id));
            let breakdown = payment_breakdown_for_player(
                player.id,
                registration_fee_required,
                shuttle_deposit_required,
                shuttle_price,
                &totals_by_player,
                &shuttles_by_player,
            );
            let receipts = self.compute_player_receipts(
                PlayerBillingParty {
                    player_id: player.id,
                    player_name: &player.name,
                    community_id: community.id,
                    community_name: &community.name,
                    transactions: player_txs,
                },
                &type_map,
                totals,
                breakdown,
            );

            player_receipts_items.push(PlayerReceiptsItemDto {
                player_id: player.id,
                player_name: player.name.clone(),
                total_paid: receipts.total_paid,
                total_credit: receipts.total_credit,
                receipts: receipts.receipts,
            });
        }

        let total_pages = total_players.div_ceil(page_size);

        Ok(CommunityReceiptsDto {
            community_id: community.id,
            community_name: community.name,
            summary: CommunityReceiptsSummaryDto {
                total_players,
                players_with_payments,
                total_paid_amount,
                total_credit_amount,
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
            .list_all_for_community(tournament_id, community_id)
            .await?;

        let player_ids: Vec<uuid::Uuid> = players.iter().map(|p| p.id).collect();
        let (totals_by_player, shuttles_by_player) = tokio::join!(
            self.transaction_repo
                .sum_positive_amounts_by_player_and_type(&player_ids, tournament_id),
            self.match_repo
                .sum_shuttles_used_by_player_ids(&player_ids, tournament_id),
        );
        let totals_by_player = totals_by_player?;
        let shuttles_by_player = shuttles_by_player?;
        let registration_fee_required = i64::from(tournament.registration_fee);
        let shuttle_deposit_required = i64::from(tournament.shuttle_deposit);
        let shuttle_price = i64::from(tournament.shuttle_price);

        let mut player_summary_items = Vec::new();
        let mut total_registration_required = 0;
        let mut total_registration_paid = 0;
        let mut total_registration_outstanding = 0;
        let mut total_registration_credit = 0;
        let mut total_shuttle_deposits_paid = 0;
        let mut total_shuttle_deposits_used = 0;
        let mut total_shuttle_overflow_payments = 0;
        let mut total_shuttle_remaining = 0;
        let mut total_shuttle_credit = 0;
        let mut total_required = 0;
        let mut total_paid = 0;
        let mut total_outstanding = 0;
        let mut total_credit = 0;

        for player in &players {
            let shuttles_used_count = shuttles_by_player.get(&player.id).copied().unwrap_or(0);
            let breakdown = payment_breakdown_for_player(
                player.id,
                registration_fee_required,
                shuttle_deposit_required,
                shuttle_price,
                &totals_by_player,
                &shuttles_by_player,
            );
            let summary = self.compute_player_summary(
                PlayerBillingParty {
                    player_id: player.id,
                    player_name: &player.name,
                    community_id: community.id,
                    community_name: &community.name,
                    transactions: &[],
                },
                breakdown,
                shuttles_used_count,
            );

            total_registration_required += summary.registration_fee.required;
            total_registration_paid += summary.registration_fee.paid;
            total_registration_outstanding += summary.registration_fee.outstanding;
            total_registration_credit += summary.registration_fee.credit;
            total_shuttle_deposits_paid += summary.shuttle_cock_usage.deposit_paid;
            total_shuttle_deposits_used += summary.shuttle_cock_usage.deposit_used;
            total_shuttle_overflow_payments += summary.shuttle_cock_usage.overflow_payment;
            total_shuttle_remaining += summary.shuttle_cock_usage.remaining_deposit;
            total_shuttle_credit += summary.shuttle_cock_usage.credit;
            total_required += summary.overall_balance.total_required;
            total_paid += summary.overall_balance.total_paid;
            total_outstanding += summary.overall_balance.total_outstanding;
            total_credit += summary.overall_balance.total_credit;

            player_summary_items.push(PlayerSummaryItemDto {
                player_id: player.id,
                player_name: player.name.clone(),
                status: summary.overall_balance.status,
                total_paid: summary.overall_balance.total_paid,
                total_outstanding: summary.overall_balance.total_outstanding,
                total_credit: summary.overall_balance.total_credit,
            });
        }

        Ok(CommunityBillingSummaryDto {
            community_id: community.id,
            community_name: community.name,
            summary: CommunityDetailedSummaryDto {
                total_players: players.len() as u64,
                registration_fees: RegistrationFeeSummaryDto {
                    total_required: total_registration_required,
                    total_paid: total_registration_paid,
                    total_outstanding: total_registration_outstanding,
                    total_credit: total_registration_credit,
                },
                shuttle_deposits: ShuttleDepositSummaryDto {
                    total_deposits_paid: total_shuttle_deposits_paid,
                    total_deposits_used: total_shuttle_deposits_used,
                    total_overflow_payments: total_shuttle_overflow_payments,
                    total_remaining: total_shuttle_remaining,
                    total_credit: total_shuttle_credit,
                },
                overall_balance: OverallBalanceSummaryDto {
                    total_required,
                    total_paid,
                    total_outstanding,
                    total_credit,
                },
            },
            players: player_summary_items,
        })
    }
}
