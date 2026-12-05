use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::court_dto::{CourtDto, CourtQueryParams, CreateCourtDto, UpdateCourtDto};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::Claims;
use crate::services::court_service::{CourtListRequest, CourtService};

/// GET /tournaments/{tournament_id}/courts
/// Protected — requires a Bearer token with admin or superadmin access to the tournament.
/// The minimized unauthenticated viewer variant is GET /public/tournaments/{tournament_id}/courts.
/// Returns a paginated list of courts for a specific tournament.
pub async fn list_courts(
    State(court_service): State<Arc<CourtService>>,
    claims: Option<Extension<Claims>>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<CourtQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<CourtDto>>>, AppError> {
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

    let request = CourtListRequest {
        page: params.page,
        page_size: params.page_size,
        search: params.search.clone(),
        include_deleted: params.include_deleted,
        tournament_id: Some(tournament_id),
        user_id,
        is_superadmin,
    };

    let courts = court_service.list(request).await?;
    let total = court_service
        .count(
            params.search,
            Some(tournament_id),
            user_id,
            is_superadmin,
            params.include_deleted,
        )
        .await?;

    let response = ListResponse::new(
        courts,
        total as i64,
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Courts retrieved successfully",
        response,
    )))
}

/// GET /tournaments/{tournament_id}/courts/{id}
/// Protected — requires a Bearer token with admin or superadmin access to the tournament.
/// Returns a single court by ID.
pub async fn get_court(
    State(court_service): State<Arc<CourtService>>,
    claims: Option<Extension<Claims>>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<CourtDto>>, AppError> {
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

    let court = court_service
        .find_by_id(id, tournament_id, user_id, is_superadmin)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Court retrieved successfully",
        court,
    )))
}

/// POST /tournaments/{tournament_id}/courts
/// Protected — requires valid Bearer token.
/// Creates a new court.
pub async fn create_court(
    State(court_service): State<Arc<CourtService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    JsonExtractor(dto): JsonExtractor<CreateCourtDto>,
) -> Result<Json<SuccessResponse<CourtDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let court = court_service
        .create(tournament_id, dto, Some(user_id), is_superadmin)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Court created successfully",
        court,
    )))
}

/// PUT /tournaments/{tournament_id}/courts/{id}
/// Protected — requires valid Bearer token.
/// Updates a court.
pub async fn update_court(
    State(court_service): State<Arc<CourtService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, Uuid)>,
    JsonExtractor(dto): JsonExtractor<UpdateCourtDto>,
) -> Result<Json<SuccessResponse<CourtDto>>, AppError> {
    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let court = court_service
        .update(id, tournament_id, dto, Some(user_id), is_superadmin)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Court updated successfully",
        court,
    )))
}

/// DELETE /tournaments/{tournament_id}/courts/{id}
/// Protected — requires valid Bearer token.
/// Soft deletes a court.
pub async fn delete_court(
    State(court_service): State<Arc<CourtService>>,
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

    court_service
        .delete(id, tournament_id, Some(user_id), is_superadmin)
        .await?;
    Ok(Json(SuccessResponse::new(
        "Court deleted successfully",
        serde_json::json!({}),
    )))
}

/// POST /tournaments/{tournament_id}/courts/{id}/restore
/// Protected — requires valid Bearer token.
/// Restores a soft-deleted court.
pub async fn restore_court(
    State(court_service): State<Arc<CourtService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<CourtDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    // Extract user_id from claims
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;

    // Check if user is superadmin
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let court = court_service
        .restore(id, tournament_id, Some(user_id), is_superadmin)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Court restored successfully",
        court,
    )))
}
