use axum::{
    extract::{Path, Query, State},
    Extension, Json,
};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::match_dto::{
    CompleteMatchDto, CorrectScoreDto, CorrectedMatchDto, CreateMatchDto, GenerateBracketDto,
    GroupDto, MatchDto, MatchListDto, MatchQueryParams, SeedMatchDto, UpdateMatchDto,
    WalkoverMatchDto,
};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::domain::models::match_model::{MatchStatus, NextMatchSlot};
use crate::domain::repositories::match_repository::{
    CompleteMatchParams, CorrectScoreParams, CorrectedMatch, CreateMatchParams, MatchListParams,
    SeedMatchParams, UpdateMatchParams, WalkoverMatchParams,
};
use crate::error::AppError;
use crate::services::auth_service::Claims;
use crate::services::match_service::{MatchOperationContext, MatchService};

/// GET /tournaments/{tournament_id}/matches
/// Protected — requires valid Bearer token.
/// Returns a paginated list of matches for a specific tournament.
pub async fn list_matches(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<MatchQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<MatchDto>>>, AppError> {
    use crate::api::dto::match_dto::{CommunityDto, CourtDto, PairDto, PlayerDto, RoundDto};

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let status = match params.status.as_ref() {
        Some(s) => Some(MatchStatus::from_str(s).map_err(AppError::BadRequest)?),
        None => None,
    };

    let list_params = MatchListParams {
        page: params.page,
        page_size: params.page_size,
        tournament_id,
        phase_id: params.phase_id,
        round_id: params.round_id,
        status,
        court_id: params.court_id,
        pair_id: params.pair_id,
        player_id: params.player_id,
        community_id: params.community_id,
        date: params.date,
        exclude_deleted_related: false,
    };

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let matches = match_service
        .list_with_details(list_params.clone(), context.clone())
        .await?;
    let total = match_service.count(list_params, context).await?;

    let match_dtos: Vec<MatchDto> = matches
        .into_iter()
        .map(|m| {
            // Get pair IDs from match entity
            let pair_a_id = m.pair_a_id;
            let pair_b_id = m.pair_b_id;

            // Convert pair details to PairDto
            let pair_a = m.pair_a_details.zip(pair_a_id).map(|(pd, pair_id)| {
                let player_1 = Some(PlayerDto {
                    id: pd.player1_id,
                    name: pd.player1_name,
                    community: Some(CommunityDto {
                        id: pd.player1_community_id,
                        name: pd.player1_community_name,
                    }),
                });
                let player_2 = Some(PlayerDto {
                    id: pd.player2_id,
                    name: pd.player2_name,
                    community: Some(CommunityDto {
                        id: pd.player2_community_id,
                        name: pd.player2_community_name,
                    }),
                });
                let group = pd
                    .group_id
                    .zip(pd.group_name)
                    .map(|(id, name)| GroupDto { id, name });
                PairDto {
                    id: pair_id,
                    player_1,
                    player_2,
                    group,
                }
            });

            let pair_b = m.pair_b_details.zip(pair_b_id).map(|(pd, pair_id)| {
                let player_1 = Some(PlayerDto {
                    id: pd.player1_id,
                    name: pd.player1_name,
                    community: Some(CommunityDto {
                        id: pd.player1_community_id,
                        name: pd.player1_community_name,
                    }),
                });
                let player_2 = Some(PlayerDto {
                    id: pd.player2_id,
                    name: pd.player2_name,
                    community: Some(CommunityDto {
                        id: pd.player2_community_id,
                        name: pd.player2_community_name,
                    }),
                });
                let group = pd
                    .group_id
                    .zip(pd.group_name)
                    .map(|(id, name)| GroupDto { id, name });
                PairDto {
                    id: pair_id,
                    player_1,
                    player_2,
                    group,
                }
            });

            let court = m.court_name.map(|name| CourtDto {
                id: m.court_id.unwrap_or_default(),
                name,
            });

            MatchDto {
                id: m.id,
                tournament_id: m.tournament_id,
                round_id: RoundDto {
                    id: m.round_id,
                    name: m.round_name,
                },
                pair_a,
                pair_b,
                winner_id: m.winner_id,
                loser_id: m.loser_id,
                winner_score: m.winner_score,
                loser_score: m.loser_score,
                next_match_id: m.next_match_id,
                next_match_slot: m.next_match_slot.map(|s| s.as_str().to_string()),
                court,
                points_to_win: m.points_to_win,
                shuttles_used: m.shuttles_used,
                scheduled_at: m.scheduled_at,
                started_at: m.started_at,
                completed_at: m.completed_at,
                status: m.status.as_str().to_string(),
                walkover_reason: m.walkover_reason,
                created_at: m.created_at,
                updated_at: m.updated_at,
            }
        })
        .collect();

    let response = ListResponse::new(
        match_dtos,
        i64::try_from(total).unwrap_or(0),
        params.page as i64,
        params.page_size as i64,
    );
    Ok(Json(SuccessResponse::new(
        "Matches retrieved successfully",
        response,
    )))
}

/// GET /tournaments/{tournament_id}/matches/{id}
/// Protected — requires valid Bearer token.
/// Returns a single match by ID with nested details.
pub async fn get_match(
    State(match_service): State<Arc<MatchService>>,
    Path((tournament_id, id)): Path<(Uuid, Uuid)>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<SuccessResponse<MatchDto>>, AppError> {
    use crate::api::dto::match_dto::{CommunityDto, CourtDto, PairDto, PlayerDto, RoundDto};

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.find_by_id_with_details(id, context).await?;

    // Get pair IDs from match entity
    let pair_a_id = match_.pair_a_id;
    let pair_b_id = match_.pair_b_id;

    // Convert pair details to PairDto
    let pair_a = match_.pair_a_details.zip(pair_a_id).map(|(pd, pair_id)| {
        let player_1 = Some(PlayerDto {
            id: pd.player1_id,
            name: pd.player1_name,
            community: Some(CommunityDto {
                id: pd.player1_community_id,
                name: pd.player1_community_name,
            }),
        });
        let player_2 = Some(PlayerDto {
            id: pd.player2_id,
            name: pd.player2_name,
            community: Some(CommunityDto {
                id: pd.player2_community_id,
                name: pd.player2_community_name,
            }),
        });
        let group = pd
            .group_id
            .zip(pd.group_name)
            .map(|(id, name)| GroupDto { id, name });
        PairDto {
            id: pair_id,
            player_1,
            player_2,
            group,
        }
    });

    let pair_b = match_.pair_b_details.zip(pair_b_id).map(|(pd, pair_id)| {
        let player_1 = Some(PlayerDto {
            id: pd.player1_id,
            name: pd.player1_name,
            community: Some(CommunityDto {
                id: pd.player1_community_id,
                name: pd.player1_community_name,
            }),
        });
        let player_2 = Some(PlayerDto {
            id: pd.player2_id,
            name: pd.player2_name,
            community: Some(CommunityDto {
                id: pd.player2_community_id,
                name: pd.player2_community_name,
            }),
        });
        let group = pd
            .group_id
            .zip(pd.group_name)
            .map(|(id, name)| GroupDto { id, name });
        PairDto {
            id: pair_id,
            player_1,
            player_2,
            group,
        }
    });

    let court = match_.court_name.map(|name| CourtDto {
        id: match_.court_id.unwrap_or_default(),
        name,
    });

    let match_dto = MatchDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: RoundDto {
            id: match_.round_id,
            name: match_.round_name,
        },
        pair_a,
        pair_b,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match retrieved successfully",
        match_dto,
    )))
}

