use axum::{
    extract::{Path, Query, State},
    Json,
};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::community_dto::{CommunityQueryParams, CommunitySummaryDto};
use crate::api::dto::court_dto::CourtQueryParams;
use crate::api::dto::group_dto::GroupQueryParams;
use crate::api::dto::match_dto::{
    CommunityDto, CourtDto, GroupDto as MatchGroupDto, MatchQueryParams, PairDto,
    PlayerDto as MatchPlayerDto, RoundDto as MatchRoundDto,
};
use crate::api::dto::phase_dto::PhaseQueryParams;
use crate::api::dto::player_dto::PlayerQueryParams;
use crate::api::dto::player_pair_dto::PlayerPairQueryParams;
use crate::api::dto::player_registration_dto::{
    RegisterPlayerDto, RegistrationStatusDto, TournamentPlayerDetailDto,
};
use crate::api::dto::public_dto::{
    PublicAllGroupStandingsDto, PublicCommunityDto, PublicCourtDto, PublicGroupDto,
    PublicGroupMemberDto, PublicGroupPlayerDto, PublicGroupStandingDto, PublicMatchDto,
    PublicPairPlayerDto, PublicPhaseDto, PublicPlayerDto, PublicPlayerPairDto,
    PublicRankingPlayerDto, PublicRegistrationDto, PublicRoundDto, PublicRoundPhaseDto,
    PublicSecondPlaceRankingDto, PublicTournamentDto,
};
use crate::api::dto::response_dto::{ListResponse, SuccessResponse};
use crate::api::dto::round_dto::RoundQueryParams;
use crate::domain::models::match_model::{MatchStatus, MatchWithDetails, PairDetails};
use crate::domain::models::player_pair::PlayerPairWithPlayers;
use crate::domain::repositories::community_repository::CommunityRepository;
use crate::domain::repositories::match_repository::MatchListParams;
use crate::domain::repositories::phase_repository::PhaseRepository;
use crate::domain::repositories::player_repository::PlayerRepository;
use crate::domain::repositories::tournament_repository::TournamentRepository;
use crate::error::{AppError, OptionalJsonExtractor};
use crate::services::community_service::CommunityService;
use crate::services::court_service::CourtService;
use crate::services::group_service::GroupService;
use crate::services::group_standing_service::GroupStandingService;
use crate::services::match_service::MatchService;
use crate::services::phase_service::PhaseService;
use crate::services::player_pair_service::PlayerPairService;
use crate::services::player_registration_service::PlayerRegistrationService;
use crate::services::player_service::PlayerService;
use crate::services::round_service::RoundService;
use crate::services::second_place_ranking_service::SecondPlaceRankingService;
use crate::services::tournament_service::TournamentService;

/// Services and repositories exposed through the deliberate unauthenticated viewer/QR surface.
#[derive(Clone)]
pub struct PublicState {
    pub tournament_service: Arc<TournamentService>,
    pub community_service: Arc<CommunityService>,
    pub court_service: Arc<CourtService>,
    pub player_service: Arc<PlayerService>,
    pub player_pair_service: Arc<PlayerPairService>,
    pub group_service: Arc<GroupService>,
    pub phase_service: Arc<PhaseService>,
    pub round_service: Arc<RoundService>,
    pub match_service: Arc<MatchService>,
    pub group_standing_service: Arc<GroupStandingService>,
    pub second_place_ranking_service: Arc<SecondPlaceRankingService>,
    pub registration_service: Arc<PlayerRegistrationService>,
    pub player_repo: Arc<dyn PlayerRepository>,
    pub phase_repo: Arc<dyn PhaseRepository>,
    pub community_repo: Arc<dyn CommunityRepository>,
    pub tournament_repo: Arc<dyn TournamentRepository>,
}

async fn require_active_tournament(
    state: &PublicState,
    tournament_id: Uuid,
) -> Result<(), AppError> {
    state.tournament_repo.find_by_id(tournament_id).await?;
    Ok(())
}

