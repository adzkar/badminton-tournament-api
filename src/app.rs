use axum::{
    http::{header, HeaderValue, Method},
    Router,
};
use sea_orm::DatabaseConnection;
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::api::middleware::rate_limit::distributed_rate_limit_middleware;
use crate::api::router;
use crate::config::{AppConfig, CorsOriginPolicy};
use crate::infrastructure::database::sea_community_repository::SeaCommunityRepository;
use crate::infrastructure::database::sea_court_repository::SeaCourtRepository;
use crate::infrastructure::database::sea_group_member_repository::SeaGroupMemberRepository;
use crate::infrastructure::database::sea_group_repository::SeaGroupRepository;
use crate::infrastructure::database::sea_group_standing_repository::SeaGroupStandingRepository;
use crate::infrastructure::database::sea_match_repository::SeaMatchRepository;
use crate::infrastructure::database::sea_phase_repository::SeaPhaseRepository;
use crate::infrastructure::database::sea_player_pair_repository::SeaPlayerPairRepository;
use crate::infrastructure::database::sea_player_registration_repository::SeaPlayerRegistrationRepository;
use crate::infrastructure::database::sea_player_repository::SeaPlayerRepository;
use crate::infrastructure::database::sea_prize_rank_repository::SeaPrizeRankRepository;
use crate::infrastructure::database::sea_role_repository::SeaRoleRepository;
use crate::infrastructure::database::sea_round_repository::SeaRoundRepository;
use crate::infrastructure::database::sea_second_place_ranking_repository::SeaSecondPlaceRankingRepository;
use crate::infrastructure::database::sea_tournament_prize_repository::SeaTournamentPrizeRepository;
use crate::infrastructure::database::sea_tournament_repository::SeaTournamentRepository;
use crate::infrastructure::database::sea_transaction_repository::SeaTransactionRepository;
use crate::infrastructure::database::sea_transaction_type_repository::SeaTransactionTypeRepository;
use crate::infrastructure::database::sea_user_repository::SeaUserRepository;
use crate::infrastructure::redis_rate_limiter::RedisRateLimiter;
use crate::services::auth_service::AuthService;
use crate::services::billing_service::BillingService;
use crate::services::community_service::CommunityService;
use crate::services::court_service::CourtService;
use crate::services::group_service::GroupService;
use crate::services::group_standing_service::GroupStandingService;
use crate::services::match_service::MatchService;
use crate::services::phase_service::PhaseService;
use crate::services::player_pair_service::PlayerPairService;
use crate::services::player_registration_service::PlayerRegistrationService;
use crate::services::player_service::PlayerService;
use crate::services::prize_rank_service::PrizeRankService;
use crate::services::round_service::RoundService;
use crate::services::second_place_ranking_service::SecondPlaceRankingService;
use crate::services::tournament_access_policy::TournamentAccessPolicy;
use crate::services::tournament_prize_service::TournamentPrizeService;
use crate::services::tournament_service::TournamentService;
use crate::services::transaction_service::TransactionService;