/// POST /tournaments/{tournament_id}/matches
/// Protected — requires valid Bearer token.
/// Creates a new match.
pub async fn create_match(
    State(match_service): State<Arc<MatchService>>,
    Path(tournament_id): Path<Uuid>,
    Extension(claims): Extension<Claims>,
    Json(dto): Json<CreateMatchDto>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let next_match_slot = dto
        .next_match_slot
        .as_ref()
        .map(|s| NextMatchSlot::from_str(s).map_err(AppError::BadRequest))
        .transpose()?;

    let params = CreateMatchParams {
        round_id: dto.round_id,
        next_match_id: dto.next_match_id,
        next_match_slot,
        pair_a_id: dto.pair_a_id,
        pair_b_id: dto.pair_b_id,
        court_id: dto.court_id,
        points_to_win: dto.points_to_win,
        scheduled_at: dto.scheduled_at,
        shuttles_used: dto.shuttles_used,
    };

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.create(tournament_id, params, context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match created successfully",
        match_dto,
    )))
}

/// PATCH /tournaments/{tournament_id}/matches/:id
/// Protected — requires valid Bearer token.
/// Updates an existing match.
pub async fn update_match(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    Json(dto): Json<UpdateMatchDto>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let params = UpdateMatchParams {
        court_id: dto.court_id,
        scheduled_at: dto.scheduled_at,
        points_to_win: dto.points_to_win,
        shuttles_used: dto.shuttles_used,
    };

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.update(id, params, context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match updated successfully",
        match_dto,
    )))
}