fn pair_details_to_dto(pair_id: Uuid, details: PairDetails) -> PairDto {
    let group = match (details.group_id, details.group_name) {
        (Some(id), Some(name)) => Some(MatchGroupDto { id, name }),
        _ => None,
    };

    PairDto {
        id: pair_id,
        player_1: Some(MatchPlayerDto {
            id: details.player1_id,
            name: details.player1_name,
            community: Some(CommunityDto {
                id: details.player1_community_id,
                name: details.player1_community_name,
            }),
        }),
        player_2: Some(MatchPlayerDto {
            id: details.player2_id,
            name: details.player2_name,
            community: Some(CommunityDto {
                id: details.player2_community_id,
                name: details.player2_community_name,
            }),
        }),
        group,
    }
}

fn public_match_dto(match_: MatchWithDetails) -> PublicMatchDto {
    let pair_a = match (match_.pair_a_id, match_.pair_a_details) {
        (Some(pair_id), Some(details)) => Some(pair_details_to_dto(pair_id, details)),
        _ => None,
    };
    let pair_b = match (match_.pair_b_id, match_.pair_b_details) {
        (Some(pair_id), Some(details)) => Some(pair_details_to_dto(pair_id, details)),
        _ => None,
    };
    let court = match (match_.court_id, match_.court_name) {
        (Some(id), Some(name)) => Some(CourtDto { id, name }),
        _ => None,
    };

    PublicMatchDto {
        id: match_.id,
        tournament_id: match_.tournament_id,
        round_id: MatchRoundDto {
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
        next_match_slot: match_.next_match_slot.map(|slot| slot.as_str().to_string()),
        court,
        points_to_win: match_.points_to_win,
        shuttles_used: match_.shuttles_used,
        scheduled_at: match_.scheduled_at,
        started_at: match_.started_at,
        completed_at: match_.completed_at,
        status: match_.status.as_str().to_string(),
    }
}

fn public_player_pair_dto(pair: PlayerPairWithPlayers) -> PublicPlayerPairDto {
    PublicPlayerPairDto {
        id: pair.id,
        tournament_id: pair.tournament_id,
        player1: PublicPairPlayerDto {
            id: pair.player1_id,
            name: pair.player1_name,
            community: CommunitySummaryDto {
                id: pair.player1_community_id,
                name: pair.player1_community_name,
            },
        },
        player2: PublicPairPlayerDto {
            id: pair.player2_id,
            name: pair.player2_name,
            community: CommunitySummaryDto {
                id: pair.player2_community_id,
                name: pair.player2_community_name,
            },
        },
        status: pair.status,
    }
}

/// GET /public/tournaments/{tournament_id}
/// Return the minimized tournament detail needed by the public viewer.
pub async fn get_tournament(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
) -> Result<Json<SuccessResponse<PublicTournamentDto>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let tournament = state
        .tournament_service
        .find_public_by_id(tournament_id)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Tournament retrieved successfully",
        tournament,
    )))
}

/// GET /public/tournaments/{tournament_id}/communities
/// List active communities for the public viewer.
pub async fn list_communities(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<CommunityQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PublicCommunityDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let communities = state
        .community_service
        .list_public(
            tournament_id,
            params.page,
            params.page_size,
            params.search.clone(),
        )
        .await?;
    let total = state
        .community_service
        .count_public(tournament_id, params.search.as_deref())
        .await?;

    let items = communities
        .into_iter()
        .map(|community| PublicCommunityDto {
            id: community.id,
            name: community.name,
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Communities retrieved successfully",
        ListResponse::new(
            items,
            total as i64,
            params.page as i64,
            params.page_size as i64,
        ),
    )))
}

/// GET /public/tournaments/{tournament_id}/courts
/// List active courts for the public viewer.
pub async fn list_courts(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<CourtQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PublicCourtDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let courts = state
        .court_service
        .list_public(
            tournament_id,
            params.page,
            params.page_size,
            params.search.clone(),
        )
        .await?;
    let total = state
        .court_service
        .count_public(tournament_id, params.search.as_deref())
        .await?;

    let items = courts
        .into_iter()
        .map(|court| PublicCourtDto {
            id: court.id,
            name: court.name,
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Courts retrieved successfully",
        ListResponse::new(
            items,
            total as i64,
            params.page as i64,
            params.page_size as i64,
        ),
    )))
}

