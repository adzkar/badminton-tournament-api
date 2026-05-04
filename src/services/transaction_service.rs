use std::collections::HashMap;
use std::sync::Arc;

use crate::api::dto::transaction_dto::TransactionDto;
use crate::domain::models::player::Player;
use crate::domain::models::transaction::Transaction;
use crate::domain::models::transaction_type::TransactionType;
use crate::domain::repositories::player_repository::PlayerRepository;
use crate::domain::repositories::transaction_repository::{
    TransactionListParams, TransactionRepository,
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

pub struct TransactionService {
    transaction_repo: Arc<dyn TransactionRepository>,
    player_repo: Arc<dyn PlayerRepository>,
    transaction_type_repo: Arc<dyn TransactionTypeRepository>,
}

impl TransactionService {
    pub fn new(
        transaction_repo: Arc<dyn TransactionRepository>,
        player_repo: Arc<dyn PlayerRepository>,
        transaction_type_repo: Arc<dyn TransactionTypeRepository>,
    ) -> Self {
        Self {
            transaction_repo,
            player_repo,
            transaction_type_repo,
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
        let player_name = match player {
            Ok(p) => p.name,
            Err(_) => "Unknown".to_string(),
        };

        let transaction_type_name = self
            .get_transaction_type_name(transaction.transaction_type)
            .await;

        // running_balance is computed via SQL window function - for now set to None
        // This will need to be implemented with a custom query
        let running_balance = if include_running_balance {
            Some(0) // TODO: Implement SQL window function query
        } else {
            None
        };

        Ok(TransactionDto {
            id: transaction.id,
            tournament_id: transaction.tournament_id,
            player_id: transaction.player_id,
            player_name,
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
            transaction_type: ctx.transaction_type,
        };

        let transactions = self.transaction_repo.list(params).await?;

        // Batch fetch all unique players
        let player_ids: Vec<uuid::Uuid> = transactions.iter().map(|t| t.player_id).collect();
        let players = self.player_repo.find_by_ids(player_ids).await?;
        let player_map: HashMap<uuid::Uuid, Player> =
            players.into_iter().map(|p| (p.id, p)).collect();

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

        let mut result = Vec::new();
        for transaction in transactions {
            let player_name = player_map
                .get(&transaction.player_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());

            let transaction_type_name = type_map
                .get(&(transaction.transaction_type as i16))
                .map(|tt| tt.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());

            // TODO: Implement running_balance computation with SQL window function
            let running_balance = None;

            result.push(TransactionDto {
                id: transaction.id,
                tournament_id: transaction.tournament_id,
                player_id: transaction.player_id,
                player_name,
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

        // TODO: Implement running_balance computation with SQL window function
        self.to_dto(transaction, true).await
    }

    pub async fn create(
        &self,
        context: TransactionOperationContext,
        player_id: uuid::Uuid,
        transaction_type: i32,
        payment_method: String,
        amount: i32,
        notes: Option<String>,
        transacted_at: chrono::NaiveDate,
        created_by: uuid::Uuid,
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
        self.validate_transaction_type(transaction_type)?;

        // Validate payment method
        self.validate_payment_method(&payment_method)?;

        // Validate amount is not zero
        if amount == 0 {
            return Err(AppError::TransactionAmountZero);
        }

        // Validate player belongs to tournament
        self.validate_player_belongs_to_tournament(player_id, context.tournament_id)
            .await?;

        let transaction = self
            .transaction_repo
            .create(
                context.tournament_id,
                player_id,
                transaction_type,
                payment_method,
                amount,
                notes,
                transacted_at,
                created_by,
            )
            .await?;

        // running_balance omitted from create response per spec
        self.to_dto(transaction, false).await
    }

    pub async fn update(
        &self,
        id: uuid::Uuid,
        context: TransactionOperationContext,
        player_id: Option<uuid::Uuid>,
        transaction_type: Option<i32>,
        payment_method: Option<String>,
        amount: Option<i32>,
        notes: Option<String>,
        transacted_at: Option<chrono::NaiveDate>,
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
        if let Some(transaction_type) = transaction_type {
            self.validate_transaction_type(transaction_type)?;
        }

        // Validate payment method if provided
        if let Some(payment_method) = &payment_method {
            self.validate_payment_method(payment_method)?;
        }

        // Validate amount if provided
        if let Some(amount) = amount {
            if amount == 0 {
                return Err(AppError::TransactionAmountZero);
            }
        }

        // Validate player_id if provided
        if let Some(player_id) = player_id {
            self.validate_player_belongs_to_tournament(player_id, transaction.tournament_id)
                .await?;
        }

        let transaction = self
            .transaction_repo
            .update(
                id,
                player_id,
                transaction_type,
                payment_method,
                amount,
                notes,
                transacted_at,
            )
            .await?;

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