/// POST /tournaments/{tournament_id}/matches/{id}/seed
/// Protected — requires valid Bearer token.
/// Seeds a match with pairs.
pub async fn seed_match(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    Json(dto): Json<SeedMatchDto>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let params = SeedMatchParams {
        pair_a_id: dto.pair_a_id,
        pair_b_id: dto.pair_b_id,
    };

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.seed(id, params, context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match seeded successfully",
        match_dto,
    )))
}

/// POST /tournaments/{tournament_id}/matches/:id/start
/// Protected — requires valid Bearer token.
/// Starts a match.
pub async fn start_match(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.start(id, context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match started successfully",
        match_dto,
    )))
}

/// POST /tournaments/{tournament_id}/matches/:id/complete
/// Protected — requires valid Bearer token.
/// Completes a match with a winner.
pub async fn complete_match(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    Json(dto): Json<CompleteMatchDto>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let params = CompleteMatchParams {
        winner_id: dto.winner_id,
        winner_score: dto.winner_score,
        loser_score: dto.loser_score,
        shuttles_used: dto.shuttles_used,
    };

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.complete(id, params, context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match completed successfully",
        match_dto,
    )))
}

/// POST /tournaments/{tournament_id}/matches/:id/walkover
/// Protected — requires valid Bearer token.
/// Records a walkover for a match.
pub async fn walkover_match(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    Json(dto): Json<WalkoverMatchDto>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    // Get the match to determine points_to_win for auto-scoring
    let match_ = match_service.find_by_id(id, context.clone()).await?;

    let points_to_win = match_.points_to_win.unwrap_or(21); // Default to 21 if not set

    let params = WalkoverMatchParams {
        winner_id: dto.winner_id,
        walkover_reason: dto.walkover_reason,
        winner_score: points_to_win,
        loser_score: 0,
        shuttles_used: dto.shuttles_used,
    };

    let match_ = match_service.walkover(id, params, context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Walkover recorded successfully",
        match_dto,
    )))
}

/// POST /tournaments/{tournament_id}/matches/{id}/correct-score
/// Protected — requires valid Bearer token.
/// Corrects the score of a completed match and re-triggers bracket/standings effects.
pub async fn correct_score_match(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
    Json(dto): Json<CorrectScoreDto>,
) -> Result<Json<SuccessResponse<CorrectedMatchDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let params = CorrectScoreParams {
        winner_id: dto.winner_id,
        winner_score: dto.winner_score,
        loser_score: dto.loser_score,
        shuttles_used: dto.shuttles_used,
    };

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let CorrectedMatch {
        match_,
        manual_prize_review_required,
    } = match_service.correct_score(id, params, context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match score corrected successfully",
        CorrectedMatchDto {
            match_: match_dto,
            manual_prize_review_required,
        },
    )))
}

