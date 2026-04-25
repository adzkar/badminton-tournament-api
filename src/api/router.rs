use super::handlers::auth_handler;
use super::handlers::user_handler;
use super::middleware::auth::auth_middleware;
use crate::domain::repositories::user_repository::UserRepository;
use crate::services::auth_service::AuthService;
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
    let protected_routes = Router::new()
        .route("/users", get(user_handler::list_users))
        .route("/users/{id}", get(user_handler::get_user))
        .route("/users/{id}", put(user_handler::update_user))
        .route("/users/{id}", delete(user_handler::delete_user))
        .route("/users/{id}/restore", post(user_handler::restore_user))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service,
            auth_middleware,
        ))
        .with_state(user_repository);

    protected_routes
}
