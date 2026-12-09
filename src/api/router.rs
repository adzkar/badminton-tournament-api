use super::handlers::auth_handler;
use super::handlers::billing_handler;
use super::handlers::community_handler;
use super::handlers::court_handler;
use super::handlers::group_handler;
use super::handlers::group_standing_handler;
use super::handlers::health_handler;
use super::handlers::match_handler;
use super::handlers::phase_handler;
use super::handlers::player_handler;
use super::handlers::player_pair_handler::{PlayerPairState, *};
use super::handlers::player_registration_handler::{PlayerRegistrationState, *};
use super::handlers::prize_rank_handler;
use super::handlers::public_handler::{self, PublicState};
use super::handlers::role_handler;
use super::handlers::round_handler;
use super::handlers::second_place_ranking_handler;
use super::handlers::tournament_handler;
use super::handlers::tournament_prize_handler;
use super::handlers::transaction_handler;
use super::handlers::transaction_type_handler;
use super::handlers::user_handler;
use super::middleware::auth::auth_middleware;
use super::middleware::rbac::{require_admin_or_superadmin, require_superadmin};
use crate::domain::repositories::role_repository::RoleRepository;
use crate::domain::repositories::transaction_type_repository::TransactionTypeRepository;
use crate::domain::repositories::user_repository::UserRepository;
use crate::services::auth_service::AuthService;
use crate::services::billing_service::BillingService;
use crate::services::community_service::CommunityService;
use crate::services::court_service::CourtService;
use crate::services::group_service::GroupService;
use crate::services::group_standing_service::GroupStandingService;
use crate::services::match_service::MatchService;
use crate::services::phase_service::PhaseService;
use crate::services::player_pair_service::PlayerPairService;
use crate::services::player_service::PlayerService;
use crate::services::prize_rank_service::PrizeRankService;
use crate::services::round_service::RoundService;
use crate::services::second_place_ranking_service::SecondPlaceRankingService;
use crate::services::tournament_prize_service::TournamentPrizeService;
use crate::services::tournament_service::TournamentService;
use crate::services::transaction_service::TransactionService;
use axum::{
    routing::{delete, get, patch, post, put},
    Router,
};
use sea_orm::DatabaseConnection;
use std::sync::Arc;

pub fn auth_routes(auth_service: Arc<AuthService>) -> Router {
    let public_routes = Router::new()
        .route(
            "/",
            get(|| async {
                axum::Json(serde_json::json!({ "message": "Badminton Tournament API" }))
            }),
        )
        .route("/auth/login", post(auth_handler::login))
        .route("/auth/register", post(auth_handler::register))
        .route("/auth/logout", post(auth_handler::logout))
        .with_state(auth_service.clone());

    let protected_routes = Router::new()
        .route("/auth/profile", get(auth_handler::profile))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ))
        .with_state(auth_service);

    public_routes.merge(protected_routes)
}

/// Create the intentionally unauthenticated operational health endpoints.
pub fn health_routes(db: Arc<DatabaseConnection>) -> Router {
    Router::new()
        .route("/health", get(health_handler::liveness))
        .route("/health/live", get(health_handler::liveness))
        .route("/health/ready", get(health_handler::readiness))
        .with_state(db)
}

/// Deliberately unauthenticated viewer and QR endpoints.
///
/// Every route in this router returns a minimized public representation. Administrative reads
/// and all mutations remain on the unprefixed protected routers.
pub fn public_routes(state: PublicState) -> Router {
    Router::new()
        .route(
            "/public/tournaments/{tournament_id}",
            get(public_handler::get_tournament),
        )
        .route(
            "/public/tournaments/{tournament_id}/communities",
            get(public_handler::list_communities),
        )
        .route(
            "/public/tournaments/{tournament_id}/courts",
            get(public_handler::list_courts),
        )
        .route(
            "/public/tournaments/{tournament_id}/players",
            get(public_handler::list_players),
        )
        .route(
            "/public/tournaments/{tournament_id}/player-pairs",
            get(public_handler::list_player_pairs),
        )
        .route(
            "/public/tournaments/{tournament_id}/groups",
            get(public_handler::list_groups),
        )
        .route(
            "/public/tournaments/{tournament_id}/phases",
            get(public_handler::list_phases),
        )
        .route(
            "/public/phases/{phase_id}/rounds",
            get(public_handler::list_rounds),
        )
        .route(
            "/public/tournaments/{tournament_id}/matches",
            get(public_handler::list_matches),
        )
        .route(
            "/public/tournaments/{tournament_id}/matches/{id}",
            get(public_handler::get_match),
        )
        .route(
            "/public/tournaments/{tournament_id}/groups/{group_id}/standings",
            get(public_handler::list_group_standings),
        )
        .route(
            "/public/tournaments/{tournament_id}/groups/standings",
            get(public_handler::list_all_group_standings),
        )
        .route(
            "/public/tournaments/{tournament_id}/second-place-rankings",
            get(public_handler::list_second_place_rankings),
        )
        .route(
            "/public/tournaments/{tournament_id}/player-registrations/{player_id}",
            get(public_handler::get_tournament_player),
        )
        .route(
            "/public/tournaments/{tournament_id}/player-registrations/{player_id}/register",
            post(public_handler::register_player),
        )
        .with_state(state)
}

