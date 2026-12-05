use axum::{
    extract::{Extension, Path, Query, State},
    Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::player_registration_dto::{
    RegisterPlayerDto, RegistrationDto, RegistrationStatusDto, RegistrationSummaryDto,
    TournamentPlayerDetailDto, TournamentPlayerDto, TournamentPlayersQueryParams,
};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::player_repository::{PlayerListParams, PlayerRepository};
use crate::domain::repositories::tournament_repository::TournamentRepository;
use crate::error::{AppError, OptionalJsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::player_registration_service::PlayerRegistrationService;

#[derive(Clone)]
pub struct PlayerRegistrationState {
    pub registration_service: Arc<PlayerRegistrationService>,
    pub player_repo: Arc<dyn PlayerRepository>,
    pub community_repo: Arc<dyn CommunityRepository>,
    pub tournament_repo: Arc<dyn TournamentRepository>,
}

/// GET /tournaments/{tournament_id}/player-registrations
/// Protected — requires valid Bearer token (superadmin, admin contextual).
/// Returns all players in the tournament with their registration status.
pub async fn list_tournament_players(
    State(state): State<PlayerRegistrationState>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<TournamentPlayersQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<TournamentPlayerDto>>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // RBAC check: non-superadmin must have tournament access
    if !is_superadmin {
        let has_access = state
            .player_repo
            .check_tournament_access(user_id, tournament_id)
            .await?;
        if !has_access {
            return Err(AppError::Forbidden);
        }
    }

    // Verify tournament exists
    let _tournament = state.tournament_repo.find_by_id(tournament_id).await?;

    // Get all players for the tournament
    let players = state
        .player_repo
        .list(PlayerListParams {
            page: params.page,
            page_size: params.page_size,
            search: params.search.clone(),
            include_deleted: params.include_deleted,
            tournament_id: Some(tournament_id),
            community_id: None,
        })
        .await?;

    // Get total count for pagination
    let total = state
        .player_repo
        .count(
            params.search.as_deref(),
            None,
            Some(tournament_id),
            params.include_deleted,
        )
        .await?;

    // Get registration status for each player
    let mut players_with_registration = Vec::new();
    for player in players {
        let registration = state
            .registration_service
            .find_by_tournament_and_player(tournament_id, player.id)
            .await?;

        let community = if let Ok(c) = state.community_repo.find_by_id(player.community_id).await {
            Some(c.name)
        } else {
            None
        };

        let registration_status = if let Some(reg) = registration {
            RegistrationStatusDto {
                registered: true,
                registered_at: Some(reg.registered_at),
            }
        } else {
            RegistrationStatusDto {
                registered: false,
                registered_at: None,
            }
        };

        players_with_registration.push(TournamentPlayerDto {
            id: player.id,
            name: player.name,
            community,
            registration: registration_status,
        });
    }

    let response = ListResponse::new(
        players_with_registration,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );

    Ok(Json(SuccessResponse::new(
        "Players retrieved successfully",
        response,
    )))
}

/// GET /tournaments/{tournament_id}/player-registrations/{player_id}
/// Protected staff detail path for player registration status.
pub async fn get_tournament_player(
    State(state): State<PlayerRegistrationState>,
    Extension(claims): Extension<Claims>,
    Path(params): Path<(Uuid, Uuid)>,
) -> Result<Json<SuccessResponse<TournamentPlayerDetailDto>>, AppError> {
    let (tournament_id, player_id) = params;
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    if !is_superadmin {
        let has_access = state
            .player_repo
            .check_tournament_access(user_id, tournament_id)
            .await?;
        if !has_access {
            return Err(AppError::Forbidden);
        }
    }

    // Verify tournament exists
    let tournament = state.tournament_repo.find_by_id(tournament_id).await?;

    // Verify player exists and belongs to tournament
    let player = state.player_repo.find_by_id(player_id).await?;

    if player.tournament_id != tournament_id {
        return Err(AppError::PlayerNotFound(player_id));
    }

    // Get registration status
    let registration = state
        .registration_service
        .find_by_tournament_and_player(tournament_id, player_id)
        .await?;

    let community = if let Ok(c) = state.community_repo.find_by_id(player.community_id).await {
        Some(c.name)
    } else {
        None
    };

    let registration_status = if let Some(reg) = registration {
        RegistrationStatusDto {
            registered: true,
            registered_at: Some(reg.registered_at),
        }
    } else {
        RegistrationStatusDto {
            registered: false,
            registered_at: None,
        }
    };

    Ok(Json(SuccessResponse::new(
        "Player retrieved successfully",
        TournamentPlayerDetailDto {
            id: player.id,
            name: player.name,
            community,
            tournament: crate::api::dto::player_registration_dto::TournamentInfoDto {
                id: tournament.id,
                name: tournament.name,
            },
            registration: registration_status,
        },
    )))
}

/// POST /tournaments/{tournament_id}/player-registrations/{player_id}/register
/// Protected staff registration path. Attribution is granted only after tournament access is verified.
pub async fn register_player(
    State(state): State<PlayerRegistrationState>,
    Extension(claims): Extension<Claims>,
    Path(params): Path<(Uuid, Uuid)>,
    OptionalJsonExtractor(dto): OptionalJsonExtractor<RegisterPlayerDto>,
) -> Result<Json<SuccessResponse<RegistrationDto>>, AppError> {
    let (tournament_id, player_id) = params;
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");
    let is_admin = claims.roles.iter().any(|r| r == "admin");

    let registration = state
        .registration_service
        .register_staff(
            tournament_id,
            player_id,
            Some(user_id),
            is_superadmin,
            is_admin,
            dto.device_info,
        )
        .await?;

    Ok(Json(SuccessResponse::new(
        "Player registered successfully",
        RegistrationDto {
            player_id: registration.player_id,
            tournament_id: registration.tournament_id,
            registered_at: registration.registered_at,
            registered_by: registration.registered_by.as_str().to_string(),
            device_info: registration.device_info,
        },
    )))
}

/// DELETE /tournaments/{tournament_id}/player-registrations/{player_id}/register
/// Protected — requires valid Bearer token (superadmin, admin contextual).
/// Admin undoes a registration (hard delete).
pub async fn delete_registration(
    State(state): State<PlayerRegistrationState>,
    Extension(claims): Extension<Claims>,
    Path(params): Path<(Uuid, Uuid)>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let (tournament_id, player_id) = params;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    state
        .registration_service
        .delete_for_tournament_player(tournament_id, player_id, Some(user_id), is_superadmin)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Registration deleted successfully",
        serde_json::json!({}),
    )))
}

/// GET /tournaments/{tournament_id}/player-registrations/summary
/// Protected — requires valid Bearer token (superadmin, admin contextual).
/// Returns registration summary stats for the tournament.
pub async fn get_registration_summary(
    State(state): State<PlayerRegistrationState>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
) -> Result<Json<SuccessResponse<RegistrationSummaryDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // RBAC check: non-superadmin must have tournament access
    if !is_superadmin {
        let has_access = state
            .player_repo
            .check_tournament_access(user_id, tournament_id)
            .await?;
        if !has_access {
            return Err(AppError::Forbidden);
        }
    }

    let summary = state
        .registration_service
        .get_summary(tournament_id)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Registration summary retrieved successfully",
        RegistrationSummaryDto {
            total_players: summary.total_players,
            registered: summary.registered,
            unregistered: summary.unregistered,
            registration_rate: summary.registration_rate,
        },
    )))
}