/// GET /public/tournaments/{tournament_id}/players
/// List active players without phone numbers or administrative metadata.
pub async fn list_players(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<PlayerQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PublicPlayerDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let players = state
        .player_service
        .list_public(
            tournament_id,
            params.page,
            params.page_size,
            params.search.clone(),
            params.community_id,
        )
        .await?;
    let total = state
        .player_service
        .count_public(tournament_id, params.search.clone(), params.community_id)
        .await?;

    let items = players
        .into_iter()
        .map(|player| PublicPlayerDto {
            id: player.id,
            tournament_id: player.tournament_id,
            community: player.community,
            name: player.name,
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Players retrieved successfully",
        ListResponse::new(
            items,
            total as i64,
            params.page as i64,
            params.page_size as i64,
        ),
    )))
}

/// GET /public/tournaments/{tournament_id}/player-pairs
/// List active player pairs without administrative notes or metadata.
pub async fn list_player_pairs(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<PlayerPairQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PublicPlayerPairDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let pairs = state
        .player_pair_service
        .list_public_with_players(
            tournament_id,
            params.page,
            params.page_size,
            params.search.clone(),
            params.community_id,
        )
        .await?;
    let total = state
        .player_pair_service
        .count_public(tournament_id, params.search.as_deref(), params.community_id)
        .await?;

    let items = pairs.into_iter().map(public_player_pair_dto).collect();

    Ok(Json(SuccessResponse::new(
        "Player pairs retrieved successfully",
        ListResponse::new(
            items,
            total as i64,
            params.page as i64,
            params.page_size as i64,
        ),
    )))
}

/// GET /public/tournaments/{tournament_id}/groups
/// List active groups and their public members.
pub async fn list_groups(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<GroupQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PublicGroupDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let groups = state
        .group_service
        .list_public_with_enrichment(
            tournament_id,
            params.page,
            params.page_size,
            params.search.clone(),
        )
        .await?;
    let total = state
        .group_service
        .count_public(tournament_id, params.search)
        .await?;

    let items = groups
        .into_iter()
        .map(|(group, members)| PublicGroupDto {
            id: group.id,
            name: group.name,
            members: members
                .into_iter()
                .map(|member| PublicGroupMemberDto {
                    id: member.id,
                    pair_id: member.pair_id,
                    player1: PublicGroupPlayerDto {
                        id: member.player1.id,
                        name: member.player1.name,
                        community: member.player1_community,
                    },
                    player2: PublicGroupPlayerDto {
                        id: member.player2.id,
                        name: member.player2.name,
                        community: member.player2_community,
                    },
                })
                .collect(),
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Groups retrieved successfully",
        ListResponse::new(
            items,
            total as i64,
            params.page as i64,
            params.page_size as i64,
        ),
    )))
}

/// GET /public/tournaments/{tournament_id}/phases
/// List active phases for the public viewer.
pub async fn list_phases(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<PhaseQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PublicPhaseDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let phases = state
        .phase_service
        .list_public(
            tournament_id,
            params.page,
            params.page_size,
            params.search.clone(),
        )
        .await?;
    let total = state
        .phase_service
        .count_public(tournament_id, params.search)
        .await?;

    let items = phases
        .into_iter()
        .map(|phase| PublicPhaseDto {
            id: phase.id,
            name: phase.name,
            sequence: phase.sequence,
            phase_type: phase.phase_type,
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Phases retrieved successfully",
        ListResponse::new(
            items,
            total as i64,
            params.page as i64,
            params.page_size as i64,
        ),
    )))
}

