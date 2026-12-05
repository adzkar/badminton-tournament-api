use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::player_dto::{CreatePlayerDto, PlayerDto, PlayerQueryParams, UpdatePlayerDto};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::player_service::{PlayerListContext, PlayerOperationContext, PlayerService};

/// GET /tournaments/{tournament_id}/players
/// Protected — requires a Bearer token with admin or superadmin access to the tournament.
/// The minimized unauthenticated viewer variant is GET /public/tournaments/{tournament_id}/players.
/// Returns a paginated list of players for a specific tournament.
/// Contextual filtering: superadmin see all players, admins only see players from their assigned tournaments.
pub async fn list_players(
    State(player_service): State<Arc<PlayerService>>,
    claims: Option<Extension<Claims>>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<PlayerQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PlayerDto>>>, AppError> {
    // Extract user_id and is_superadmin from authenticated claims when present.
    let (user_id, is_superadmin) = match claims {
        Some(Extension(c)) => {
            let uid = uuid::Uuid::parse_str(&c.sub)
                .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
            let is_admin = c.roles.iter().any(|r| r == "superadmin");
            (Some(uid), is_admin)
        }
        None => (None, false),
    };

    let ctx = PlayerListContext {
        page: params.page,
        page_size: params.page_size,
        search: params.search.clone(),
        include_deleted: params.include_deleted,
        community_id: params.community_id,
        tournament_id: Some(tournament_id),
        user_id,
        is_superadmin,
    };

    let players = player_service.list(ctx.clone()).await?;
    let total = player_service.count(ctx).await?;

    let response = ListResponse::new(
        players,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Players retrieved successfully",
        response,
    )))
}

/// GET /tournaments/{tournament_id}/players/{id}
/// Protected — requires a Bearer token with admin or superadmin access to the tournament.
/// Returns a single player by ID.
pub async fn get_player(
    State(player_service): State<Arc<PlayerService>>,
    claims: Option<Extension<Claims>>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<PlayerDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id and is_superadmin from authenticated claims when present.
    let (user_id, is_superadmin) = match claims {
        Some(Extension(c)) => {
            let uid = uuid::Uuid::parse_str(&c.sub)
                .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
            let is_admin = c.roles.iter().any(|r| r == "superadmin");
            (Some(uid), is_admin)
        }
        None => (None, false),
    };

    let context = PlayerOperationContext {
        tournament_id,
        user_id,
        is_superadmin,
    };

    let player = player_service.find_by_id(id, context).await?;

    Ok(Json(SuccessResponse::new(
        "Player retrieved successfully",
        player,
    )))
}

/// POST /tournaments/{tournament_id}/players
/// Protected — requires valid Bearer token.
/// Creates a new player.
pub async fn create_player(
    State(player_service): State<Arc<PlayerService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<CreatePlayerDto>,
) -> Result<Json<SuccessResponse<PlayerDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = PlayerOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let player = player_service.create(context, dto).await?;

    Ok(Json(SuccessResponse::new(
        "Player created successfully",
        player,
    )))
}

/// PUT /tournaments/{tournament_id}/players/{id}
/// Protected — requires valid Bearer token.
/// Updates a player.
pub async fn update_player(
    State(player_service): State<Arc<PlayerService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, Uuid)>,
    JsonExtractor(dto): JsonExtractor<UpdatePlayerDto>,
) -> Result<Json<SuccessResponse<PlayerDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = PlayerOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let player = player_service.update(id, context, dto).await?;

    Ok(Json(SuccessResponse::new(
        "Player updated successfully",
        player,
    )))
}

/// DELETE /tournaments/{tournament_id}/players/{id}
/// Protected — requires valid Bearer token.
/// Soft deletes a player.
pub async fn delete_player(
    State(player_service): State<Arc<PlayerService>>,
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

    let context = PlayerOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    player_service.delete(id, context).await?;
    Ok(Json(SuccessResponse::new(
        "Player deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{tournament_id}/players/{id}/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted player.
pub async fn restore_player(
    State(player_service): State<Arc<PlayerService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<PlayerDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = PlayerOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let player = player_service.restore(id, context).await?;

    Ok(Json(SuccessResponse::new(
        "Player restored successfully",
        player,
    )))
}
