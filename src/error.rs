use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use thiserror::Error;

// Note: project uses thiserror 2.x — the derive syntax is identical to 1.x,
// but #[from] on non-std types now requires the type to implement std::error::Error.
// sea_orm::DbErr already does, so the impl below is valid.
#[derive(Debug, Error)]
pub enum AppError {
    // Auth domain errors
    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("Token creation failed")]
    TokenCreation,

    #[error("Unauthorized")]
    Unauthorized,

    // User domain errors
    #[error("User not found: {0}")]
    UserNotFound(uuid::Uuid),

    #[error("Email already taken: {0}")]
    #[allow(dead_code)]
    EmailAlreadyTaken(String),

    // Infrastructure errors
    #[error("Database error: {0}")]
    Database(#[from] sea_orm::DbErr),

    #[error("Password hashing error")]
    PasswordHash,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match &self {
            AppError::InvalidCredentials => StatusCode::UNAUTHORIZED,
            AppError::Unauthorized => StatusCode::UNAUTHORIZED,
            AppError::TokenCreation => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::UserNotFound(_) => StatusCode::NOT_FOUND,
            AppError::EmailAlreadyTaken(_) => StatusCode::CONFLICT,
            AppError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::PasswordHash => StatusCode::INTERNAL_SERVER_ERROR,
        };

        let body = axum::Json(serde_json::json!({
            "error": self.to_string()
        }));

        (status, body).into_response()
    }
}
