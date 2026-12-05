use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::api::dto::tournament_dto::{
    CreateTournamentDto, TournamentDto, TournamentQueryParams, UpdateTournamentDto,
};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::tournament_access_policy::TournamentActor;
use crate::services::tournament_service::{TournamentListContext, TournamentService};

/// GET /tournaments
/// Protected — requires valid Bearer token.
/// Returns a paginated list of tournaments.
/// Contextual filtering: superadmins see all tournaments, admins only see their assigned tournaments.
pub async fn list_tournaments(
    State(tournament_service): State<Arc<TournamentService>>,
    Extension(claims): Extension<Claims>,
    Query(params): Query<TournamentQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<TournamentDto>>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = TournamentListContext {
        page: params.page,
        page_size: params.page_size,
        search: params.search.clone(),
        include_deleted: params.include_deleted,
        user_id: Some(user_id),
        is_superadmin,
    };

    let tournaments = tournament_service.list(context).await?;
    let total = tournament_service
        .count(
            params.search,
            Some(user_id),
            is_superadmin,
            params.include_deleted,
        )
        .await?;

    let response = ListResponse::new(
        tournaments,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Tournaments retrieved successfully",
        response,
    )))
}

/// GET /tournaments/{id}
/// Protected — requires admin or superadmin access.
/// Returns a single tournament by ID.
pub async fn get_tournament(
    State(tournament_service): State<Arc<TournamentService>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<SuccessResponse<TournamentDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let actor = TournamentActor::from_claims(&claims)?;
    let tournament = tournament_service.find_by_id(id, actor).await?;

    Ok(Json(SuccessResponse::new(
        "Tournament retrieved successfully",
        tournament,
    )))
}

/// POST /tournaments
/// Protected — requires valid Bearer token.
/// Creates a new tournament.
pub async fn create_tournament(
    State(tournament_service): State<Arc<TournamentService>>,
    Extension(claims): Extension<Claims>,
    JsonExtractor(dto): JsonExtractor<CreateTournamentDto>,
) -> Result<Json<SuccessResponse<TournamentDto>>, AppError> {
    // Extract user_id from JWT
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    let tournament = tournament_service.create(dto, user_id).await?;

    Ok(Json(SuccessResponse::new(
        "Tournament created successfully",
        tournament,
    )))
}

/// PUT /tournaments/{id}
/// Protected — requires valid Bearer token.
/// Updates a tournament.
pub async fn update_tournament(
    State(tournament_service): State<Arc<TournamentService>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<UpdateTournamentDto>,
) -> Result<Json<SuccessResponse<TournamentDto>>, AppError> {
    let tournament = tournament_service.update(id, dto).await?;

    Ok(Json(SuccessResponse::new(
        "Tournament updated successfully",
        tournament,
    )))
}

/// DELETE /tournaments/{id}
/// Protected — requires valid Bearer token.
/// Soft deletes a tournament.
pub async fn delete_tournament(
    State(tournament_service): State<Arc<TournamentService>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    tournament_service.delete(id).await?;
    Ok(Json(SuccessResponse::new(
        "Tournament deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{id}/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted tournament.
pub async fn restore_tournament(
    State(tournament_service): State<Arc<TournamentService>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<SuccessResponse<TournamentDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)?;
    let is_superadmin = claims.roles.iter().any(|role| role == "superadmin");
    let tournament = tournament_service
        .restore(id, Some(user_id), is_superadmin)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Tournament restored successfully",
        tournament,
    )))
}
