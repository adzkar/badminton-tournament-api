use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::phase_dto::{CreatePhaseDto, PhaseDto, PhaseQueryParams, UpdatePhaseDto};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::phase_service::{
    PhaseListServiceParams, PhaseService, PhaseUpdateServiceParams,
};

/// GET /tournaments/{tournament_id}/phases
/// Protected — requires valid Bearer token.
/// Returns a paginated list of phases for a specific tournament.
/// Contextual filtering: superadmin see all phases, admins only see phases from their assigned tournaments.
pub async fn list_phases(
    State(phase_service): State<Arc<PhaseService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<PhaseQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PhaseDto>>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let search = params.search.clone();
    let list_params = PhaseListServiceParams {
        page: params.page,
        page_size: params.page_size,
        tournament_id,
        include_deleted: params.include_deleted,
        search: search.clone(),
        user_id: Some(user_id),
        is_superadmin,
    };
    let phases = phase_service.list(list_params).await?;
    let total = phase_service
        .count(
            tournament_id,
            params.include_deleted,
            search,
            Some(user_id),
            is_superadmin,
        )
        .await?;

    // Convert to DTOs
    let phase_dtos: Vec<PhaseDto> = phases
        .into_iter()
        .map(|p| PhaseDto {
            id: p.id,
            tournament_id: p.tournament_id,
            phase_type: p.phase_type,
            name: p.name,
            sequence: p.sequence,
            created_at: p.created_at,
            updated_at: p.updated_at,
            deleted_at: p.deleted_at,
            second_place_slots: p.second_place_slots,
        })
        .collect();

    let response = ListResponse::new(
        phase_dtos,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Phases retrieved successfully",
        response,
    )))
}

/// GET /tournaments/{tournament_id}/phases/{id}
/// Protected — requires valid Bearer token.
/// Returns a single phase by ID.
pub async fn get_phase(
    State(phase_service): State<Arc<PhaseService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<PhaseDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let phase = phase_service
        .find_by_id(id, tournament_id, Some(user_id), is_superadmin)
        .await?;

    // Convert to DTO
    let phase_dto = PhaseDto {
        id: phase.id,
        tournament_id: phase.tournament_id,
        phase_type: phase.phase_type,
        name: phase.name,
        sequence: phase.sequence,
        created_at: phase.created_at,
        updated_at: phase.updated_at,
        deleted_at: phase.deleted_at,
        second_place_slots: phase.second_place_slots,
    };

    Ok(Json(SuccessResponse::new(
        "Phase retrieved successfully",
        phase_dto,
    )))
}

/// POST /tournaments/{tournament_id}/phases
/// Protected — requires valid Bearer token.
/// Creates a new phase.
pub async fn create_phase(
    State(phase_service): State<Arc<PhaseService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<CreatePhaseDto>,
) -> Result<Json<SuccessResponse<PhaseDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let phase = phase_service
        .create(
            tournament_id,
            dto.phase_type,
            dto.name,
            dto.sequence,
            Some(user_id),
            is_superadmin,
        )
        .await?;

    // Convert to DTO
    let phase_dto = PhaseDto {
        id: phase.id,
        tournament_id: phase.tournament_id,
        phase_type: phase.phase_type,
        name: phase.name,
        sequence: phase.sequence,
        created_at: phase.created_at,
        updated_at: phase.updated_at,
        deleted_at: phase.deleted_at,
        second_place_slots: phase.second_place_slots,
    };

    Ok(Json(SuccessResponse::new(
        "Phase created successfully",
        phase_dto,
    )))
}

/// PUT /tournaments/{tournament_id}/phases/{id}
/// Protected — requires valid Bearer token.
/// Updates a phase.
pub async fn update_phase(
    State(phase_service): State<Arc<PhaseService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    JsonExtractor(dto): JsonExtractor<UpdatePhaseDto>,
) -> Result<Json<SuccessResponse<PhaseDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let update_params = PhaseUpdateServiceParams {
        id,
        tournament_id,
        phase_type: dto.phase_type,
        name: dto.name,
        sequence: dto.sequence,
        second_place_slots: dto.second_place_slots,
        user_id: Some(user_id),
        is_superadmin,
    };
    let phase = phase_service.update(update_params).await?;

    // Convert to DTO
    let phase_dto = PhaseDto {
        id: phase.id,
        tournament_id: phase.tournament_id,
        phase_type: phase.phase_type,
        name: phase.name,
        sequence: phase.sequence,
        created_at: phase.created_at,
        updated_at: phase.updated_at,
        deleted_at: phase.deleted_at,
        second_place_slots: phase.second_place_slots,
    };

    Ok(Json(SuccessResponse::new(
        "Phase updated successfully",
        phase_dto,
    )))
}

/// DELETE /tournaments/{tournament_id}/phases/{id}
/// Protected — requires valid Bearer token.
/// Soft deletes a phase.
pub async fn delete_phase(
    State(phase_service): State<Arc<PhaseService>>,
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

    phase_service
        .delete(id, tournament_id, Some(user_id), is_superadmin)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Phase deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{tournament_id}/phases/{id}/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted phase.
pub async fn restore_phase(
    State(phase_service): State<Arc<PhaseService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<PhaseDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let phase = phase_service
        .restore(id, tournament_id, Some(user_id), is_superadmin)
        .await?;

    // Convert to DTO
    let phase_dto = PhaseDto {
        id: phase.id,
        tournament_id: phase.tournament_id,
        phase_type: phase.phase_type,
        name: phase.name,
        sequence: phase.sequence,
        created_at: phase.created_at,
        updated_at: phase.updated_at,
        deleted_at: phase.deleted_at,
        second_place_slots: phase.second_place_slots,
    };

    Ok(Json(SuccessResponse::new(
        "Phase restored successfully",
        phase_dto,
    )))
}
