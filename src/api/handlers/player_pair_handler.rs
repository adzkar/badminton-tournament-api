use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::community_dto::CommunitySummaryDto;
use crate::api::dto::player_pair_dto::{
    CreatePlayerPairDto, PlayerPairDto, PlayerPairQueryParams, PlayerSummaryDto,
    UpdatePlayerPairDto,
};
use crate::api::dto::player_registration_dto::RegistrationStatusDto;
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::domain::models::player_pair::PlayerPairWithPlayers;
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::player_pair_service::{
    CountPlayerPairsContext, CreatePlayerPairContext, ListPlayerPairsContext, PlayerPairService,
    RestorePlayerPairParams, UpdatePlayerPairContext,
};

#[derive(Clone)]
pub struct PlayerPairState {
    pub player_pair_service: Arc<PlayerPairService>,
}

fn to_dto(player_pair: PlayerPairWithPlayers) -> PlayerPairDto {
    PlayerPairDto {
        id: player_pair.id,
        tournament_id: player_pair.tournament_id,
        player1: PlayerSummaryDto {
            id: player_pair.player1_id.to_string(),
            name: player_pair.player1_name,
            registration: RegistrationStatusDto {
                registered: player_pair.player1_registration.registered,
                registered_at: player_pair.player1_registration.registered_at,
            },
            community: CommunitySummaryDto {
                id: player_pair.player1_community_id,
                name: player_pair.player1_community_name,
            },
        },
        player2: PlayerSummaryDto {
            id: player_pair.player2_id.to_string(),
            name: player_pair.player2_name,
            registration: RegistrationStatusDto {
                registered: player_pair.player2_registration.registered,
                registered_at: player_pair.player2_registration.registered_at,
            },
            community: CommunitySummaryDto {
                id: player_pair.player2_community_id,
                name: player_pair.player2_community_name,
            },
        },
        status: player_pair.status,
        notes: player_pair.notes,
        created_at: player_pair.created_at,
        updated_at: player_pair.updated_at,
        deleted_at: player_pair.deleted_at,
    }
}

/// GET /tournaments/{tournament_id}/player_pairs
/// Public — no authentication required.
/// Returns a paginated list of player pairs for a specific tournament.
pub async fn list_player_pairs(
    State(state): State<PlayerPairState>,
    claims: Option<Extension<Claims>>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<PlayerPairQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PlayerPairDto>>>, AppError> {
    // Extract user_id and is_superadmin from claims if available (public access = no auth context)
    let (user_id, is_superadmin) = match claims {
        Some(Extension(c)) => {
            let uid = uuid::Uuid::parse_str(&c.sub)
                .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
            let superadmin = c.roles.iter().any(|r| r == "superadmin");
            (Some(uid), superadmin)
        }
        None => (None, false),
    };

    let player_pairs = state
        .player_pair_service
        .list_with_players(ListPlayerPairsContext {
            page: params.page,
            page_size: params.page_size,
            search: params.search.clone(),
            include_deleted: params.include_deleted,
            tournament_id: Some(tournament_id),
            user_id,
            is_superadmin,
            community_id: params.community_id,
        })
        .await?;
    let total = state
        .player_pair_service
        .count(CountPlayerPairsContext {
            search: params.search,
            tournament_id: Some(tournament_id),
            user_id,
            is_superadmin,
            community_id: params.community_id,
        })
        .await?;

    let player_pair_dtos: Vec<PlayerPairDto> = player_pairs.into_iter().map(to_dto).collect();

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

/// GET /tournaments/{tournament_id}/player_pairs/:id
/// Public — no authentication required.
/// Returns a single player pair by ID.
pub async fn get_player_pair(
    State(state): State<PlayerPairState>,
    claims: Option<Extension<Claims>>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<PlayerPairDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id and is_superadmin from claims if available (public access = no auth context)
    let (user_id, is_superadmin) = match claims {
        Some(Extension(c)) => {
            let uid = uuid::Uuid::parse_str(&c.sub)
                .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
            let superadmin = c.roles.iter().any(|r| r == "superadmin");
            (Some(uid), superadmin)
        }
        None => (None, false),
    };

    let player_pair = state
        .player_pair_service
        .find_by_id_with_players(id, user_id, is_superadmin)
        .await?;

    // Validate that the tournament_id from URL matches the player pair's tournament_id
    if player_pair.tournament_id != tournament_id {
        return Err(AppError::BadRequest(
            "Player pair does not belong to the specified tournament".to_string(),
        ));
    }

    Ok(Json(SuccessResponse::new(
        "Player pair retrieved successfully",
        to_dto(player_pair),
    )))
}

/// POST /tournaments/{tournament_id}/player_pairs
/// Protected — requires valid Bearer token.
/// Creates a new player pair.
pub async fn create_player_pair(
    State(state): State<PlayerPairState>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<CreatePlayerPairDto>,
) -> Result<Json<SuccessResponse<PlayerPairDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let player_pair_with_players = state
        .player_pair_service
        .create(CreatePlayerPairContext {
            tournament_id,
            player1_id: dto.player1_id,
            player2_id: dto.player2_id,
            status: dto.status,
            notes: dto.notes,
            user_id: Some(user_id),
            is_superadmin,
        })
        .await?;

    Ok(Json(SuccessResponse::new(
        "Player pair created successfully",
        to_dto(player_pair_with_players),
    )))
}

/// PUT /tournaments/{tournament_id}/player_pairs/:id
/// Protected — requires valid Bearer token.
/// Updates a player pair.
pub async fn update_player_pair(
    State(state): State<PlayerPairState>,
    Extension(claims): Extension<Claims>,
    Path((_tournament_id, id)): Path<(Uuid, Uuid)>,
    JsonExtractor(dto): JsonExtractor<UpdatePlayerPairDto>,
) -> Result<Json<SuccessResponse<PlayerPairDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let player_pair_with_players = state
        .player_pair_service
        .update(UpdatePlayerPairContext {
            id,
            player1_id: dto.player1_id,
            player2_id: dto.player2_id,
            status: dto.status,
            notes: dto.notes,
            user_id: Some(user_id),
            is_superadmin,
        })
        .await?;

    Ok(Json(SuccessResponse::new(
        "Player pair updated successfully",
        to_dto(player_pair_with_players),
    )))
}

/// DELETE /tournaments/{tournament_id}/player_pairs/:id
/// Protected — requires valid Bearer token.
/// RBAC: Only superadmin or admin with tournament access can delete.
/// Soft deletes a player pair.
pub async fn delete_player_pair(
    State(state): State<PlayerPairState>,
    Extension(claims): Extension<Claims>,
    Path((_tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id and check if superadmin
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    state
        .player_pair_service
        .delete(id, Some(user_id), is_superadmin)
        .await?;
    Ok(Json(SuccessResponse::new(
        "Player pair deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{tournament_id}/player_pairs/:id/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted player pair.
pub async fn restore_player_pair(
    State(state): State<PlayerPairState>,
    Extension(claims): Extension<Claims>,
    Path((_tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<PlayerPairDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let player_pair_with_players = state
        .player_pair_service
        .restore(RestorePlayerPairParams {
            id,
            user_id: Some(user_id),
            is_superadmin,
        })
        .await?;

    Ok(Json(SuccessResponse::new(
        "Player pair restored successfully",
        to_dto(player_pair_with_players),
    )))
}
