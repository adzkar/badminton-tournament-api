use super::handlers::auth_handler;
use crate::services::auth_service::AuthService;
use axum::{
    routing::{get, post},
    Router,
};
use std::sync::Arc;

pub fn auth_routes(auth_service: Arc<AuthService>) -> Router {
    Router::new()
        .route("/auth/login", post(auth_handler::login))
        .route("/auth/logout", post(auth_handler::logout))
        .route("/auth/profile", get(auth_handler::profile))
        .with_state(auth_service)
}
