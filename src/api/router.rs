use super::handlers::auth_handler;
use super::handlers::role_handler;
use super::handlers::tournament_handler;
use super::handlers::user_handler;
use super::middleware::auth::auth_middleware;
use super::middleware::rbac::{require_admin_or_superadmin, require_superadmin};
use crate::domain::repositories::role_repository::RoleRepository;
use crate::domain::repositories::user_repository::UserRepository;
use crate::services::auth_service::AuthService;
use crate::services::tournament_service::TournamentService;
use axum::{
    routing::{delete, get, post, put},
    Router,
};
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

pub fn user_routes(
    user_repository: Arc<dyn UserRepository>,
    auth_service: Arc<AuthService>,
) -> Router {
    // Read routes - any authenticated user
    let read_routes = Router::new()
        .route("/users", get(user_handler::list_users))
        .route("/users/{id}", get(user_handler::get_user))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ))
        .with_state(user_repository.clone());

    // Write routes - admin or superadmin only
    let write_routes = Router::new()
        .route("/users/{id}", put(user_handler::update_user))
        .route("/users/{id}", delete(user_handler::delete_user))
        .route("/users/{id}/restore", post(user_handler::restore_user))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ))
        .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
        .with_state(user_repository);

    read_routes.merge(write_routes)
}

pub fn role_routes(
    role_repository: Arc<dyn RoleRepository>,
    auth_service: Arc<AuthService>,
) -> Router {
    let protected_routes = Router::new()
        .route("/roles", get(role_handler::list_roles))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(role_repository);

    protected_routes
}

pub fn tournament_routes(
    tournament_service: Arc<TournamentService>,
    auth_service: Arc<AuthService>,
) -> Router {
    let protected_routes = Router::new()
        .route("/tournaments", get(tournament_handler::list_tournaments))
        .route("/tournaments", post(tournament_handler::create_tournament))
        .route("/tournaments/{id}", get(tournament_handler::get_tournament))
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
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .route_layer(axum::middleware::from_fn(require_superadmin))
        .with_state(tournament_service);

    protected_routes
}
