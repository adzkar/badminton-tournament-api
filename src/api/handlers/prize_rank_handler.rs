use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::prize_rank_dto::{
    PrizeRankCreateDto, PrizeRankDto, PrizeRankMarkPaidDto, PrizeRankQueryParams,
    PrizeRankUpdateDto,
};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::prize_rank_service::{
    PrizeRankListContext, PrizeRankOperationContext, PrizeRankService,
};
use crate::services::tournament_access_policy::TournamentActor;

fn operation_context(
    tournament_id: Uuid,
    claims: &Claims,
) -> Result<PrizeRankOperationContext, AppError> {
    Ok(PrizeRankOperationContext {
        tournament_id,
        actor: TournamentActor::from_claims(claims)?,
    })
}

/// GET /tournaments/{tournament_id}/prize-ranks
/// Protected — requires valid Bearer token.
/// Returns a paginated list of prize ranks for a specific tournament.
/// RBAC: superadmin (full access), admin (assigned tournaments only), viewer (none)
pub async fn list_prize_ranks(
    State(prize_rank_service): State<Arc<PrizeRankService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<PrizeRankQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PrizeRankDto>>>, AppError> {
    let ctx = PrizeRankListContext {
        page: params.page,
        page_size: params.page_size,
        tournament_id,
        include_deleted: params.include_deleted,
        actor: TournamentActor::from_claims(&claims)?,
    };

    let (prize_ranks, total) = prize_rank_service.list(ctx).await?;

    let response = ListResponse::new(
        prize_ranks,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Prize ranks fetched successfully",
        response,
    )))
}

/// GET /tournaments/{tournament_id}/prize-ranks/{id}
/// Protected — requires valid Bearer token.
/// Returns a single prize rank by ID.
/// RBAC: superadmin (full access), admin (assigned tournaments only), viewer (none)
pub async fn get_prize_rank(
    State(prize_rank_service): State<Arc<PrizeRankService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<PrizeRankDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;
    let prize_rank = prize_rank_service.get_by_id(id, context).await?;

    Ok(Json(SuccessResponse::new(
        "Prize rank fetched successfully",
        prize_rank,
    )))
}

/// POST /tournaments/{tournament_id}/prize-ranks
/// Protected — requires valid Bearer token.
/// Creates a new prize rank.
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn create_prize_rank(
    State(prize_rank_service): State<Arc<PrizeRankService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<PrizeRankCreateDto>,
) -> Result<Json<SuccessResponse<PrizeRankDto>>, AppError> {
    let context = operation_context(tournament_id, &claims)?;
    let prize_rank = prize_rank_service.create(dto, context).await?;

    Ok(Json(SuccessResponse::new(
        "Prize rank created successfully",
        prize_rank,
    )))
}

/// PUT /tournaments/{tournament_id}/prize-ranks/{id}
/// Protected — requires valid Bearer token.
/// Updates a prize rank.
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn update_prize_rank(
    State(prize_rank_service): State<Arc<PrizeRankService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    JsonExtractor(dto): JsonExtractor<PrizeRankUpdateDto>,
) -> Result<Json<SuccessResponse<PrizeRankDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;
    let prize_rank = prize_rank_service.update(id, dto, context).await?;

    Ok(Json(SuccessResponse::new(
        "Prize rank updated successfully",
        prize_rank,
    )))
}

/// DELETE /tournaments/{tournament_id}/prize-ranks/{id}
/// Protected — requires valid Bearer token.
/// Soft deletes a prize rank.
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn delete_prize_rank(
    State(prize_rank_service): State<Arc<PrizeRankService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;
    prize_rank_service.delete(id, context).await?;

    Ok(Json(SuccessResponse::new(
        "Prize rank deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{tournament_id}/prize-ranks/{id}/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted prize rank.
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn restore_prize_rank(
    State(prize_rank_service): State<Arc<PrizeRankService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<PrizeRankDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;
    let prize_rank = prize_rank_service.restore(id, context).await?;

    Ok(Json(SuccessResponse::new(
        "Prize rank restored successfully",
        prize_rank,
    )))
}

/// POST /tournaments/{tournament_id}/prize-ranks/{id}/mark-paid
/// Protected — requires valid Bearer token.
/// Freezes the calculated prize money and writes the payout ledger rows (ADR-0014).
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn mark_prize_rank_paid(
    State(prize_rank_service): State<Arc<PrizeRankService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    JsonExtractor(dto): JsonExtractor<PrizeRankMarkPaidDto>,
) -> Result<Json<SuccessResponse<PrizeRankDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;
    let prize_rank = prize_rank_service.mark_paid(id, dto, context).await?;
    Ok(Json(SuccessResponse::new(
        "Prize rank marked as paid successfully",
        prize_rank,
    )))
}

/// POST /tournaments/{tournament_id}/prize-ranks/{id}/void-payout
/// Protected — requires valid Bearer token.
/// Soft-deletes the payout ledger rows and unlocks the prize rank (ADR-0014).
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn void_prize_rank_payout(
    State(prize_rank_service): State<Arc<PrizeRankService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<PrizeRankDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let context = operation_context(tournament_id, &claims)?;
    let prize_rank = prize_rank_service.void_payout(id, context).await?;
    Ok(Json(SuccessResponse::new(
        "Prize rank payout voided successfully",
        prize_rank,
    )))
}
