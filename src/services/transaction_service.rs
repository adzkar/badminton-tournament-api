use std::collections::HashMap;
use std::sync::Arc;

use crate::api::dto::transaction_dto::TransactionDto;
use crate::domain::models::community::Community;
use crate::domain::models::player::Player;
use crate::domain::models::transaction::{
    transaction_amount_sign_valid, transaction_date_valid, Transaction,
};
use crate::domain::models::transaction_type::TransactionType;
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::player_repository::PlayerRepository;
use crate::domain::repositories::transaction_repository::{
    TransactionCreateParams, TransactionListParams, TransactionRepository, TransactionUpdateParams,
};
use crate::domain::repositories::transaction_type_repository::TransactionTypeRepository;
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Clone)]
pub struct TransactionListContext {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
    pub player_id: Option<uuid::Uuid>,
    pub community_id: Option<uuid::Uuid>,
    pub transaction_type: Option<i32>,
    pub tournament_id: uuid::Uuid,
    pub actor: TournamentActor,
}

#[derive(Debug, Clone, Copy)]
pub struct TransactionOperationContext {
    pub tournament_id: uuid::Uuid,
    pub actor: TournamentActor,
}

#[derive(Debug, Clone)]
pub struct TransactionCreateServiceParams {
    pub player_id: uuid::Uuid,
    pub transaction_type: i32,
    pub payment_method: String,
    pub amount: i32,
    pub notes: Option<String>,
    pub transacted_at: chrono::NaiveDate,
    pub created_by: uuid::Uuid,
}

#[derive(Debug, Clone)]
pub struct TransactionUpdateServiceParams {
    pub player_id: Option<uuid::Uuid>,
    pub transaction_type: Option<i32>,
    pub payment_method: Option<String>,
    pub amount: Option<i32>,
    pub notes: Option<String>,
    pub transacted_at: Option<chrono::NaiveDate>,
}

pub struct TransactionService {
    transaction_repo: Arc<dyn TransactionRepository>,
    player_repo: Arc<dyn PlayerRepository>,
    transaction_type_repo: Arc<dyn TransactionTypeRepository>,
    community_repo: Arc<dyn CommunityRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl TransactionService {
    pub fn new(
        transaction_repo: Arc<dyn TransactionRepository>,
        player_repo: Arc<dyn PlayerRepository>,
        transaction_type_repo: Arc<dyn TransactionTypeRepository>,
        community_repo: Arc<dyn CommunityRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            transaction_repo,
            player_repo,
            transaction_type_repo,
            community_repo,
            access_policy,
        }
    }

    async fn validate_transaction_type(&self, transaction_type: i32) -> Result<i16, AppError> {
        let transaction_type_id = i16::try_from(transaction_type)
            .map_err(|_| AppError::TransactionInvalidType(transaction_type))?;

        self.transaction_type_repo
            .find_by_id(transaction_type_id)
            .await
            .map_err(|error| match error {
                AppError::TransactionTypeNotFound(_) => {
                    AppError::TransactionInvalidType(transaction_type)
                }
                error => error,
            })?;

        Ok(transaction_type_id)
    }

    fn validate_amount_for_type(&self, transaction_type: i16, amount: i32) -> Result<(), AppError> {
        if amount == 0 {
            return Err(AppError::TransactionAmountZero);
        }

        if transaction_amount_sign_valid(transaction_type, amount) {
            Ok(())
        } else {
            Err(AppError::TransactionInvalidAmountForType {
                transaction_type,
                amount,
            })
        }
    }

    fn validate_transacted_at(&self, transacted_at: chrono::NaiveDate) -> Result<(), AppError> {
        if transaction_date_valid(transacted_at, chrono::Utc::now().date_naive()) {
            Ok(())
        } else {
            Err(AppError::TransactionInvalidDate)
        }
    }

    fn validate_payment_method(&self, payment_method: &str) -> Result<(), AppError> {
        match payment_method {
            "transfer" | "cash" => Ok(()),
            _ => Err(AppError::TransactionInvalidPaymentMethod(
                payment_method.to_string(),
            )),
        }
    }

    async fn validate_player_belongs_to_tournament(
        &self,
        player_id: uuid::Uuid,
        tournament_id: uuid::Uuid,
    ) -> Result<Player, AppError> {
        let player = self.player_repo.find_by_id(player_id).await?;
        if player.tournament_id != tournament_id {
            return Err(AppError::PlayerNotFound(player_id));
        }
        Ok(player)
    }

    async fn get_transaction_type_name(&self, transaction_type: i16) -> String {
        match self
            .transaction_type_repo
            .find_by_id(transaction_type)
            .await
        {
            Ok(tt) => tt.name,
            Err(_) => "Unknown".to_string(),
        }
    }

