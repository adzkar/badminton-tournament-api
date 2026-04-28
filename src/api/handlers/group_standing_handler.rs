use axum::{
    extract::{Path, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::group_standing_dto::GroupStandingDto;
use crate::api::dto::response_dto::SuccessResponse;
use crate::error::AppError;
use crate::services::auth_service::Claims;
use crate::services::group_standing_service::GroupStandingService;

/// GET /tournaments/{tournament_id}/groups/:group_id/standings
/// Protected — requires valid Bearer token.
/// Returns standings for a specific group.
pub async fn get_group_standings(
    State(standing_service): State<Arc<GroupStandingService>>,
    Extension(claims): Extension<Claims>,
    Path((_tournament_id, group_id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<Vec<GroupStandingDto>>>, AppError> {
    let group_id = Uuid::parse_str(&group_id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let standings = standing_service
        .list_by_group(group_id, Some(user_id), is_superadmin)
        .await?;

    let standing_dtos: Vec<GroupStandingDto> = standings
        .into_iter()
        .map(|s| GroupStandingDto {
            id: s.id,
            group_id: s.group_id,
            pair_id: s.pair_id,
            matches_played: s.matches_played,
            wins: s.wins,
            losses: s.losses,
            pf: s.pf,
            pa: s.pa,
            pd: s.pd,
            position: s.position,
            tiebreak_method: s.tiebreak_method.map(|t| t.as_str().to_string()),
            updated_at: s.updated_at,
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Group standings retrieved successfully",
        standing_dtos,
    )))
}

/// POST /tournaments/{tournament_id}/groups/:group_id/standings/compute
/// Protected — requires valid Bearer token.
/// Computes and updates standings for a specific group.
pub async fn compute_group_standings(
    State(standing_service): State<Arc<GroupStandingService>>,
    Extension(claims): Extension<Claims>,
    Path((_tournament_id, group_id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<Vec<GroupStandingDto>>>, AppError> {
    let group_id = Uuid::parse_str(&group_id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let standings = standing_service
        .compute_group_standings(group_id, Some(user_id), is_superadmin)
        .await?;

    let standing_dtos: Vec<GroupStandingDto> = standings
        .into_iter()
        .map(|s| GroupStandingDto {
            id: s.id,
            group_id: s.group_id,
            pair_id: s.pair_id,
            matches_played: s.matches_played,
            wins: s.wins,
            losses: s.losses,
            pf: s.pf,
            pa: s.pa,
            pd: s.pd,
            position: s.position,
            tiebreak_method: s.tiebreak_method.map(|t| t.as_str().to_string()),
            updated_at: s.updated_at,
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Group standings computed successfully",
        standing_dtos,
    )))
}
