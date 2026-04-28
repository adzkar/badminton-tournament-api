use axum::{
    extract::{Path, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::response_dto::SuccessResponse;
use crate::api::dto::second_place_ranking_dto::SecondPlaceRankingDto;
use crate::error::AppError;
use crate::services::auth_service::Claims;
use crate::services::second_place_ranking_service::SecondPlaceRankingService;

/// GET /tournaments/{tournament_id}/second-place-rankings
/// Protected — requires valid Bearer token.
/// Returns second place rankings for a tournament.
pub async fn get_second_place_rankings(
    State(ranking_service): State<Arc<SecondPlaceRankingService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
) -> Result<Json<SuccessResponse<Vec<SecondPlaceRankingDto>>>, AppError> {
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let rankings = ranking_service
        .list_by_tournament(tournament_id, Some(user_id), is_superadmin)
        .await?;

    let ranking_dtos: Vec<SecondPlaceRankingDto> = rankings
        .into_iter()
        .map(|r| SecondPlaceRankingDto {
            id: r.id,
            tournament_id: r.tournament_id,
            pair_id: r.pair_id,
            group_id: r.group_id,
            rank: r.rank,
            advancement: r.advancement.map(|a| a.as_str().to_string()),
            updated_at: r.updated_at,
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Second place rankings retrieved successfully",
        ranking_dtos,
    )))
}

/// POST /tournaments/{tournament_id}/second-place-rankings/compute
/// Protected — requires valid Bearer token.
/// Computes and updates second place rankings for a tournament.
pub async fn compute_second_place_rankings(
    State(ranking_service): State<Arc<SecondPlaceRankingService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
) -> Result<Json<SuccessResponse<Vec<SecondPlaceRankingDto>>>, AppError> {
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let rankings = ranking_service
        .compute_second_place_rankings(tournament_id, Some(user_id), is_superadmin)
        .await?;

    let ranking_dtos: Vec<SecondPlaceRankingDto> = rankings
        .into_iter()
        .map(|r| SecondPlaceRankingDto {
            id: r.id,
            tournament_id: r.tournament_id,
            pair_id: r.pair_id,
            group_id: r.group_id,
            rank: r.rank,
            advancement: r.advancement.map(|a| a.as_str().to_string()),
            updated_at: r.updated_at,
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Second place rankings computed successfully",
        ranking_dtos,
    )))
}