    async fn to_dto(
        &self,
        transaction: Transaction,
        include_running_balance: bool,
    ) -> Result<TransactionDto, AppError> {
        let player = self.player_repo.find_by_id(transaction.player_id).await;
        let (player_name, community_name) = match &player {
            Ok(p) => {
                let community = self.community_repo.find_by_id(p.community_id).await;
                let community_name = match community {
                    Ok(c) => c.name,
                    Err(_) => "Unknown".to_string(),
                };
                (p.name.clone(), community_name)
            }
            Err(_) => ("Unknown".to_string(), "Unknown".to_string()),
        };

        let transaction_type_name = self
            .get_transaction_type_name(transaction.transaction_type)
            .await;

        let running_balance = if include_running_balance {
            let balance = self
                .transaction_repo
                .find_running_balance(transaction.id, transaction.tournament_id)
                .await?;
            Some(balance)
        } else {
            None
        };

        Ok(TransactionDto {
            id: transaction.id,
            tournament_id: transaction.tournament_id,
            player_id: transaction.player_id,
            player_name,
            community_name,
            transaction_type: transaction.transaction_type,
            transaction_type_name,
            payment_method: transaction.payment_method,
            amount: transaction.amount,
            running_balance,
            notes: transaction.notes,
            transacted_at: transaction.transacted_at,
            created_by: transaction.created_by,
            created_at: transaction.created_at,
            updated_at: transaction.updated_at,
            deleted_at: transaction.deleted_at,
            prize_rank_id: transaction.prize_rank_id,
        })
    }

    pub async fn list(&self, ctx: TransactionListContext) -> Result<Vec<TransactionDto>, AppError> {
        self.access_policy
            .require_access(ctx.actor, ctx.tournament_id)
            .await?;

        let params = TransactionListParams {
            page: ctx.page,
            page_size: ctx.page_size,
            search: ctx.search,
            include_deleted: ctx.include_deleted,
            tournament_id: ctx.tournament_id,
            player_id: ctx.player_id,
            community_id: ctx.community_id,
            transaction_type: ctx.transaction_type,
        };

        let transactions = self.transaction_repo.list(params).await?;

        // Batch fetch all unique players
        let player_ids: Vec<uuid::Uuid> = transactions.iter().map(|t| t.player_id).collect();
        let players = self.player_repo.find_by_ids(player_ids).await?;
        let player_map: HashMap<uuid::Uuid, Player> =
            players.into_iter().map(|p| (p.id, p)).collect();

        // Batch fetch all unique communities from players
        let community_ids: Vec<uuid::Uuid> = player_map
            .values()
            .map(|p| p.community_id)
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        let communities = self.community_repo.find_by_ids(community_ids).await?;
        let community_map: HashMap<uuid::Uuid, Community> =
            communities.into_iter().map(|c| (c.id, c)).collect();

        // Batch fetch all unique transaction types
        let type_ids: Vec<i16> = transactions.iter().map(|t| t.transaction_type).collect();
        let transaction_types = self.transaction_type_repo.find_by_ids(type_ids).await?;
        let type_map: HashMap<i16, TransactionType> = transaction_types
            .into_iter()
            .map(|tt| (tt.id, tt))
            .collect();

        // Batch compute running balances for the page
        let transaction_ids: Vec<uuid::Uuid> = transactions.iter().map(|t| t.id).collect();
        let running_balance_map = self
            .transaction_repo
            .find_running_balances_for_ids(&transaction_ids, ctx.tournament_id)
            .await?;

        let mut result = Vec::new();
        for transaction in transactions {
            let player_name = player_map
                .get(&transaction.player_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());

            let community_name = player_map
                .get(&transaction.player_id)
                .and_then(|p| community_map.get(&p.community_id))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());

            let transaction_type_name = type_map
                .get(&(transaction.transaction_type))
                .map(|tt| tt.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());

            let running_balance = running_balance_map.get(&transaction.id).copied();

            result.push(TransactionDto {
                id: transaction.id,
                tournament_id: transaction.tournament_id,
                player_id: transaction.player_id,
                player_name,
                community_name,
                transaction_type: transaction.transaction_type,
                transaction_type_name,
                payment_method: transaction.payment_method,
                amount: transaction.amount,
                running_balance,
                notes: transaction.notes,
                transacted_at: transaction.transacted_at,
                created_by: transaction.created_by,
                created_at: transaction.created_at,
                updated_at: transaction.updated_at,
                deleted_at: transaction.deleted_at,
                prize_rank_id: transaction.prize_rank_id,
            });
        }

