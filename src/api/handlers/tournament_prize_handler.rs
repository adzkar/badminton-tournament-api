use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::response_dto::SuccessResponse;
use crate::api::dto::tournament_prize_dto::{
    TournamentPrizeCreateDto, TournamentPrizeDto, TournamentPrizeQueryParams,
    TournamentPrizeUpdateDto,
};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::tournament_access_policy::TournamentActor;
use crate::services::tournament_prize_service::{
    TournamentPrizeOperationContext, TournamentPrizeService,
};

fn operation_context(
    tournament_id: Uuid,
    claims: &Claims,
) -> Result<TournamentPrizeOperationContext, AppError> {
    Ok(TournamentPrizeOperationContext {
        tournament_id,
        actor: TournamentActor::from_claims(claims)?,
    })
}

fn parse_id(id: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(id).map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))
}

/// GET /tournaments/{tournament_id}/prize-configs
/// Protected — requires valid Bearer token.
/// Returns the tournament's prize configuration ordered by rank (not paginated).
/// RBAC: superadmin (full access), admin (assigned tournaments only), viewer (none)
pub async fn list_prize_configs(
    State(service): State<Arc<TournamentPrizeService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<TournamentPrizeQueryParams>,
) -> Result<Json<SuccessResponse<Vec<TournamentPrizeDto>>>, AppError> {
    let context = operation_context(tournament_id, &claims)?;
    let configs = service.list(context, params.include_deleted).await?;
    Ok(Json(SuccessResponse::new(
        "Prize configurations fetched successfully",
        configs,
    )))
}

/// GET /tournaments/{tournament_id}/prize-configs/{id}
/// RBAC: superadmin (full access), admin (assigned tournaments only), viewer (none)
pub async fn get_prize_config(
    State(service): State<Arc<TournamentPrizeService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<TournamentPrizeDto>>, AppError> {
    let id = parse_id(&id)?;
    let context = operation_context(tournament_id, &claims)?;
    let config = service.get_by_id(id, context).await?;
    Ok(Json(SuccessResponse::new(
        "Prize configuration fetched successfully",
        config,
    )))
}

/// POST /tournaments/{tournament_id}/prize-configs
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn create_prize_config(
    State(service): State<Arc<TournamentPrizeService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<TournamentPrizeCreateDto>,
) -> Result<Json<SuccessResponse<TournamentPrizeDto>>, AppError> {
    let context = operation_context(tournament_id, &claims)?;
    let config = service.create(dto, context).await?;
    Ok(Json(SuccessResponse::new(
        "Prize configuration created successfully",
        config,
    )))
}

/// PUT /tournaments/{tournament_id}/prize-configs/{id}
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn update_prize_config(
    State(service): State<Arc<TournamentPrizeService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    JsonExtractor(dto): JsonExtractor<TournamentPrizeUpdateDto>,
) -> Result<Json<SuccessResponse<TournamentPrizeDto>>, AppError> {
    let id = parse_id(&id)?;
    let context = operation_context(tournament_id, &claims)?;
    let config = service.update(id, dto, context).await?;
    Ok(Json(SuccessResponse::new(
        "Prize configuration updated successfully",
        config,
    )))
}

/// DELETE /tournaments/{tournament_id}/prize-configs/{id}
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn delete_prize_config(
    State(service): State<Arc<TournamentPrizeService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let id = parse_id(&id)?;
    let context = operation_context(tournament_id, &claims)?;
    service.delete(id, context).await?;
    Ok(Json(SuccessResponse::new(
        "Prize configuration deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{tournament_id}/prize-configs/{id}/restore
/// RBAC: superadmin (full access), admin (assigned tournaments only)
pub async fn restore_prize_config(
    State(service): State<Arc<TournamentPrizeService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<TournamentPrizeDto>>, AppError> {
    let id = parse_id(&id)?;
    let context = operation_context(tournament_id, &claims)?;
    let config = service.restore(id, context).await?;
    Ok(Json(SuccessResponse::new(
        "Prize configuration restored successfully",
        config,
    )))
}
