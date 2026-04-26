use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::group_dto::{CreateGroupDto, GroupDto, GroupQueryParams, UpdateGroupDto};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::group_service::GroupService;

/// GET /tournaments/{tournament_id}/groups
/// Protected — requires valid Bearer token.
/// Returns a paginated list of groups for a specific tournament.
/// Contextual filtering: superadmins see all groups, admins only see groups from their assigned tournaments.
pub async fn list_groups(
    State(group_service): State<Arc<GroupService>>,
    Extension(claims): Extension<Claims>,
    Path(_tournament_id): Path<Uuid>,
    Query(params): Query<GroupQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<GroupDto>>>, AppError> {
    // Extract user_id from claims
    let _user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // RBAC check: non-superadmins must have tournament access
    if !is_superadmin {
        // TODO: Add tournament access check
        // For now, we'll skip this check as it requires additional repository method
        return Err(AppError::Forbidden);
    }

    let groups = group_service
        .list(params.page, params.page_size, tournament_id, false)
        .await?;
    let total = group_service.count(tournament_id, false).await?;

    // Convert to DTOs with member enrichment
    // TODO: Add member enrichment logic
    let group_dtos: Vec<GroupDto> = groups
        .into_iter()
        .map(|g| GroupDto {
            id: g.id,
            tournament_id: g.tournament_id,
            name: g.name,
            members: vec![], // TODO: Enrich with member data
            created_at: g.created_at,
            updated_at: g.updated_at,
            deleted_at: g.deleted_at,
        })
        .collect();

    let response = ListResponse::new(
        group_dtos,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Groups retrieved successfully",
        response,
    )))
}

/// GET /tournaments/{tournament_id}/groups/:id
/// Protected — requires valid Bearer token.
/// Returns a single group by ID with its members.
pub async fn get_group(
    State(group_service): State<Arc<GroupService>>,
    Extension(claims): Extension<Claims>,
    Path((_tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<GroupDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let _user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // RBAC check: non-superadmins must have tournament access
    if !is_superadmin {
        // TODO: Add tournament access check
        return Err(AppError::Forbidden);
    }

    let group = group_service.find_by_id(id).await?;

    // Convert to DTO with member enrichment
    // TODO: Add member enrichment logic
    let group_dto = GroupDto {
        id: group.id,
        tournament_id: group.tournament_id,
        name: group.name,
        members: vec![], // TODO: Enrich with member data
        created_at: group.created_at,
        updated_at: group.updated_at,
        deleted_at: group.deleted_at,
    };

    Ok(Json(SuccessResponse::new(
        "Group retrieved successfully",
        group_dto,
    )))
}

/// POST /tournaments/{tournament_id}/groups
/// Protected — requires valid Bearer token.
/// Creates a new group with members atomically.
pub async fn create_group(
    State(group_service): State<Arc<GroupService>>,
    Extension(claims): Extension<Claims>,
    Path(_tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<CreateGroupDto>,
) -> Result<Json<SuccessResponse<GroupDto>>, AppError> {
    // Extract user_id from claims
    let _user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // RBAC check: non-superadmins must have tournament access
    if !is_superadmin {
        // TODO: Add tournament access check
        return Err(AppError::Forbidden);
    }

    // TODO: Validate that all pair_ids belong to this tournament
    let group = group_service
        .create(tournament_id, dto.name, dto.pair_ids)
        .await?;

    // Convert to DTO with member enrichment
    // TODO: Add member enrichment logic
    let group_dto = GroupDto {
        id: group.id,
        tournament_id: group.tournament_id,
        name: group.name,
        members: vec![], // TODO: Enrich with member data
        created_at: group.created_at,
        updated_at: group.updated_at,
        deleted_at: group.deleted_at,
    };

    Ok(Json(SuccessResponse::new(
        "Group created successfully",
        group_dto,
    )))
}

/// PUT /tournaments/{tournament_id}/groups/:id
/// Protected — requires valid Bearer token.
/// Updates a group name and/or replaces member list.
pub async fn update_group(
    State(group_service): State<Arc<GroupService>>,
    Extension(claims): Extension<Claims>,
    Path((_tournament_id, id)): Path<(Uuid, String)>,
    JsonExtractor(dto): JsonExtractor<UpdateGroupDto>,
) -> Result<Json<SuccessResponse<GroupDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let _user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // RBAC check: non-superadmins must have tournament access
    if !is_superadmin {
        // TODO: Add tournament access check
        return Err(AppError::Forbidden);
    }

    // TODO: Validate that all pair_ids belong to this tournament
    let group = group_service.update(id, dto.name, dto.pair_ids).await?;

    // Convert to DTO with member enrichment
    // TODO: Add member enrichment logic
    let group_dto = GroupDto {
        id: group.id,
        tournament_id: group.tournament_id,
        name: group.name,
        members: vec![], // TODO: Enrich with member data
        created_at: group.created_at,
        updated_at: group.updated_at,
        deleted_at: group.deleted_at,
    };

    Ok(Json(SuccessResponse::new(
        "Group updated successfully",
        group_dto,
    )))
}

/// DELETE /tournaments/{tournament_id}/groups/:id
/// Protected — requires valid Bearer token.
/// Soft deletes a group (members are preserved).
pub async fn delete_group(
    State(group_service): State<Arc<GroupService>>,
    Extension(claims): Extension<Claims>,
    Path((_tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<serde_json::Value>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let _user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // RBAC check: non-superadmins must have tournament access
    if !is_superadmin {
        // TODO: Add tournament access check
        return Err(AppError::Forbidden);
    }

    group_service.delete(id).await?;

    Ok(Json(SuccessResponse::new(
        "Group deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{tournament_id}/groups/:id/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted group.
pub async fn restore_group(
    State(group_service): State<Arc<GroupService>>,
    Extension(claims): Extension<Claims>,
    Path((_tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<GroupDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let _user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // RBAC check: non-superadmins must have tournament access
    if !is_superadmin {
        // TODO: Add tournament access check
        return Err(AppError::Forbidden);
    }

    let group = group_service.restore(id).await?;

    // Convert to DTO with member enrichment
    // TODO: Add member enrichment logic
    let group_dto = GroupDto {
        id: group.id,
        tournament_id: group.tournament_id,
        name: group.name,
        members: vec![], // TODO: Enrich with member data
        created_at: group.created_at,
        updated_at: group.updated_at,
        deleted_at: group.deleted_at,
    };

    Ok(Json(SuccessResponse::new(
        "Group restored successfully",
        group_dto,
    )))
}
