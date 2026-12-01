use axum::{routing::get, Router};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

mod api;
mod config;
mod domain;
mod error;
mod infrastructure;
mod services;

use api::router;
use config::AppConfig;
use infrastructure::database::sea_community_repository::SeaCommunityRepository;
use infrastructure::database::sea_court_repository::SeaCourtRepository;
use infrastructure::database::sea_group_member_repository::SeaGroupMemberRepository;
use infrastructure::database::sea_group_repository::SeaGroupRepository;
use infrastructure::database::sea_group_standing_repository::SeaGroupStandingRepository;
use infrastructure::database::sea_match_repository::SeaMatchRepository;
use infrastructure::database::sea_phase_repository::SeaPhaseRepository;
use infrastructure::database::sea_player_pair_repository::SeaPlayerPairRepository;
use infrastructure::database::sea_player_registration_repository::SeaPlayerRegistrationRepository;
use infrastructure::database::sea_player_repository::SeaPlayerRepository;
use infrastructure::database::sea_prize_rank_repository::SeaPrizeRankRepository;
use infrastructure::database::sea_role_repository::SeaRoleRepository;
use infrastructure::database::sea_round_repository::SeaRoundRepository;
use infrastructure::database::sea_second_place_ranking_repository::SeaSecondPlaceRankingRepository;
use infrastructure::database::sea_tournament_repository::SeaTournamentRepository;
use infrastructure::database::sea_transaction_repository::SeaTransactionRepository;
use infrastructure::database::sea_transaction_type_repository::SeaTransactionTypeRepository;
use infrastructure::database::sea_user_repository::SeaUserRepository;
use services::auth_service::AuthService;
use services::billing_service::BillingService;
use services::community_service::CommunityService;
use services::court_service::CourtService;
use services::group_service::GroupService;
use services::group_standing_service::GroupStandingService;
use services::match_service::MatchService;
use services::phase_service::PhaseService;
use services::player_pair_service::PlayerPairService;
use services::player_registration_service::PlayerRegistrationService;
use services::player_service::PlayerService;
use services::prize_rank_service::PrizeRankService;
use services::round_service::RoundService;
use services::second_place_ranking_service::SecondPlaceRankingService;
use services::tournament_service::TournamentService;
use services::transaction_service::TransactionService;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Tracing
    tracing_subscriber::fmt::init();

    // 2. Config
    let config = AppConfig::from_env()?;
    let database_target = config.redacted_database_url();

    // 3. Database
    let db = sea_orm::Database::connect(&config.database_url)
        .await
        .map_err(|e| {
            tracing::error!(
                "❌ Failed to connect to database at {}: {}",
                database_target,
                e
            );
            e
        })?;

    // Verify database connection
    db.ping().await.map_err(|e| {
        tracing::error!("❌ Database ping failed: {}", e);
        e
    })?;
    tracing::info!("✅ Database connection established successfully");

    // 4. Services
    let db_arc = Arc::new(db);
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
    let auth_service = Arc::new(AuthService::new(
        user_repo.clone(),
        config.jwt_secret.clone(),
    ));
    let tournament_service = Arc::new(TournamentService::new(tournament_repo.clone()));
    let community_service = Arc::new(CommunityService::new(community_repo.clone()));
    let court_service = Arc::new(CourtService::new(court_repo));
    let player_service = Arc::new(PlayerService::new(
        player_repo.clone(),
        community_repo.clone(),
        player_registration_repo.clone(),
    ));
    let player_pair_service = Arc::new(PlayerPairService::new(player_pair_repo.clone()));
    let player_registration_service = Arc::new(PlayerRegistrationService::new(
        player_registration_repo,
        player_repo.clone(),
    ));
    let group_service = Arc::new(GroupService::new(
        group_repo.clone(),
        group_member_repo.clone(),
        player_pair_repo.clone(),
    ));
    let phase_service = Arc::new(PhaseService::new(phase_repo.clone()));
    let round_service = Arc::new(RoundService::new(round_repo, phase_repo.clone()));
    let group_standing_service = Arc::new(GroupStandingService::new(
        group_standing_repo.clone(),
        group_repo.clone(),
        match_repo.clone(),
    ));
    let match_service = Arc::new(MatchService::new(
        match_repo.clone(),
        player_pair_repo.clone(),
        Some(group_member_repo.clone()),
        Some(group_standing_service.clone()),
    ));
    let second_place_ranking_service = Arc::new(SecondPlaceRankingService::new(
        second_place_ranking_repo,
        group_standing_repo,
        phase_repo,
    ));
    let transaction_service = Arc::new(TransactionService::new(
        transaction_repo.clone(),
        player_repo.clone(),
        transaction_type_repo.clone(),
        community_repo.clone(),
    ));
    let prize_rank_service = Arc::new(PrizeRankService::new(
        prize_rank_repo,
        player_pair_repo.clone(),
    ));
    let billing_service = Arc::new(BillingService::new(
        transaction_repo.clone(),
        player_repo.clone(),
        community_repo.clone(),
        transaction_type_repo.clone(),
        tournament_service.clone(),
        match_repo.clone(),
    ));

    // 5. Router
    let player_registration_state =
        api::handlers::player_registration_handler::PlayerRegistrationState {
            registration_service: player_registration_service,
            player_repo: player_repo.clone(),
            community_repo: community_repo.clone(),
            tournament_repo: tournament_repo.clone(),
        };

    let app = Router::new()
        .merge(router::auth_routes(auth_service.clone()))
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
        .merge(router::player_routes(
            player_service.clone(),
            auth_service.clone(),
        ))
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
        .merge(router::billing_routes(billing_service, auth_service))
        .layer(CorsLayer::permissive().allow_origin(Any))
        .route(
            "/health",
            get(|| async { axum::Json(serde_json::json!({ "status": "ok" })) }),
        );

    // 6. Server
    let bind_address = format!("{}:{}", config.host, config.port);
    tracing::info!("🚀 Badminton Tournament API listening on {}", bind_address);
    let listener = tokio::net::TcpListener::bind(&bind_address).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
