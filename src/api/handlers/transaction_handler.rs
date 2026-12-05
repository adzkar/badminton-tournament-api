use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::api::dto::transaction_dto::{
    CreateTransactionDto, TransactionDto, TransactionQueryParams, UpdateTransactionDto,
};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::tournament_access_policy::TournamentActor;
use crate::services::transaction_service::{
    TransactionCreateServiceParams, TransactionListContext, TransactionOperationContext,
    TransactionService, TransactionUpdateServiceParams,
};

fn operation_context(
    tournament_id: Uuid,
    claims: &Claims,
) -> Result<TransactionOperationContext, AppError> {
    Ok(TransactionOperationContext {
        tournament_id,
        actor: TournamentActor::from_claims(claims)?,
    })
}

/// GET /tournaments/{tournament_id}/transactions
/// Protected — requires valid Bearer token.
/// Returns a paginated list of transactions for a specific tournament.
/// RBAC: superadmin (full access), admin (assigned tournaments only), viewer (none)
pub async fn list_transactions(
    State(transaction_service): State<Arc<TransactionService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<TransactionQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<TransactionDto>>>, AppError> {
    let ctx = TransactionListContext {
        page: params.page,
        page_size: params.page_size,
        search: params.search.clone(),
        include_deleted: params.include_deleted,
        player_id: params.player_id,
        community_id: params.community_id,
        transaction_type: params.transaction_type,
        tournament_id,
        actor: TournamentActor::from_claims(&claims)?,
    };

    let transactions = transaction_service.list(ctx.clone()).await?;
    let total = transaction_service.count(ctx).await?;

    let response = ListResponse::new(
        transactions,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Transactions retrieved successfully",
        response,
    )))
}

/// GET /tournaments/{tournament_id}/transactions/{id}
/// Protected — requires valid Bearer token.
/// Returns a single transaction by ID.
/// RBAC: superadmin (full access), admin (assigned tournaments only), viewer (none)
pub async fn get_transaction(
    State(transaction_service): State<Arc<TransactionService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<TransactionDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;
    let transaction = transaction_service.find_by_id(id, context).await?;

    Ok(Json(SuccessResponse::new(
        "Transaction retrieved successfully",
        transaction,
    )))
}

/// POST /tournaments/{tournament_id}/transactions
/// Protected — requires valid Bearer token.
/// Creates a new transaction.
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn create_transaction(
    State(transaction_service): State<Arc<TransactionService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<CreateTransactionDto>,
) -> Result<Json<SuccessResponse<TransactionDto>>, AppError> {
    let actor = TournamentActor::from_claims(&claims)?;
    let created_by = actor.user_id.ok_or(AppError::Unauthorized)?;
    let context = TransactionOperationContext {
        tournament_id,
        actor,
    };

    let params = TransactionCreateServiceParams {
        player_id: dto.player_id,
        transaction_type: dto.transaction_type,
        payment_method: dto.payment_method,
        amount: dto.amount,
        notes: dto.notes,
        transacted_at: dto.transacted_at,
        created_by,
    };
    let transaction = transaction_service.create(context, params).await?;

    Ok(Json(SuccessResponse::new(
        "Transaction created successfully",
        transaction,
    )))
}

/// PUT /tournaments/{tournament_id}/transactions/{id}
/// Protected — requires valid Bearer token.
/// Updates a transaction.
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn update_transaction(
    State(transaction_service): State<Arc<TransactionService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    JsonExtractor(dto): JsonExtractor<UpdateTransactionDto>,
) -> Result<Json<SuccessResponse<TransactionDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;

    let params = TransactionUpdateServiceParams {
        player_id: dto.player_id,
        transaction_type: dto.transaction_type,
        payment_method: dto.payment_method,
        amount: dto.amount,
        notes: dto.notes,
        transacted_at: dto.transacted_at,
    };
    let transaction = transaction_service.update(id, context, params).await?;

    Ok(Json(SuccessResponse::new(
        "Transaction updated successfully",
        transaction,
    )))
}

/// DELETE /tournaments/{tournament_id}/transactions/{id}
/// Protected — requires valid Bearer token.
/// Soft deletes a transaction.
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn delete_transaction(
    State(transaction_service): State<Arc<TransactionService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;

    transaction_service.delete(id, context).await?;
    Ok(Json(SuccessResponse::new(
        "Transaction deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{tournament_id}/transactions/{id}/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted transaction.
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn restore_transaction(
    State(transaction_service): State<Arc<TransactionService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<TransactionDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;

    let transaction = transaction_service.restore(id, context).await?;
    Ok(Json(SuccessResponse::new(
        "Transaction restored successfully",
        transaction,
    )))
}
