use axum::{
    extract::{Path, State},
    Extension, Json,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::group_standing_dto::{AllGroupStandingsDto, GroupStandingDto};
use crate::api::dto::response_dto::SuccessResponse;
use crate::error::AppError;
use crate::services::auth_service::Claims;
use crate::services::group_standing_service::GroupStandingService;

/// GET /tournaments/{tournament_id}/groups/:group_id/standings
/// Public — works with or without Bearer token.
/// Returns standings for a specific group.
pub async fn get_group_standings(
    State(standing_service): State<Arc<GroupStandingService>>,
    claims: Option<Extension<Claims>>,
    Path((_tournament_id, group_id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<Vec<GroupStandingDto>>>, AppError> {
    let group_id = Uuid::parse_str(&group_id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let (user_id, is_superadmin) = match claims {
        Some(Extension(c)) => {
            let uid = uuid::Uuid::parse_str(&c.sub)
                .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
            let superadmin = c.roles.iter().any(|r| r == "superadmin");
            (Some(uid), superadmin)
        }
        None => (None, false),
    };

    let standings = standing_service
        .list_by_group(group_id, user_id, is_superadmin)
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

/// GET /tournaments/{tournament_id}/groups/standings
/// Public — works with or without Bearer token.
/// Returns standings for all groups in the tournament.
pub async fn get_all_group_standings(
    State(standing_service): State<Arc<GroupStandingService>>,
    claims: Option<Extension<Claims>>,
    Path(tournament_id): Path<Uuid>,
) -> Result<Json<SuccessResponse<Vec<AllGroupStandingsDto>>>, AppError> {
    let (user_id, is_superadmin) = match claims {
        Some(Extension(c)) => {
            let uid = uuid::Uuid::parse_str(&c.sub)
                .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
            let superadmin = c.roles.iter().any(|r| r == "superadmin");
            (Some(uid), superadmin)
        }
        None => (None, false),
    };

    let groups_with_standings = standing_service
        .list_all_by_tournament(tournament_id, user_id, is_superadmin)
        .await?;

    let all_standings_dtos: Vec<AllGroupStandingsDto> = groups_with_standings
        .into_iter()
        .map(|(group, standings)| {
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

            AllGroupStandingsDto {
                group_id: group.id,
                group_name: group.name,
                standings: standing_dtos,
            }
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "All group standings retrieved successfully",
        all_standings_dtos,
    )))
}
