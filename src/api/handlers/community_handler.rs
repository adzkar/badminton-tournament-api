use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::community_dto::{
    CommunityDto, CommunityQueryParams, CreateCommunityDto, UpdateCommunityDto,
};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::community_service::{
    CommunityListContext, CommunityOperationContext, CommunityService,
};

/// GET /tournaments/{tournament_id}/communities
/// Protected — requires a Bearer token with admin or superadmin access to the tournament.
/// The minimized unauthenticated viewer variant is GET /public/tournaments/{tournament_id}/communities.
/// Returns a paginated list of communities for a specific tournament.
pub async fn list_communities(
    State(community_service): State<Arc<CommunityService>>,
    claims: Option<Extension<Claims>>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<CommunityQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<CommunityDto>>>, AppError> {
    // Extract user_id and is_superadmin from authenticated claims when present.
    let (user_id, is_superadmin) = match claims {
        Some(Extension(c)) => {
            let uid = uuid::Uuid::parse_str(&c.sub)
                .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
            let superadmin = c.roles.iter().any(|r| r == "superadmin");
            (Some(uid), superadmin)
        }
        None => (None, false),
    };

    let context = CommunityListContext {
        page: params.page,
        page_size: params.page_size,
        search: params.search.clone(),
        include_deleted: params.include_deleted,
        tournament_id: Some(tournament_id),
        user_id,
        is_superadmin,
    };

    let communities = community_service.list(context).await?;
    let total = community_service
        .count(
            params.search,
            Some(tournament_id),
            user_id,
            is_superadmin,
            params.include_deleted,
        )
        .await?;

    let response = ListResponse::new(
        communities,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Communities retrieved successfully",
        response,
    )))
}

/// GET /tournaments/{tournament_id}/communities/{id}
/// Protected — requires a Bearer token with admin or superadmin access to the tournament.
/// Returns a single community by ID.
pub async fn get_community(
    State(community_service): State<Arc<CommunityService>>,
    claims: Option<Extension<Claims>>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<CommunityDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id and is_superadmin from authenticated claims when present.
    let (user_id, is_superadmin) = match claims {
        Some(Extension(c)) => {
            let uid = uuid::Uuid::parse_str(&c.sub)
                .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
            let superadmin = c.roles.iter().any(|r| r == "superadmin");
            (Some(uid), superadmin)
        }
        None => (None, false),
    };

    let context = CommunityOperationContext {
        tournament_id,
        user_id,
        is_superadmin,
    };

    let community = community_service.find_by_id(id, context).await?;

    Ok(Json(SuccessResponse::new(
        "Community retrieved successfully",
        community,
    )))
}

/// POST /tournaments/{tournament_id}/communities
/// Protected — requires valid Bearer token.
/// Creates a new community.
pub async fn create_community(
    State(community_service): State<Arc<CommunityService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<CreateCommunityDto>,
) -> Result<Json<SuccessResponse<CommunityDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = CommunityOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let community = community_service.create(context, dto).await?;

    Ok(Json(SuccessResponse::new(
        "Community created successfully",
        community,
    )))
}

/// PUT /tournaments/{tournament_id}/communities/{id}
/// Protected — requires valid Bearer token.
/// Updates a community.
pub async fn update_community(
    State(community_service): State<Arc<CommunityService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, Uuid)>,
    JsonExtractor(dto): JsonExtractor<UpdateCommunityDto>,
) -> Result<Json<SuccessResponse<CommunityDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = CommunityOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let community = community_service.update(id, context, dto).await?;

    Ok(Json(SuccessResponse::new(
        "Community updated successfully",
        community,
    )))
}

/// DELETE /tournaments/{tournament_id}/communities/{id}
/// Protected — requires valid Bearer token.
/// Soft deletes a community.
pub async fn delete_community(
    State(community_service): State<Arc<CommunityService>>,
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

    let context = CommunityOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    community_service.delete(id, context).await?;
    Ok(Json(SuccessResponse::new(
        "Community deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{tournament_id}/communities/{id}/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted community.
pub async fn restore_community(
    State(community_service): State<Arc<CommunityService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<CommunityDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = CommunityOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let community = community_service.restore(id, context).await?;

    Ok(Json(SuccessResponse::new(
        "Community restored successfully",
        community,
    )))
}
