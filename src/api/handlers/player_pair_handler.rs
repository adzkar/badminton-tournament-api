use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::player_pair_dto::{
    CreatePlayerPairDto, PlayerPairDetailDto, PlayerPairListDto, PlayerPairListQueryParams,
    UpdatePlayerPairDto,
};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::domain::models::player_pair::PlayerPair;
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::player_pair_service::PlayerPairService;

fn to_list_dto(player_pair: PlayerPair) -> PlayerPairListDto {
    PlayerPairListDto {
        id: player_pair.id,
        tournament_id: player_pair.tournament_id,
        player1_id: player_pair.player1_id,
        player2_id: player_pair.player2_id,
        status: player_pair.status,
        notes: player_pair.notes,
        created_at: player_pair.created_at,
        updated_at: player_pair.updated_at,
        deleted_at: player_pair.deleted_at,
    }
}

fn to_detail_dto(player_pair: PlayerPair) -> PlayerPairDetailDto {
    PlayerPairDetailDto {
        id: player_pair.id,
        tournament_id: player_pair.tournament_id,
        player1_id: player_pair.player1_id,
        player2_id: player_pair.player2_id,
        status: player_pair.status,
        notes: player_pair.notes,
        created_at: player_pair.created_at,
        updated_at: player_pair.updated_at,
        deleted_at: player_pair.deleted_at,
    }
}

/// GET /player_pairs
/// Protected — requires valid Bearer token.
/// Returns a paginated list of player pairs.
/// Contextual filtering: superadmins see all player pairs, admins only see player pairs from their assigned tournaments.
pub async fn list_player_pairs(
    State(player_pair_service): State<Arc<PlayerPairService>>,
    Extension(claims): Extension<Claims>,
    Query(params): Query<PlayerPairListQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PlayerPairListDto>>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let player_pairs = player_pair_service
        .list(
            params.page,
            params.page_size,
            params.search.clone(),
            params.include_deleted,
            params.tournament_id,
            Some(user_id),
            is_superadmin,
        )
        .await?;
    let total = player_pair_service
        .count(
            params.search,
            params.tournament_id,
            Some(user_id),
            is_superadmin,
        )
        .await?;

    let player_pair_dtos: Vec<PlayerPairListDto> =
        player_pairs.into_iter().map(to_list_dto).collect();

    let response = ListResponse::new(
        player_pair_dtos,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Player pairs retrieved successfully",
        response,
    )))
}

/// GET /player_pairs/:id
/// Protected — requires valid Bearer token.
/// Returns a single player pair by ID.
pub async fn get_player_pair(
    State(player_pair_service): State<Arc<PlayerPairService>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<SuccessResponse<PlayerPairDetailDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let player_pair = player_pair_service.find_by_id(id).await?;

    Ok(Json(SuccessResponse::new(
        "Player pair retrieved successfully",
        to_detail_dto(player_pair),
    )))
}

/// POST /player_pairs
/// Protected — requires valid Bearer token.
/// Creates a new player pair.
pub async fn create_player_pair(
    State(player_pair_service): State<Arc<PlayerPairService>>,
    Extension(_claims): Extension<Claims>,
    JsonExtractor(dto): JsonExtractor<CreatePlayerPairDto>,
) -> Result<Json<SuccessResponse<PlayerPairDetailDto>>, AppError> {
    let player_pair = player_pair_service
        .create(
            dto.tournament_id,
            dto.player1_id,
            dto.player2_id,
            dto.status,
            dto.notes,
        )
        .await?;

    Ok(Json(SuccessResponse::new(
        "Player pair created successfully",
        to_detail_dto(player_pair),
    )))
}

/// PUT /player_pairs/:id
/// Protected — requires valid Bearer token.
/// Updates a player pair.
pub async fn update_player_pair(
    State(player_pair_service): State<Arc<PlayerPairService>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<UpdatePlayerPairDto>,
) -> Result<Json<SuccessResponse<PlayerPairDetailDto>>, AppError> {
    let player_pair = player_pair_service
        .update(id, dto.player1_id, dto.player2_id, dto.status, dto.notes)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Player pair updated successfully",
        to_detail_dto(player_pair),
    )))
}

/// DELETE /player_pairs/:id
/// Protected — requires valid Bearer token.
/// RBAC: Only superadmin or admin with tournament access can delete.
/// Soft deletes a player pair.
pub async fn delete_player_pair(
    State(player_pair_service): State<Arc<PlayerPairService>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id and check if superadmin
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    player_pair_service
        .delete(id, Some(user_id), is_superadmin)
        .await?;
    Ok(Json(SuccessResponse::new(
        "Player pair deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /player_pairs/:id/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted player pair.
pub async fn restore_player_pair(
    State(player_pair_service): State<Arc<PlayerPairService>>,
    Extension(_claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<SuccessResponse<PlayerPairDetailDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;
    let player_pair = player_pair_service.restore(id).await?;

    Ok(Json(SuccessResponse::new(
        "Player pair restored successfully",
        to_detail_dto(player_pair),
    )))
}