/// Build the application router with repositories, services, and security middleware wired in.
pub fn build_app(
    db: DatabaseConnection,
    config: AppConfig,
    rate_limiter: RedisRateLimiter,
) -> Router {
    let db_arc = Arc::new(db);
    let access_policy = Arc::new(TournamentAccessPolicy::new(db_arc.clone()));
    let user_repo = Arc::new(SeaUserRepository::new(db_arc.clone()));
    let role_repo = Arc::new(SeaRoleRepository::new(db_arc.clone()));
    let transaction_type_repo = Arc::new(SeaTransactionTypeRepository::new(db_arc.clone()));
    let tournament_repo = Arc::new(SeaTournamentRepository::new(db_arc.clone()));
    let community_repo = Arc::new(SeaCommunityRepository::new(db_arc.clone()));
    let court_repo = Arc::new(SeaCourtRepository::new(db_arc.clone()));
    let player_repo = Arc::new(SeaPlayerRepository::new(db_arc.clone()));
    let player_pair_repo = Arc::new(SeaPlayerPairRepository::new(db_arc.clone()));
    let player_registration_repo = Arc::new(SeaPlayerRegistrationRepository::new(db_arc.clone()));
    let group_repo = Arc::new(SeaGroupRepository::new(db_arc.clone()));
    let group_member_repo = Arc::new(SeaGroupMemberRepository::new(db_arc.clone()));
    let group_standing_repo = Arc::new(SeaGroupStandingRepository::new(db_arc.clone()));
    let match_repo = Arc::new(SeaMatchRepository::new(db_arc.clone()));
    let phase_repo = Arc::new(SeaPhaseRepository::new(db_arc.clone()));
    let round_repo = Arc::new(SeaRoundRepository::new(db_arc.clone()));
    let second_place_ranking_repo = Arc::new(SeaSecondPlaceRankingRepository::new(db_arc.clone()));
    let transaction_repo = Arc::new(SeaTransactionRepository::new(db_arc.clone()));
    let prize_rank_repo = Arc::new(SeaPrizeRankRepository::new(db_arc.clone()));
    let tournament_prize_repo = Arc::new(SeaTournamentPrizeRepository::new(db_arc.clone()));
    let auth_service = Arc::new(AuthService::new(
        user_repo.clone(),
        config.jwt_secret.clone(),
    ));
    let tournament_service = Arc::new(TournamentService::new(
        tournament_repo.clone(),
        access_policy.clone(),
    ));
    let community_service = Arc::new(CommunityService::new(
        community_repo.clone(),
        access_policy.clone(),
    ));
    let court_service = Arc::new(CourtService::new(court_repo.clone(), access_policy.clone()));
    let player_service = Arc::new(PlayerService::new(
        player_repo.clone(),
        community_repo.clone(),
        player_registration_repo.clone(),
        access_policy.clone(),
    ));
    let player_pair_service = Arc::new(PlayerPairService::new(
        player_pair_repo.clone(),
        player_repo.clone(),
        access_policy.clone(),
    ));
    let player_registration_service = Arc::new(PlayerRegistrationService::new(
        player_registration_repo,
        player_repo.clone(),
        access_policy.clone(),
    ));
    let group_service = Arc::new(GroupService::new(
        group_repo.clone(),
        group_member_repo.clone(),
        player_pair_repo.clone(),
        access_policy.clone(),
    ));
    let phase_service = Arc::new(PhaseService::new(phase_repo.clone(), access_policy.clone()));
    let round_service = Arc::new(RoundService::new(
        round_repo,
        phase_repo.clone(),
        access_policy.clone(),
    ));
    let group_standing_service = Arc::new(GroupStandingService::new(
        group_standing_repo.clone(),
        group_repo.clone(),
        access_policy.clone(),
    ));
    let match_service = Arc::new(MatchService::new(
        match_repo.clone(),
        player_pair_repo.clone(),
        court_repo,
        group_member_repo.clone(),
        access_policy.clone(),
    ));
    let second_place_ranking_service = Arc::new(SecondPlaceRankingService::new(
        second_place_ranking_repo,
        group_standing_repo,
        phase_repo.clone(),
        access_policy.clone(),
    ));
    let transaction_service = Arc::new(TransactionService::new(
        transaction_repo.clone(),
        player_repo.clone(),
        transaction_type_repo.clone(),
        community_repo.clone(),
        access_policy.clone(),
    ));
    let billing_service = Arc::new(BillingService::new(
        transaction_repo,
        player_repo.clone(),
        community_repo.clone(),
        transaction_type_repo.clone(),
        access_policy.clone(),
        tournament_service.clone(),
        match_repo.clone(),
    ));
    let tournament_prize_service = Arc::new(TournamentPrizeService::new(
        tournament_prize_repo.clone(),
        access_policy.clone(),
    ));
    let prize_rank_service = Arc::new(PrizeRankService::new(
        prize_rank_repo,
        tournament_prize_repo,
        player_pair_repo.clone(),
        billing_service.clone(),
        access_policy,
    ));

    let player_registration_state =
        crate::api::handlers::player_registration_handler::PlayerRegistrationState {
            registration_service: player_registration_service.clone(),
            player_repo: player_repo.clone(),
            community_repo: community_repo.clone(),
            tournament_repo: tournament_repo.clone(),
        };
    let public_state = crate::api::handlers::public_handler::PublicState {
        tournament_service: tournament_service.clone(),
        community_service: community_service.clone(),
        court_service: court_service.clone(),
        player_service: player_service.clone(),
        player_pair_service: player_pair_service.clone(),
        group_service: group_service.clone(),
        phase_service: phase_service.clone(),
        round_service: round_service.clone(),
        match_service: match_service.clone(),
        group_standing_service: group_standing_service.clone(),
        second_place_ranking_service: second_place_ranking_service.clone(),
        registration_service: player_registration_service,
        player_repo,
        phase_repo,
        community_repo,
        tournament_repo,
    };

    Router::new()
        .merge(router::health_routes(db_arc.clone()))
        .merge(router::auth_routes(auth_service.clone()))
        .merge(router::public_routes(public_state))
        .merge(router::user_routes(user_repo, auth_service.clone()))
        .merge(router::role_routes(role_repo, auth_service.clone()))
        .merge(router::transaction_type_routes(
            transaction_type_repo,
            auth_service.clone(),
        ))
        .merge(router::tournament_routes(
            tournament_service,
            auth_service.clone(),
        ))
        .merge(router::community_routes(
            community_service,
            auth_service.clone(),
        ))
        .merge(router::court_routes(court_service, auth_service.clone()))
        .merge(router::group_routes(group_service, auth_service.clone()))
        .merge(router::phase_routes(phase_service, auth_service.clone()))
        .merge(router::round_routes(round_service, auth_service.clone()))
        .merge(router::player_routes(player_service, auth_service.clone()))
        .merge(router::player_pair_routes(
            player_pair_service,
            auth_service.clone(),
        ))
        .merge(router::player_registration_routes(
            player_registration_state,
            auth_service.clone(),
        ))
        .merge(router::match_routes(match_service, auth_service.clone()))
        .merge(router::group_standing_routes(
            group_standing_service,
            auth_service.clone(),
        ))
        .merge(router::second_place_ranking_routes(
            second_place_ranking_service,
            auth_service.clone(),
        ))
        .merge(router::transaction_routes(
            transaction_service,
            auth_service.clone(),
        ))
        .merge(router::prize_rank_routes(
            prize_rank_service,
            auth_service.clone(),
        ))
        .merge(router::tournament_prize_routes(
            tournament_prize_service,
            auth_service.clone(),
        ))
        .merge(router::billing_routes(billing_service, auth_service))
        .layer(axum::middleware::from_fn_with_state(
            rate_limiter,
            distributed_rate_limit_middleware,
        ))
        .layer(cors_layer(&config.cors))
}

fn cors_layer(config: &crate::config::CorsConfig) -> CorsLayer {
    let layer = CorsLayer::new()
        .allow_credentials(false)
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
        .expose_headers([header::RETRY_AFTER])
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .max_age(Duration::from_secs(60 * 60));

    match &config.origins {
        CorsOriginPolicy::DenyAll => {
            layer.allow_origin(AllowOrigin::list(Vec::<HeaderValue>::new()))
        }
        CorsOriginPolicy::AllowAny => layer.allow_origin(AllowOrigin::any()),
        CorsOriginPolicy::AllowList(origins) => {
            let origins: Vec<HeaderValue> = origins
                .iter()
                .map(|origin| {
                    HeaderValue::from_str(origin)
                        .expect("validated CORS origin should be a header value")
                })
                .collect();
            layer.allow_origin(AllowOrigin::list(origins))
        }
    }
}