        Ok(result)
    }

    pub async fn count(&self, ctx: TransactionListContext) -> Result<u64, AppError> {
        self.access_policy
            .require_access(ctx.actor, ctx.tournament_id)
            .await?;

        self.transaction_repo
            .count(
                ctx.tournament_id,
                ctx.search.as_deref(),
                ctx.player_id,
                ctx.community_id,
                ctx.transaction_type,
                ctx.include_deleted,
            )
            .await
    }

    pub async fn find_by_id(
        &self,
        id: uuid::Uuid,
        context: TransactionOperationContext,
    ) -> Result<TransactionDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let transaction = self.transaction_repo.find_by_id(id).await?;
        if transaction.tournament_id != context.tournament_id {
            return Err(AppError::TransactionNotFound(id));
        }

        self.to_dto(transaction, true).await
    }

    pub async fn create(
        &self,
        context: TransactionOperationContext,
        params: TransactionCreateServiceParams,
    ) -> Result<TransactionDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        // Validate transaction type against the current reference rows.
        let transaction_type = self
            .validate_transaction_type(params.transaction_type)
            .await?;

        // Validate payment method
        self.validate_payment_method(&params.payment_method)?;

        // Validate amount zero/sign semantics before writing.
        self.validate_amount_for_type(transaction_type, params.amount)?;

        self.validate_transacted_at(params.transacted_at)?;

        // Validate player belongs to tournament
        self.validate_player_belongs_to_tournament(params.player_id, context.tournament_id)
            .await?;

        let repo_params = TransactionCreateParams {
            tournament_id: context.tournament_id,
            player_id: params.player_id,
            transaction_type,
            payment_method: params.payment_method,
            amount: params.amount,
            notes: params.notes,
            transacted_at: params.transacted_at,
            created_by: params.created_by,
        };
        let transaction = self.transaction_repo.create(repo_params).await?;

        // running_balance omitted from create response per spec
        self.to_dto(transaction, false).await
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        context: TransactionOperationContext,
        params: TransactionUpdateServiceParams,
    ) -> Result<TransactionDto, AppError> {
        // After access validation, fetch the transaction to verify its tournament binding
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let transaction = self.transaction_repo.find_by_id(id).await?;
        if transaction.tournament_id != context.tournament_id {
            return Err(AppError::TransactionNotFound(id));
        }
        reject_prize_payout_row(&transaction)?;

        let validated_transaction_type = match params.transaction_type {
            Some(transaction_type) => Some(self.validate_transaction_type(transaction_type).await?),
            None => None,
        };
        let effective_transaction_type =
            validated_transaction_type.unwrap_or(transaction.transaction_type);
        let effective_amount = params.amount.unwrap_or(transaction.amount);
        let effective_transacted_at = params.transacted_at.unwrap_or(transaction.transacted_at);

        // Validate the final type/amount pair, including when only one side is updated.
        self.validate_amount_for_type(effective_transaction_type, effective_amount)?;
        self.validate_transacted_at(effective_transacted_at)?;

        // Validate payment method if provided
        if let Some(payment_method) = &params.payment_method {
            self.validate_payment_method(payment_method)?;
        }

        // Validate player_id if provided
        if let Some(player_id) = params.player_id {
            self.validate_player_belongs_to_tournament(player_id, transaction.tournament_id)
                .await?;
        }

        let repo_params = TransactionUpdateParams {
            player_id: params.player_id,
            transaction_type: validated_transaction_type,
            payment_method: params.payment_method,
            amount: params.amount,
            notes: params.notes,
            transacted_at: params.transacted_at,
        };
        let transaction = self.transaction_repo.update(id, repo_params).await?;

        // running_balance omitted from update response per spec
        self.to_dto(transaction, false).await
    }

    pub async fn delete(
        &self,
        id: uuid::Uuid,
        context: TransactionOperationContext,
    ) -> Result<(), AppError> {
        // After access validation, fetch the transaction to verify its tournament binding
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let transaction = self
            .transaction_repo
            .find_by_id_including_deleted(id)
            .await?;
        if transaction.tournament_id != context.tournament_id {
            return Err(AppError::TransactionNotFound(id));
        }
        reject_prize_payout_row(&transaction)?;

        self.transaction_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: uuid::Uuid,
        context: TransactionOperationContext,
    ) -> Result<TransactionDto, AppError> {
        self.access_policy
            .require_access(context.actor, context.tournament_id)
            .await?;

        let transaction = self
            .transaction_repo
            .find_by_id_including_deleted(id)
            .await?;
        if transaction.tournament_id != context.tournament_id {
            return Err(AppError::TransactionNotFound(id));
        }
        // A voided payout row never comes back on its own: that would count it
        // next to the fresh rows of a later payout, or against an unpaid rank.
        reject_prize_payout_row(&transaction)?;

        let restored = self.transaction_repo.restore(id).await?;
        self.to_dto(restored, true).await
    }
}

/// Ledger rows created by a prize payout change only through mark-as-paid and
/// void (ADR-0014). `prize_rank_id` is set once at insert and never changes.
fn reject_prize_payout_row(transaction: &Transaction) -> Result<(), AppError> {
    match transaction.prize_rank_id {
        Some(_) => Err(AppError::TransactionLinkedToPrizePayout(transaction.id)),
        None => Ok(()),
    }
}