/// POST /tournaments/{tournament_id}/brackets/generate
/// Protected — requires valid Bearer token with admin or superadmin role.
/// Generates an entire knockout bracket atomically.
pub async fn generate_bracket(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path(tournament_id): Path<Uuid>,
    Json(payload): Json<GenerateBracketDto>,
) -> Result<Json<crate::api::dto::match_dto::GeneratedBracketDto>, AppError> {
    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    // Convert DTO to service parameters
    let rounds: Vec<(String, i16, i16, i16)> = payload
        .rounds
        .into_iter()
        .map(|r| (r.name, r.sequence, r.match_count, r.points_to_win))
        .collect();

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let bracket_data = match_service
        .generate_bracket(
            tournament_id,
            payload.phase_id,
            rounds,
            payload.second_place_slots,
            payload.include_third_place_match,
            context,
        )
        .await?;

    // Convert service result to DTO
    let total_matches: i16 = bracket_data
        .iter()
        .map(|(_, _, _, matches)| matches.len() as i16)
        .sum();
    let rounds_created = bracket_data.len() as i16;

    let generated_rounds: Vec<crate::api::dto::match_dto::GeneratedRoundDto> = bracket_data
        .into_iter()
        .map(|(round_id, name, sequence, matches)| {
            let generated_matches: Vec<crate::api::dto::match_dto::GeneratedMatchDto> = matches
                .into_iter()
                .map(|(match_id, next_match_id, next_match_slot)| {
                    crate::api::dto::match_dto::GeneratedMatchDto {
                        id: match_id,
                        next_match_id,
                        next_match_slot,
                    }
                })
                .collect();

            crate::api::dto::match_dto::GeneratedRoundDto {
                id: round_id,
                name,
                sequence,
                matches: generated_matches,
            }
        })
        .collect();

    let result = crate::api::dto::match_dto::GeneratedBracketDto {
        phase_id: payload.phase_id,
        rounds_created,
        matches_created: total_matches,
        rounds: generated_rounds,
    };

    Ok(Json(result))
}

/// DELETE /tournaments/{tournament_id}/matches/{id}/seed/a
/// Protected — requires valid Bearer token.
/// Clears pair_a_id from a match.
pub async fn unseed_match_a(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.unseed_slot(id, 'a', context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match slot A unseeded successfully",
        match_dto,
    )))
}

/// DELETE /tournaments/{tournament_id}/matches/{id}/seed/b
/// Protected — requires valid Bearer token.
/// Clears pair_b_id from a match.
pub async fn unseed_match_b(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.unseed_slot(id, 'b', context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match slot B unseeded successfully",
        match_dto,
    )))
}

/// POST /tournaments/{tournament_id}/matches/{id}/reset
/// Protected — requires valid Bearer token.
/// Resets a match to pending status, clearing all results.
pub async fn reset_match(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.reset(id, context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match reset successfully",
        match_dto,
    )))
}

/// POST /tournaments/{tournament_id}/matches/{id}/clear-schedule
/// Protected — requires valid Bearer token.
/// Clears the schedule (scheduled_at and court_id) from a match.
pub async fn clear_schedule_match(
    State(match_service): State<Arc<MatchService>>,
    Extension(claims): Extension<Claims>,
    Path((tournament_id, id)): Path<(Uuid, String)>,
) -> Result<Json<SuccessResponse<MatchListDto>>, AppError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid UUID format".to_string()))?;

    let user_id = uuid::Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("Invalid user ID in token".to_string()))?;
    let is_superadmin = claims.roles.iter().any(|r| r == "superadmin");

    let context = MatchOperationContext {
        tournament_id,
        user_id: Some(user_id),
        is_superadmin,
    };

    let match_ = match_service.clear_schedule(id, context).await?;

    let match_dto = MatchListDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: match_.round_id,
        pair_a_id: match_.pair_a_id,
        pair_b_id: match_.pair_b_id,
        winner_id: match_.winner_id,
        loser_id: match_.loser_id,
        winner_score: match_.winner_score,
        loser_score: match_.loser_score,
        next_match_id: match_.next_match_id,
        next_match_slot: match_.next_match_slot.map(|s| s.as_str().to_string()),
        court_id: match_.court_id,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
        walkover_reason: match_.walkover_reason,
        player_a_id: match_.player_a_id,
        player_a2_id: match_.player_a2_id,
        player_b_id: match_.player_b_id,
        player_b2_id: match_.player_b2_id,
        community_a_id: match_.community_a_id,
        community_b_id: match_.community_b_id,
        created_at: match_.created_at,
        updated_at: match_.updated_at,
    };

    Ok(Json(SuccessResponse::new(
        "Match schedule cleared successfully",
        match_dto,
    )))
}
