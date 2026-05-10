use std::collections::HashMap;
use std::sync::Arc;

use crate::api::dto::transaction_dto::TransactionDto;
use crate::domain::models::community::Community;
use crate::domain::models::player::Player;
use crate::domain::models::transaction::Transaction;
use crate::domain::models::transaction_type::TransactionType;
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::player_repository::PlayerRepository;
use crate::domain::repositories::transaction_repository::{
    TransactionCreateParams, TransactionListParams, TransactionRepository, TransactionUpdateParams,
};
use crate::domain::repositories::transaction_type_repository::TransactionTypeRepository;
use crate::error::AppError;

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
    pub user_id: Option<uuid::Uuid>,
    pub is_superadmin: bool,
    pub is_viewer: bool,
}

#[derive(Debug, Clone)]
pub struct TransactionOperationContext {
    pub tournament_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub is_superadmin: bool,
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
}

impl TransactionService {
    pub fn new(
        transaction_repo: Arc<dyn TransactionRepository>,
        player_repo: Arc<dyn PlayerRepository>,
        transaction_type_repo: Arc<dyn TransactionTypeRepository>,
        community_repo: Arc<dyn CommunityRepository>,
    ) -> Self {
        Self {
            transaction_repo,
            player_repo,
            transaction_type_repo,
            community_repo,
        }
    }

    fn validate_transaction_type(&self, transaction_type: i32) -> Result<(), AppError> {
        // Valid transaction types are 1-5 per the seed table
        if !(1..=5).contains(&transaction_type) {
            return Err(AppError::TransactionInvalidType(transaction_type));
        }
        Ok(())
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

    async fn get_transaction_type_name(&self, transaction_type: i32) -> String {
        match self
            .transaction_type_repo
            .find_by_id(transaction_type as i16)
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
            Some(balance as i32)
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
        })
    }

    pub async fn list(&self, ctx: TransactionListContext) -> Result<Vec<TransactionDto>, AppError> {
        // RBAC check: viewers can only read, admins and superadmins have full access
        if ctx.is_viewer {
            // Viewers can read - no additional check needed
        } else if !ctx.is_superadmin {
            if let Some(uid) = ctx.user_id {
                // For non-superadmin, check tournament access
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, ctx.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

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
        let type_ids: Vec<i16> = transactions
            .iter()
            .map(|t| t.transaction_type as i16)
            .collect();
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
                .get(&(transaction.transaction_type as i16))
                .map(|tt| tt.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());

            let running_balance = running_balance_map.get(&transaction.id).map(|&b| b as i32);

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
            });
        }

        Ok(result)
    }

    pub async fn count(&self, ctx: TransactionListContext) -> Result<u64, AppError> {
        // RBAC check: viewers can only read, admins and superadmins have full access
        if ctx.is_viewer {
            // Viewers can read - no additional check needed
        } else if !ctx.is_superadmin {
            if let Some(uid) = ctx.user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, ctx.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.transaction_repo
            .count(
                ctx.tournament_id,
                ctx.search.as_deref(),
                ctx.player_id,
                ctx.community_id,
                ctx.transaction_type,
            )
            .await
    }

    pub async fn find_by_id(
        &self,
        id: uuid::Uuid,
        context: TransactionOperationContext,
    ) -> Result<TransactionDto, AppError> {
        let transaction = self.transaction_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, transaction.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.to_dto(transaction, true).await
    }

    pub async fn create(
        &self,
        context: TransactionOperationContext,
        params: TransactionCreateServiceParams,
    ) -> Result<TransactionDto, AppError> {
        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, context.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Validate transaction type
        self.validate_transaction_type(params.transaction_type)?;

        // Validate payment method
        self.validate_payment_method(&params.payment_method)?;

        // Validate amount is not zero
        if params.amount == 0 {
            return Err(AppError::TransactionAmountZero);
        }

        // Validate player belongs to tournament
        self.validate_player_belongs_to_tournament(params.player_id, context.tournament_id)
            .await?;

        let repo_params = TransactionCreateParams {
            tournament_id: context.tournament_id,
            player_id: params.player_id,
            transaction_type: params.transaction_type,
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
        // First, find the transaction to get its tournament_id
        let transaction = self.transaction_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, transaction.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        // Validate transaction type if provided
        if let Some(transaction_type) = params.transaction_type {
            self.validate_transaction_type(transaction_type)?;
        }

        // Validate payment method if provided
        if let Some(payment_method) = &params.payment_method {
            self.validate_payment_method(payment_method)?;
        }

        // Validate amount if provided
        if let Some(amount) = params.amount {
            if amount == 0 {
                return Err(AppError::TransactionAmountZero);
            }
        }

        // Validate player_id if provided
        if let Some(player_id) = params.player_id {
            self.validate_player_belongs_to_tournament(player_id, transaction.tournament_id)
                .await?;
        }

        let repo_params = TransactionUpdateParams {
            player_id: params.player_id,
            transaction_type: params.transaction_type,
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
        // First, find the transaction to get its tournament_id
        let transaction = self.transaction_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !context.is_superadmin {
            if let Some(uid) = context.user_id {
                let has_access = self
                    .player_repo
                    .check_tournament_access(uid, transaction.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.transaction_repo.delete(id).await
    }
}
