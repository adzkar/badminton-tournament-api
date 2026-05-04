use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::transaction_dto::{CreateTransactionDto, TransactionDto, TransactionQueryParams, UpdateTransactionDto};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::transaction_service::{TransactionListContext, TransactionOperationContext, TransactionService};

/// GET /tournaments/{tournament_id}/transactions
/// Protected — requires valid Bearer token.
/// Returns a paginated list of transactions for a specific tournament.
/// RBAC: superadmin (full access), admin (assigned tournaments only), viewer (read only)
pub async fn list_transactions(
    State(transaction_service): State<Arc<TransactionService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<TransactionQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<TransactionDto>>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");
    
    // Check if user is viewer
    let is_viewer = claims.roles.iter().any(|r| r == "viewer");

    let ctx = TransactionListContext {
        page: params.page,
        page_size: params.page_size,
        search: params.search.clone(),
        include_deleted: params.include_deleted,
        player_id: params.player_id,
        transaction_type: params.transaction_type,
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
        is_viewer,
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

/// GET /tournaments/{tournament_id}/transactions/:id
/// Protected — requires valid Bearer token.
/// Returns a single transaction by ID.
/// RBAC: superadmin (full access), admin (assigned tournaments only), viewer (read only)
pub async fn get_transaction(
    State(transaction_service): State<Arc<TransactionService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<TransactionDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = TransactionOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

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
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = TransactionOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let transaction = transaction_service.create(
        context,
        dto.player_id,
        dto.transaction_type,
        dto.payment_method,
        dto.amount,
        dto.notes,
        dto.transacted_at,
        user_id,
    ).await?;

    Ok(Json(SuccessResponse::new(
        "Transaction created successfully",
        transaction,
    )))
}

/// PUT /tournaments/{tournament_id}/transactions/:id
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

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = TransactionOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let transaction = transaction_service.update(
        id,
        context,
        dto.player_id,
        dto.transaction_type,
        dto.payment_method,
        dto.amount,
        dto.notes,
        dto.transacted_at,
    ).await?;

    Ok(Json(SuccessResponse::new(
        "Transaction updated successfully",
        transaction,
    )))
}

/// DELETE /tournaments/{tournament_id}/transactions/:id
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

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = TransactionOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    transaction_service.delete(id, context).await?;
    Ok(Json(SuccessResponse::new(
        "Transaction deleted successfully",
        serde_json::json!({}),
    )))
}
