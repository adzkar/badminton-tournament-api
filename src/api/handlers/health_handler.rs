use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use sea_orm::DatabaseConnection;
use serde::Serialize;

const READINESS_CHECK_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

impl HealthResponse {
    fn ok() -> Self {
        Self { status: "ok" }
    }

    fn unavailable() -> Self {
        Self {
            status: "unavailable",
        }
    }
}

/// Return process liveness without checking external dependencies.
pub async fn liveness() -> Response {
    (StatusCode::OK, Json(HealthResponse::ok())).into_response()
}

/// Return readiness only when PostgreSQL connectivity is currently available.
pub async fn readiness(State(db): State<Arc<DatabaseConnection>>) -> Response {
    let database_ready = matches!(
        tokio::time::timeout(READINESS_CHECK_TIMEOUT, db.ping()).await,
        Ok(Ok(()))
    );

    if database_ready {
        return (StatusCode::OK, Json(HealthResponse::ok())).into_response();
    }

    tracing::warn!("database readiness check failed");
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(HealthResponse::unavailable()),
    )
        .into_response()
}
