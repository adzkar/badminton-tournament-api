use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::de::DeserializeOwned;
use thiserror::Error;

use crate::api::dto::response_dto::ErrorResponse;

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
    EmailAlreadyTaken(String),

    #[error("User already deleted: {0}")]
    UserAlreadyDeleted(uuid::Uuid),

    // Role domain errors
    #[error("Role not found: {0}")]
    RoleNotFound(i16),

    // Tournament domain errors
    #[error("Tournament not found: {0}")]
    TournamentNotFound(uuid::Uuid),

    #[error("Tournament empty required field: {0}")]
    TournamentEmptyRequiredField(&'static str),

    #[error("Tournament already deleted: {0}")]
    TournamentAlreadyDeleted(uuid::Uuid),

    // Infrastructure errors
    #[error("Database error: {0}")]
    Database(#[from] sea_orm::DbErr),

    #[error("Password hashing error")]
    PasswordHash,

    #[error("Invalid request: {0}")]
    BadRequest(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match &self {
            AppError::InvalidCredentials => StatusCode::UNAUTHORIZED,
            AppError::Unauthorized => StatusCode::UNAUTHORIZED,
            AppError::TokenCreation => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::UserNotFound(_) => StatusCode::NOT_FOUND,
            AppError::EmailAlreadyTaken(_) => StatusCode::CONFLICT,
            AppError::UserAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::RoleNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TournamentNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TournamentEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::TournamentAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::PasswordHash => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
        };

        let error_response = ErrorResponse::new(self.to_string(), serde_json::json!({}));

        (status, Json(error_response)).into_response()
    }
}

// Custom JSON extractor that returns proper JSON error on deserialization failure
pub struct JsonExtractor<T>(pub T);

impl<T, S> axum::extract::FromRequest<S> for JsonExtractor<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(req: axum::extract::Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(|rejection| AppError::BadRequest(rejection.body_text()))?;
        Ok(JsonExtractor(value))
    }
}