/// GET /public/phases/{phase_id}/rounds
/// List active rounds for the public viewer.
pub async fn list_rounds(
    State(state): State<PublicState>,
    Path(phase_id): Path<Uuid>,
    Query(params): Query<RoundQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PublicRoundDto>>>, AppError> {
    let phase = state.phase_repo.find_by_id(phase_id).await?;
    require_active_tournament(&state, phase.tournament_id).await?;
    let rounds = state
        .round_service
        .list_public_with_phase(
            phase_id,
            params.page,
            params.page_size,
            params.search.clone(),
        )
        .await?;
    let total = state
        .round_service
        .count_public(phase_id, params.search)
        .await?;

    let items = rounds
        .into_iter()
        .map(|round| PublicRoundDto {
            id: round.id,
            phase: PublicRoundPhaseDto {
                id: round.phase_id,
                name: round.phase_name,
            },
            name: round.name,
            sequence: round.sequence,
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Rounds retrieved successfully",
        ListResponse::new(
            items,
            total as i64,
            params.page as i64,
            params.page_size as i64,
        ),
    )))
}

fn match_list_params(
    tournament_id: Uuid,
    params: &MatchQueryParams,
) -> Result<MatchListParams, AppError> {
    let status = match params.status.as_ref() {
        Some(status) => Some(MatchStatus::from_str(status).map_err(AppError::BadRequest)?),
        None => None,
    };

    Ok(MatchListParams {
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
        exclude_deleted_related: true,
    })
}

/// GET /public/tournaments/{tournament_id}/matches
/// List matches and scores needed by the public schedule.
pub async fn list_matches(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
    Query(params): Query<MatchQueryParams>,
) -> Result<Json<SuccessResponse<ListResponse<PublicMatchDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let list_params = match_list_params(tournament_id, &params)?;
    let matches = state
        .match_service
        .list_public_with_details(list_params.clone())
        .await?;
    let total = state.match_service.count_public(list_params).await?;

    let items = matches.into_iter().map(public_match_dto).collect();

    Ok(Json(SuccessResponse::new(
        "Matches retrieved successfully",
        ListResponse::new(
            items,
            total as i64,
            params.page as i64,
            params.page_size as i64,
        ),
    )))
}

/// GET /public/tournaments/{tournament_id}/matches/{id}
/// Return one match needed by the public schedule.
pub async fn get_match(
    State(state): State<PublicState>,
    Path((tournament_id, id)): Path<(Uuid, Uuid)>,
) -> Result<Json<SuccessResponse<PublicMatchDto>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let match_ = state
        .match_service
        .find_public_by_id_with_details(id, tournament_id)
        .await?;

    Ok(Json(SuccessResponse::new(
        "Match retrieved successfully",
        public_match_dto(match_),
    )))
}

/// GET /public/tournaments/{tournament_id}/groups/standings
/// List standings for all active groups in a tournament.
pub async fn list_all_group_standings(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
) -> Result<Json<SuccessResponse<Vec<PublicAllGroupStandingsDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let groups_with_standings = state
        .group_standing_service
        .list_public_all_by_tournament(tournament_id)
        .await?;

    let items = groups_with_standings
        .into_iter()
        .map(|(group, standings)| PublicAllGroupStandingsDto {
            group_id: group.id,
            group_name: group.name,
            standings: standings
                .into_iter()
                .map(|standing| PublicGroupStandingDto {
                    id: standing.id,
                    group_id: standing.group_id,
                    pair_id: standing.pair_id,
                    matches_played: standing.matches_played,
                    wins: standing.wins,
                    losses: standing.losses,
                    pf: standing.pf,
                    pa: standing.pa,
                    pd: standing.pd,
                    position: standing.position,
                    tiebreak_method: standing
                        .tiebreak_method
                        .map(|method| method.as_str().to_string()),
                })
                .collect(),
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "All group standings retrieved successfully",
        items,
    )))
}

