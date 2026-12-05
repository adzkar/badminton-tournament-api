use axum::{
    extract::{Extension, Path, Query, State},
    Json,
};
use std::sync::Arc;

use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::api::dto::transaction_type_dto::{TransactionTypeDto, TransactionTypeListQueryParams};
use crate::domain::repositories::transaction_type_repository::{
    TransactionTypeListParams, TransactionTypeRepository,
};
use crate::error::AppError;
use crate::services::auth_service::Claims;

/// GET /transaction-types
/// Protected — requires valid Bearer token.
/// Returns a paginated list of transaction types.
pub async fn list_transaction_types(
    State(transaction_type_repository): State<Arc<dyn TransactionTypeRepository>>,
    Extension(_claims): Extension<Claims>,
    Query(params): Query<TransactionTypeListQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<TransactionTypeDto>>>, AppError> {
    let list_params = TransactionTypeListParams {
        page: params.page,
        page_size: params.page_size,
        search: params.search.clone(),
    };

    let transaction_types = transaction_type_repository.list(list_params).await?;

    let transaction_type_dtos: Vec<TransactionTypeDto> = transaction_types
        .into_iter()
        .map(|t| TransactionTypeDto {
            id: t.id,
            name: t.name,
        })
        .collect();

    let total = transaction_type_dtos.len() as i64;

    let response = ListResponse::new(
        transaction_type_dtos,
        total,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Transaction types retrieved successfully",
        response,
    )))
}

/// GET /transaction-types/{id}
/// Protected — requires valid Bearer token.
/// Returns a single transaction type by ID.
pub async fn get_transaction_type(
    State(transaction_type_repository): State<Arc<dyn TransactionTypeRepository>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<i16>,
) -> Result<Json<SuccessResponse<TransactionTypeDto>>, AppError> {
    let transaction_type = transaction_type_repository.find_by_id(id).await?;

    let dto = TransactionTypeDto {
        id: transaction_type.id,
        name: transaction_type.name,
    };

    Ok(Json(SuccessResponse::new(
        "Transaction type retrieved successfully",
        dto,
    )))
}