pub fn user_routes(
    user_repository: Arc<dyn UserRepository>,
    auth_service: Arc<AuthService>,
) -> Router {
    // All user routes - superadmin only
    Router::new()
        .route("/users", post(user_handler::create_user))
        .route("/users", get(user_handler::list_users))
        .route("/users/{id}", get(user_handler::get_user))
        .route("/users/{id}", put(user_handler::update_user))
        .route("/users/{id}", delete(user_handler::delete_user))
        .route("/users/{id}/restore", post(user_handler::restore_user))
        .route_layer(axum::middleware::from_fn(require_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(user_repository)
}

pub fn role_routes(
    role_repository: Arc<dyn RoleRepository>,
    auth_service: Arc<AuthService>,
) -> Router {
    Router::new()
        .route("/roles", get(role_handler::list_roles))
        .route_layer(axum::middleware::from_fn(require_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(role_repository)
}

pub fn transaction_type_routes(
    transaction_type_repository: Arc<dyn TransactionTypeRepository>,
    auth_service: Arc<AuthService>,
) -> Router {
    Router::new()
        .route(
            "/transaction-types",
            get(transaction_type_handler::list_transaction_types),
        )
        .route(
            "/transaction-types/{id}",
            get(transaction_type_handler::get_transaction_type),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(transaction_type_repository)
}

pub fn tournament_routes(
    tournament_service: Arc<TournamentService>,
    auth_service: Arc<AuthService>,
) -> Router {
    // Read-only routes - admin and superadmin can access
    let read_routes = Router::new()
        .route("/tournaments", get(tournament_handler::list_tournaments))
        .route("/tournaments/{id}", get(tournament_handler::get_tournament))
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ))
        .with_state(tournament_service.clone());

    // Mutation routes - only superadmin can access
    let mutation_routes = Router::new()
        .route("/tournaments", post(tournament_handler::create_tournament))
        .route(
            "/tournaments/{id}",
            put(tournament_handler::update_tournament),
        )
        .route(
            "/tournaments/{id}",
            delete(tournament_handler::delete_tournament),
        )
        .route(
            "/tournaments/{id}/restore",
            post(tournament_handler::restore_tournament),
        )
        .route_layer(axum::middleware::from_fn(require_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(tournament_service);

    read_routes.merge(mutation_routes)
}

pub fn community_routes(
    community_service: Arc<CommunityService>,
    auth_service: Arc<AuthService>,
) -> Router {
    // All community routes - admin and superadmin can access
    Router::new()
        .route(
            "/tournaments/{tournament_id}/communities",
            get(community_handler::list_communities),
        )
        .route(
            "/tournaments/{tournament_id}/communities",
            post(community_handler::create_community),
        )
        .route(
            "/tournaments/{tournament_id}/communities/{id}",
            get(community_handler::get_community),
        )
        .route(
            "/tournaments/{tournament_id}/communities/{id}",
            put(community_handler::update_community),
        )
        .route(
            "/tournaments/{tournament_id}/communities/{id}",
            delete(community_handler::delete_community),
        )
        .route(
            "/tournaments/{tournament_id}/communities/{id}/restore",
            post(community_handler::restore_community),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(community_service)
}

pub fn court_routes(court_service: Arc<CourtService>, auth_service: Arc<AuthService>) -> Router {
    // All court routes - admin and superadmin can access
    Router::new()
        .route(
            "/tournaments/{tournament_id}/courts",
            get(court_handler::list_courts),
        )
        .route(
            "/tournaments/{tournament_id}/courts",
            post(court_handler::create_court),
        )
        .route(
            "/tournaments/{tournament_id}/courts/{id}",
            get(court_handler::get_court),
        )
        .route(
            "/tournaments/{tournament_id}/courts/{id}",
            put(court_handler::update_court),
        )
        .route(
            "/tournaments/{tournament_id}/courts/{id}",
            delete(court_handler::delete_court),
        )
        .route(
            "/tournaments/{tournament_id}/courts/{id}/restore",
            post(court_handler::restore_court),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(court_service)
}

pub fn group_routes(group_service: Arc<GroupService>, auth_service: Arc<AuthService>) -> Router {
    // All group routes - admin and superadmin can access
    Router::new()
        .route(
            "/tournaments/{tournament_id}/groups",
            get(group_handler::list_groups),
        )
        .route(
            "/tournaments/{tournament_id}/groups",
            post(group_handler::create_group),
        )
        .route(
            "/tournaments/{tournament_id}/groups/{id}",
            get(group_handler::get_group),
        )
        .route(
            "/tournaments/{tournament_id}/groups/{id}",
            put(group_handler::update_group),
        )
        .route(
            "/tournaments/{tournament_id}/groups/{id}",
            delete(group_handler::delete_group),
        )
        .route(
            "/tournaments/{tournament_id}/groups/{id}/restore",
            post(group_handler::restore_group),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(group_service)
}

pub fn phase_routes(phase_service: Arc<PhaseService>, auth_service: Arc<AuthService>) -> Router {
    // All phase routes - admin and superadmin can access
    Router::new()
        .route(
            "/tournaments/{tournament_id}/phases",
            get(phase_handler::list_phases),
        )
        .route(
            "/tournaments/{tournament_id}/phases",
            post(phase_handler::create_phase),
        )
        .route(
            "/tournaments/{tournament_id}/phases/{id}",
            get(phase_handler::get_phase),
        )
        .route(
            "/tournaments/{tournament_id}/phases/{id}",
            put(phase_handler::update_phase),
        )
        .route(
            "/tournaments/{tournament_id}/phases/{id}",
            delete(phase_handler::delete_phase),
        )
        .route(
            "/tournaments/{tournament_id}/phases/{id}/restore",
            post(phase_handler::restore_phase),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(phase_service)
}

pub fn round_routes(round_service: Arc<RoundService>, auth_service: Arc<AuthService>) -> Router {
    // All round routes - admin and superadmin can access
    Router::new()
        .route("/phases/{phase_id}/rounds", get(round_handler::list_rounds))
        .route(
            "/phases/{phase_id}/rounds",
            post(round_handler::create_round),
        )
        .route(
            "/phases/{phase_id}/rounds/{id}",
            get(round_handler::get_round),
        )
        .route(
            "/phases/{phase_id}/rounds/{id}",
            put(round_handler::update_round),
        )
        .route(
            "/phases/{phase_id}/rounds/{id}",
            delete(round_handler::delete_round),
        )
        .route(
            "/phases/{phase_id}/rounds/{id}/restore",
            post(round_handler::restore_round),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(round_service)
}

pub fn player_routes(player_service: Arc<PlayerService>, auth_service: Arc<AuthService>) -> Router {
    // All player routes - admin and superadmin can access
    Router::new()
        .route(
            "/tournaments/{tournament_id}/players",
            get(player_handler::list_players),
        )
        .route(
            "/tournaments/{tournament_id}/players",
            post(player_handler::create_player),
        )
        .route(
            "/tournaments/{tournament_id}/players/{id}",
            get(player_handler::get_player),
        )
        .route(
            "/tournaments/{tournament_id}/players/{id}",
            put(player_handler::update_player),
        )
        .route(
            "/tournaments/{tournament_id}/players/{id}",
            delete(player_handler::delete_player),
        )
        .route(
            "/tournaments/{tournament_id}/players/{id}/restore",
            post(player_handler::restore_player),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(player_service)
}

pub fn player_pair_routes(
    player_pair_service: Arc<PlayerPairService>,
    auth_service: Arc<AuthService>,
) -> Router {
    // All player pair routes - admin and superadmin can access
    // RBAC: Delete requires superadmin or admin with tournament access (enforced at service layer)
    let state = PlayerPairState {
        player_pair_service,
    };

    Router::new()
        .route(
            "/tournaments/{tournament_id}/player-pairs",
            get(list_player_pairs),
        )
        .route(
            "/tournaments/{tournament_id}/player-pairs",
            post(create_player_pair),
        )
        .route(
            "/tournaments/{tournament_id}/player-pairs/{id}",
            get(get_player_pair),
        )
        .route(
            "/tournaments/{tournament_id}/player-pairs/{id}",
            put(update_player_pair),
        )
        .route(
            "/tournaments/{tournament_id}/player-pairs/{id}",
            delete(delete_player_pair),
        )
        .route(
            "/tournaments/{tournament_id}/player-pairs/{id}/restore",
            post(restore_player_pair),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(state)
}

pub fn player_registration_routes(
    state: PlayerRegistrationState,
    auth_service: Arc<AuthService>,
) -> Router {
    Router::new()
        .route(
            "/tournaments/{tournament_id}/player-registrations",
            get(list_tournament_players),
        )
        .route(
            "/tournaments/{tournament_id}/player-registrations/{player_id}",
            get(get_tournament_player),
        )
        .route(
            "/tournaments/{tournament_id}/player-registrations/{player_id}/register",
            post(register_player),
        )
        .route(
            "/tournaments/{tournament_id}/player-registrations/{player_id}/register",
            delete(delete_registration),
        )
        .route(
            "/tournaments/{tournament_id}/player-registrations/summary",
            get(get_registration_summary),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(state)
}

pub fn match_routes(match_service: Arc<MatchService>, auth_service: Arc<AuthService>) -> Router {
    // All match routes - admin and superadmin can access
    Router::new()
        .route(
            "/tournaments/{tournament_id}/matches",
            get(match_handler::list_matches),
        )
        .route(
            "/tournaments/{tournament_id}/matches",
            post(match_handler::create_match),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}",
            get(match_handler::get_match),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}",
            patch(match_handler::update_match),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}/seed",
            post(match_handler::seed_match),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}/seed/a",
            delete(match_handler::unseed_match_a),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}/seed/b",
            delete(match_handler::unseed_match_b),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}/start",
            post(match_handler::start_match),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}/complete",
            post(match_handler::complete_match),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}/walkover",
            post(match_handler::walkover_match),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}/correct-score",
            post(match_handler::correct_score_match),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}/reset",
            post(match_handler::reset_match),
        )
        .route(
            "/tournaments/{tournament_id}/matches/{id}/clear-schedule",
            post(match_handler::clear_schedule_match),
        )
        .route(
            "/tournaments/{tournament_id}/brackets/generate",
            post(match_handler::generate_bracket),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(match_service)
}

pub fn group_standing_routes(
    standing_service: Arc<GroupStandingService>,
    auth_service: Arc<AuthService>,
) -> Router {
    // All group standing routes - admin and superadmin can access
    Router::new()
        .route(
            "/tournaments/{tournament_id}/groups/{group_id}/standings",
            get(group_standing_handler::get_group_standings),
        )
        .route(
            "/tournaments/{tournament_id}/groups/standings",
            get(group_standing_handler::get_all_group_standings),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(standing_service)
}

pub fn second_place_ranking_routes(
    ranking_service: Arc<SecondPlaceRankingService>,
    auth_service: Arc<AuthService>,
) -> Router {
    Router::new()
        .route(
            "/tournaments/{tournament_id}/second-place-rankings",
            get(second_place_ranking_handler::get_second_place_rankings),
        )
        .route(
            "/tournaments/{tournament_id}/second-place-rankings/generate",
            post(second_place_ranking_handler::generate_second_place_rankings),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(ranking_service)
}

pub fn transaction_routes(
    transaction_service: Arc<TransactionService>,
    auth_service: Arc<AuthService>,
) -> Router {
    // Read routes - assigned tournament admins and superadmins can access
    let read_routes = Router::new()
        .route(
            "/tournaments/{tournament_id}/transactions",
            get(transaction_handler::list_transactions),
        )
        .route(
            "/tournaments/{tournament_id}/transactions/{id}",
            get(transaction_handler::get_transaction),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ))
        .with_state(transaction_service.clone());

    // Write routes - admin and superadmin can access
    let write_routes = Router::new()
        .route(
            "/tournaments/{tournament_id}/transactions",
            post(transaction_handler::create_transaction),
        )
        .route(
            "/tournaments/{tournament_id}/transactions/{id}",
            put(transaction_handler::update_transaction),
        )
        .route(
            "/tournaments/{tournament_id}/transactions/{id}",
            delete(transaction_handler::delete_transaction),
        )
        .route(
            "/tournaments/{tournament_id}/transactions/{id}/restore",
            post(transaction_handler::restore_transaction),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(transaction_service);

    read_routes.merge(write_routes)
}

pub fn prize_rank_routes(
    prize_rank_service: Arc<PrizeRankService>,
    auth_service: Arc<AuthService>,
) -> Router {
    // All prize rank routes - admin and superadmin can access (viewers have no access)
    Router::new()
        .route(
            "/tournaments/{tournament_id}/prize-ranks",
            get(prize_rank_handler::list_prize_ranks),
        )
        .route(
            "/tournaments/{tournament_id}/prize-ranks",
            post(prize_rank_handler::create_prize_rank),
        )
        .route(
            "/tournaments/{tournament_id}/prize-ranks/{id}",
            get(prize_rank_handler::get_prize_rank),
        )
        .route(
            "/tournaments/{tournament_id}/prize-ranks/{id}",
            put(prize_rank_handler::update_prize_rank),
        )
        .route(
            "/tournaments/{tournament_id}/prize-ranks/{id}",
            delete(prize_rank_handler::delete_prize_rank),
        )
        .route(
            "/tournaments/{tournament_id}/prize-ranks/{id}/restore",
            post(prize_rank_handler::restore_prize_rank),
        )
        .route(
            "/tournaments/{tournament_id}/prize-ranks/{id}/mark-paid",
            post(prize_rank_handler::mark_prize_rank_paid),
        )
        .route(
            "/tournaments/{tournament_id}/prize-ranks/{id}/void-payout",
            post(prize_rank_handler::void_prize_rank_payout),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(prize_rank_service)
}

pub fn tournament_prize_routes(
    tournament_prize_service: Arc<TournamentPrizeService>,
    auth_service: Arc<AuthService>,
) -> Router {
    // Prize configuration - admin (assigned) and superadmin only; viewers have no access
    Router::new()
        .route(
            "/tournaments/{tournament_id}/prize-configs",
            get(tournament_prize_handler::list_prize_configs),
        )
        .route(
            "/tournaments/{tournament_id}/prize-configs",
            post(tournament_prize_handler::create_prize_config),
        )
        .route(
            "/tournaments/{tournament_id}/prize-configs/{id}",
            get(tournament_prize_handler::get_prize_config),
        )
        .route(
            "/tournaments/{tournament_id}/prize-configs/{id}",
            put(tournament_prize_handler::update_prize_config),
        )
        .route(
            "/tournaments/{tournament_id}/prize-configs/{id}",
            delete(tournament_prize_handler::delete_prize_config),
        )
        .route(
            "/tournaments/{tournament_id}/prize-configs/{id}/restore",
            post(tournament_prize_handler::restore_prize_config),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(tournament_prize_service)
}

pub fn billing_routes(
    billing_service: std::sync::Arc<BillingService>,
    auth_service: std::sync::Arc<AuthService>,
) -> Router {
    // All billing routes - admin and superadmin can access (viewers have no access)
    Router::new()
        // Player billing routes
        .route(
            "/tournaments/{tournament_id}/billing/players/{player_id}/outstanding",
            get(billing_handler::get_player_outstanding),
        )
        .route(
            "/tournaments/{tournament_id}/billing/players/{player_id}/receipts",
            get(billing_handler::get_player_receipts),
        )
        .route(
            "/tournaments/{tournament_id}/billing/players/{player_id}/summary",
            get(billing_handler::get_player_billing_summary),
        )
        // Community billing routes
        .route(
            "/tournaments/{tournament_id}/billing/communities/{community_id}/outstanding",
            get(billing_handler::get_community_outstanding),
        )
        .route(
            "/tournaments/{tournament_id}/billing/communities/{community_id}/receipts",
            get(billing_handler::get_community_receipts),
        )
        .route(
            "/tournaments/{tournament_id}/billing/communities/{community_id}/summary",
            get(billing_handler::get_community_billing_summary),
        )
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(billing_service)
}