/// GET /public/tournaments/{tournament_id}/groups/{group_id}/standings
/// List minimized standings for one group intentionally exposed to public viewers.
pub async fn list_group_standings(
    State(state): State<PublicState>,
    Path((tournament_id, group_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<SuccessResponse<Vec<PublicGroupStandingDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let standings = state
        .group_standing_service
        .list_public_by_group(group_id, tournament_id)
        .await?;

    let items = standings
        .into_iter()
        .map(|standing| PublicGroupStandingDto {
            id: standing.id,
            group_id: standing.group_id,
            pair_id: standing.pair_id,
            matches_played: standing.matches_played,
            wins: standing.wins,
            losses: standing.losses,
            pf: standing.pf,
            pa: standing.pa,
            pd: standing.pd,
            position: standing.position,
            tiebreak_method: standing
                .tiebreak_method
                .map(|method| method.as_str().to_string()),
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Group standings retrieved successfully",
        items,
    )))
}

/// GET /public/tournaments/{tournament_id}/second-place-rankings
/// List minimized second-place rankings intentionally exposed to public viewers.
pub async fn list_second_place_rankings(
    State(state): State<PublicState>,
    Path(tournament_id): Path<Uuid>,
) -> Result<Json<SuccessResponse<Vec<PublicSecondPlaceRankingDto>>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let rankings = state
        .second_place_ranking_service
        .list_public_by_tournament(tournament_id)
        .await?;

    let items = rankings
        .into_iter()
        .map(|ranking| PublicSecondPlaceRankingDto {
            pair_id: ranking.pair_id,
            group_id: ranking.group_id,
            group_name: ranking.group_name,
            rank: ranking.rank,
            advancement: ranking
                .advancement
                .map(|advancement| advancement.as_str().to_string()),
            player1: PublicRankingPlayerDto {
                id: ranking.player1.id,
                name: ranking.player1.name,
                community: ranking.player1.community,
            },
            player2: PublicRankingPlayerDto {
                id: ranking.player2.id,
                name: ranking.player2.name,
                community: ranking.player2.community,
            },
        })
        .collect();

    Ok(Json(SuccessResponse::new(
        "Second place rankings retrieved successfully",
        items,
    )))
}

/// GET /public/tournaments/{tournament_id}/player-registrations/{player_id}
/// Return the minimized player detail needed by the QR check-in flow.
pub async fn get_tournament_player(
    State(state): State<PublicState>,
    Path((tournament_id, player_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<SuccessResponse<TournamentPlayerDetailDto>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let tournament = state.tournament_repo.find_by_id(tournament_id).await?;
    let player = state.player_repo.find_by_id(player_id).await?;

    if player.tournament_id != tournament_id {
        return Err(AppError::PlayerNotFound(player_id));
    }

    let registration = state
        .registration_service
        .find_by_tournament_and_player(tournament_id, player_id)
        .await?;
    let community = state
        .community_repo
        .find_by_id(player.community_id)
        .await
        .ok()
        .map(|community| community.name);
    let registration_status = if let Some(registration) = registration {
        RegistrationStatusDto {
            registered: true,
            registered_at: Some(registration.registered_at),
        }
    } else {
        RegistrationStatusDto {
            registered: false,
            registered_at: None,
        }
    };

    Ok(Json(SuccessResponse::new(
        "Player retrieved successfully",
        TournamentPlayerDetailDto {
            id: player.id,
            name: player.name,
            community,
            tournament: crate::api::dto::player_registration_dto::TournamentInfoDto {
                id: tournament.id,
                name: tournament.name,
            },
            registration: registration_status,
        },
    )))
}

/// POST /public/tournaments/{tournament_id}/player-registrations/{player_id}/register
/// Register a player through the public QR flow; public scans are always attributed to the player.
pub async fn register_player(
    State(state): State<PublicState>,
    Path((tournament_id, player_id)): Path<(Uuid, Uuid)>,
    OptionalJsonExtractor(dto): OptionalJsonExtractor<RegisterPlayerDto>,
) -> Result<Json<SuccessResponse<PublicRegistrationDto>>, AppError> {
    require_active_tournament(&state, tournament_id).await?;
    let registration = state
        .registration_service
        .register(
            tournament_id,
            player_id,
            crate::domain::models::player_registration::RegisteredBy::Player,
            dto.device_info,
        )
        .await?;

    Ok(Json(SuccessResponse::new(
        "Player registered successfully",
        PublicRegistrationDto {
            player_id: registration.player_id,
            tournament_id: registration.tournament_id,
            registered_at: registration.registered_at,
        },
    )))
}
