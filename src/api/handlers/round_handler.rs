use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::api::dto::round_dto::{
    CreateRoundDto, PhaseDto, RoundDto, RoundQueryParams, UpdateRoundDto,
};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::round_service::{RoundListWithPhaseParams, RoundService};

/// GET /phases/{phase_id}/rounds
/// Protected — requires valid Bearer token.
/// Returns a paginated list of rounds for a specific phase.
/// Contextual filtering: superadmins see all rounds, admins only see rounds from their assigned tournaments.
pub async fn list_rounds(
    State(round_service): State<Arc<RoundService>>,
    Extension(claims): Extension<Claims>,
    Path(phase_id): Path<Uuid>,
    Query(params): Query<RoundQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<RoundDto>>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let search = params.search.clone();
    let list_params = RoundListWithPhaseParams {
        page: params.page,
        page_size: params.page_size,
        phase_id,
        include_deleted: params.include_deleted,
        search: search.clone(),
        user_id: Some(user_id),
        is_superadmin,
    };
    let rounds = round_service.list_with_phase(list_params).await?;
    let total = round_service
        .count(
            phase_id,
            params.include_deleted,
            search,
            Some(user_id),
            is_superadmin,
        )
        .await?;

    // Convert to DTOs
    let round_dtos: Vec<RoundDto> = rounds
        .into_iter()
        .map(|r| RoundDto {
            id: r.id,
            phase: PhaseDto {
                id: r.phase_id,
                name: r.phase_name,
            },
            name: r.name,
            sequence: r.sequence,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
        })
        .collect();

    let response = ListResponse::new(
        round_dtos,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Rounds retrieved successfully",
        response,
    )))
}

/// GET /phases/{phase_id}/rounds/{id}
/// Protected — requires valid Bearer token.
/// Returns a single round by ID.
pub async fn get_round(
    State(round_service): State<Arc<RoundService>>,
    Extension(claims): Extension<Claims>,
    Path((phase_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<RoundDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let round = round_service
        .find_by_id_with_phase(id, phase_id, Some(user_id), is_superadmin)
        .await?;

    // Convert to DTO
    let round_dto = RoundDto {
        id: round.id,
        phase: PhaseDto {
            id: round.phase_id,
            name: round.phase_name,
        },
        name: round.name,
        sequence: round.sequence,
        created_at: round.created_at,
        updated_at: round.updated_at,
        deleted_at: round.deleted_at,
    };

    Ok(Json(SuccessResponse::new(
        "Round retrieved successfully",
        round_dto,
    )))
}

/// POST /phases/{phase_id}/rounds
/// Protected — requires valid Bearer token.
/// Creates a new round.
pub async fn create_round(
    State(round_service): State<Arc<RoundService>>,
    Extension(claims): Extension<Claims>,
    Path(phase_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<CreateRoundDto>,
) -> Result<Json<SuccessResponse<RoundDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let round = round_service
        .create(
            phase_id,
            dto.name,
            dto.sequence,
            Some(user_id),
            is_superadmin,
        )
        .await?;

    // Get round with phase information for response
    let round_with_phase = round_service
        .find_by_id_with_phase(round.id, phase_id, Some(user_id), is_superadmin)
        .await?;

    // Convert to DTO
    let round_dto = RoundDto {
        id: round_with_phase.id,
        phase: PhaseDto {
            id: round_with_phase.phase_id,
            name: round_with_phase.phase_name,
        },
        name: round_with_phase.name,
        sequence: round_with_phase.sequence,
        created_at: round_with_phase.created_at,
        updated_at: round_with_phase.updated_at,
        deleted_at: round_with_phase.deleted_at,
    };

    Ok(Json(SuccessResponse::new(
        "Round created successfully",
        round_dto,
    )))
}

/// PUT /phases/{phase_id}/rounds/{id}
/// Protected — requires valid Bearer token.
/// Updates a round.
pub async fn update_round(
    State(round_service): State<Arc<RoundService>>,
    Extension(claims): Extension<Claims>,
    Path((phase_id, id)): Path<(Uuid, String)>,
    JsonExtractor(dto): JsonExtractor<UpdateRoundDto>,
) -> Result<Json<SuccessResponse<RoundDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let round = round_service
        .update(
            id,
            phase_id,
            dto.name,
            dto.sequence,
            Some(user_id),
            is_superadmin,
        )
        .await?;

    // Get round with phase information for response
    let round_with_phase = round_service
        .find_by_id_with_phase(round.id, phase_id, Some(user_id), is_superadmin)
        .await?;

    // Convert to DTO
    let round_dto = RoundDto {
        id: round_with_phase.id,
        phase: PhaseDto {
            id: round_with_phase.phase_id,
            name: round_with_phase.phase_name,
        },
        name: round_with_phase.name,
        sequence: round_with_phase.sequence,
        created_at: round_with_phase.created_at,
        updated_at: round_with_phase.updated_at,
        deleted_at: round_with_phase.deleted_at,
    };

    Ok(Json(SuccessResponse::new(
        "Round updated successfully",
        round_dto,
    )))
}

/// DELETE /phases/{phase_id}/rounds/{id}
/// Protected — requires valid Bearer token.
/// Soft deletes a round.
pub async fn delete_round(
    State(round_service): State<Arc<RoundService>>,
    Extension(claims): Extension<Claims>,
    Path((phase_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    round_service
        .delete(id, phase_id, Some(user_id), is_superadmin)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Round deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /phases/{phase_id}/rounds/{id}/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted round.
pub async fn restore_round(
    State(round_service): State<Arc<RoundService>>,
    Extension(claims): Extension<Claims>,
    Path((phase_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<RoundDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let round = round_service
        .restore(id, phase_id, Some(user_id), is_superadmin)
        .await?;

    // Get round with phase information for response
    let round_with_phase = round_service
        .find_by_id_with_phase(round.id, phase_id, Some(user_id), is_superadmin)
        .await?;

    // Convert to DTO
    let round_dto = RoundDto {
        id: round_with_phase.id,
        phase: PhaseDto {
            id: round_with_phase.phase_id,
            name: round_with_phase.phase_name,
        },
        name: round_with_phase.name,
        sequence: round_with_phase.sequence,
        created_at: round_with_phase.created_at,
        updated_at: round_with_phase.updated_at,
        deleted_at: round_with_phase.deleted_at,
    };

    Ok(Json(SuccessResponse::new(
        "Round restored successfully",
        round_dto,
    )))
}
