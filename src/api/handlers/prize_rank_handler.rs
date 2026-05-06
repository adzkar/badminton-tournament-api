use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::prize_rank_dto::{
    PrizeRankCreateDto, PrizeRankDto, PrizeRankQueryParams, PrizeRankUpdateDto,
};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::prize_rank_service::{
    PrizeRankListContext, PrizeRankOperationContext, PrizeRankService,
};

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
    // Extract user_id from claims (for potential future use)
    let _user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin (for potential future use)
    let _is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // Check if user is viewer
    let is_viewer = claims.roles.iter().any(|r| r == "viewer");

    let ctx = PrizeRankListContext {
        page: params.page,
        page_size: params.page_size,
        tournament_id,
        include_deleted: params.include_deleted,
        is_viewer,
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

/// GET /tournaments/{tournament_id}/prize-ranks/:id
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

    // Check if user is viewer
    let is_viewer = claims.roles.iter().any(|r| r == "viewer");

    let prize_rank = prize_rank_service
        .get_by_id(id, tournament_id, is_viewer)
        .await?;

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
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = PrizeRankOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let prize_rank = prize_rank_service.create(dto, context).await?;

    Ok(Json(SuccessResponse::new(
        "Prize rank created successfully",
        prize_rank,
    )))
}

/// PUT /tournaments/{tournament_id}/prize-ranks/:id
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

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = PrizeRankOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let prize_rank = prize_rank_service.update(id, dto, context).await?;

    Ok(Json(SuccessResponse::new(
        "Prize rank updated successfully",
        prize_rank,
    )))
}

/// DELETE /tournaments/{tournament_id}/prize-ranks/:id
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

    // Check if user is viewer
    let is_viewer = claims.roles.iter().any(|r| r == "viewer");

    prize_rank_service
        .delete(id, tournament_id, is_viewer)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Prize rank deleted successfully",
        serde_json::json!({}),
    )))
}
