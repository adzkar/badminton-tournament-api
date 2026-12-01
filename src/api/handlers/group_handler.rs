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
use crate::services::group_service::{GroupListWithEnrichmentParams, GroupService};

/// GET /tournaments/{tournament_id}/groups
/// Public — no authentication required.
/// Returns a paginated list of groups for a specific tournament.
pub async fn list_groups(
    State(group_service): State<Arc<GroupService>>,
    claims: Option<Extension<Claims>>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<GroupQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<GroupDto>>>, AppError> {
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

    let search = params.search.clone();
    let list_params = GroupListWithEnrichmentParams {
        page: params.page,
        page_size: params.page_size,
        tournament_id,
        include_deleted: false,
        search: search.clone(),
        user_id,
        is_superadmin,
    };
    let groups = group_service.list_with_enrichment(list_params).await?;
    let total = group_service
        .count(tournament_id, false, search, user_id, is_superadmin)
        .await?;

    // Convert to DTOs with member enrichment
    let group_dtos: Vec<GroupDto> = groups
        .into_iter()
        .map(|(g, members)| GroupDto {
            id: g.id,
            tournament_id: g.tournament_id,
            name: g.name,
            members: members
                .into_iter()
                .map(|m| crate::api::dto::group_dto::GroupMemberDto {
                    id: m.id,
                    pair_id: m.pair_id,
                    player1: crate::api::dto::group_dto::PlayerInfo {
                        id: m.player1.id,
                        name: m.player1.name,
                        community: m.player1_community,
                    },
                    player2: crate::api::dto::group_dto::PlayerInfo {
                        id: m.player2.id,
                        name: m.player2.name,
                        community: m.player2_community,
                    },
                })
                .collect(),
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
/// Public — no authentication required.
/// Returns a single group by ID with its members.
pub async fn get_group(
    State(group_service): State<Arc<GroupService>>,
    claims: Option<Extension<Claims>>,
    Path((_tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<GroupDto>>, AppError> {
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

    let (group, members) = group_service
        .find_by_id_with_enrichment(id, user_id, is_superadmin)
        .await?;

    // Convert to DTO with member enrichment
    let group_dto = GroupDto {
        id: group.id,
        tournament_id: group.tournament_id,
        name: group.name,
        members: members
            .into_iter()
            .map(|m| crate::api::dto::group_dto::GroupMemberDto {
                id: m.id,
                pair_id: m.pair_id,
                player1: crate::api::dto::group_dto::PlayerInfo {
                    id: m.player1.id,
                    name: m.player1.name,
                    community: m.player1_community,
                },
                player2: crate::api::dto::group_dto::PlayerInfo {
                    id: m.player2.id,
                    name: m.player2.name,
                    community: m.player2_community,
                },
            })
            .collect(),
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
    Path(tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<CreateGroupDto>,
) -> Result<Json<SuccessResponse<GroupDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let (group, members) = group_service
        .create_with_enrichment(
            tournament_id,
            dto.name,
            dto.pair_ids,
            Some(user_id),
            is_superadmin,
        )
        .await?;

    // Convert to DTO with member enrichment
    let group_dto = GroupDto {
        id: group.id,
        tournament_id: group.tournament_id,
        name: group.name,
        members: members
            .into_iter()
            .map(|m| crate::api::dto::group_dto::GroupMemberDto {
                id: m.id,
                pair_id: m.pair_id,
                player1: crate::api::dto::group_dto::PlayerInfo {
                    id: m.player1.id,
                    name: m.player1.name,
                    community: m.player1_community,
                },
                player2: crate::api::dto::group_dto::PlayerInfo {
                    id: m.player2.id,
                    name: m.player2.name,
                    community: m.player2_community,
                },
            })
            .collect(),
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
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let (group, members) = group_service
        .update_with_enrichment(id, dto.name, dto.pair_ids, Some(user_id), is_superadmin)
        .await?;

    // Convert to DTO with member enrichment
    let group_dto = GroupDto {
        id: group.id,
        tournament_id: group.tournament_id,
        name: group.name,
        members: members
            .into_iter()
            .map(|m| crate::api::dto::group_dto::GroupMemberDto {
                id: m.id,
                pair_id: m.pair_id,
                player1: crate::api::dto::group_dto::PlayerInfo {
                    id: m.player1.id,
                    name: m.player1.name,
                    community: m.player1_community,
                },
                player2: crate::api::dto::group_dto::PlayerInfo {
                    id: m.player2.id,
                    name: m.player2.name,
                    community: m.player2_community,
                },
            })
            .collect(),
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
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    group_service
        .delete(id, Some(user_id), is_superadmin)
        .await?;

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
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let (group, members) = group_service
        .restore_with_enrichment(id, Some(user_id), is_superadmin)
        .await?;

    // Convert to DTO with member enrichment
    let group_dto = GroupDto {
        id: group.id,
        tournament_id: group.tournament_id,
        name: group.name,
        members: members
            .into_iter()
            .map(|m| crate::api::dto::group_dto::GroupMemberDto {
                id: m.id,
                pair_id: m.pair_id,
                player1: crate::api::dto::group_dto::PlayerInfo {
                    id: m.player1.id,
                    name: m.player1.name,
                    community: m.player1_community,
                },
                player2: crate::api::dto::group_dto::PlayerInfo {
                    id: m.player2.id,
                    name: m.player2.name,
                    community: m.player2_community,
                },
            })
            .collect(),
        created_at: group.created_at,
        updated_at: group.updated_at,
        deleted_at: group.deleted_at,
    };

    Ok(Json(SuccessResponse::new(
        "Group restored successfully",
        group_dto,
    )))
}
