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

    #[error("Forbidden")]
    Forbidden,

    // User domain errors
    #[error("User not found: {0}")]
    UserNotFound(uuid::Uuid),

    #[error("Email already taken: {0}")]
    EmailAlreadyTaken(String),

    #[error("User already deleted: {0}")]
    UserAlreadyDeleted(uuid::Uuid),

    // Tournament domain errors
    #[error("Tournament not found: {0}")]
    TournamentNotFound(uuid::Uuid),

    #[error("Tournament empty required field: {0}")]
    TournamentEmptyRequiredField(&'static str),

    #[error("Tournament already deleted: {0}")]
    TournamentAlreadyDeleted(uuid::Uuid),

    // Community domain errors
    #[error("Community not found: {0}")]
    CommunityNotFound(uuid::Uuid),

    #[error("Community empty required field: {0}")]
    CommunityEmptyRequiredField(&'static str),

    #[error("Community already deleted: {0}")]
    CommunityAlreadyDeleted(uuid::Uuid),

    // Player domain errors
    #[error("Player not found: {0}")]
    PlayerNotFound(uuid::Uuid),

    #[error("Player empty required field: {0}")]
    PlayerEmptyRequiredField(&'static str),

    #[error("Player already deleted: {0}")]
    PlayerAlreadyDeleted(uuid::Uuid),

    // PlayerPair domain errors
    #[error("Player pair not found: {0}")]
    PlayerPairNotFound(uuid::Uuid),

    #[error("Player pair empty required field: {0}")]
    PlayerPairEmptyRequiredField(&'static str),

    #[error("Player pair already deleted: {0}")]
    PlayerPairAlreadyDeleted(uuid::Uuid),

    // Court domain errors
    #[error("Court not found: {0}")]
    CourtNotFound(uuid::Uuid),

    #[error("Court empty required field: {0}")]
    CourtEmptyRequiredField(&'static str),

    #[error("Court already deleted: {0}")]
    CourtAlreadyDeleted(uuid::Uuid),

    // PlayerRegistration domain errors
    #[error("Player registration not found: {0}")]
    PlayerRegistrationNotFound(uuid::Uuid),

    #[error("Player already registered for this tournament")]
    PlayerAlreadyRegistered,

    // Group domain errors
    #[error("Group not found: {0}")]
    GroupNotFound(uuid::Uuid),

    #[error("Group empty required field: {0}")]
    GroupEmptyRequiredField(&'static str),

    #[error("Group already deleted: {0}")]
    GroupAlreadyDeleted(uuid::Uuid),

    // GroupMember domain errors
    #[error("Group member not found: {0}")]
    GroupMemberNotFound(uuid::Uuid),

    // Phase domain errors
    #[error("Phase not found: {0}")]
    PhaseNotFound(uuid::Uuid),

    #[error("Phase empty required field: {0}")]
    PhaseEmptyRequiredField(&'static str),

    #[error("Phase already deleted: {0}")]
    PhaseAlreadyDeleted(uuid::Uuid),

    // Round domain errors
    #[error("Round not found: {0}")]
    RoundNotFound(uuid::Uuid),

    #[error("Round empty required field: {0}")]
    RoundEmptyRequiredField(&'static str),

    #[error("Round already deleted: {0}")]
    RoundAlreadyDeleted(uuid::Uuid),

    // Match domain errors
    #[error("Match not found: {0}")]
    MatchNotFound(uuid::Uuid),

    // TransactionType domain errors
    #[error("Transaction type not found: {0}")]
    TransactionTypeNotFound(i16),

    // Transaction domain errors
    #[error("Transaction not found: {0}")]
    TransactionNotFound(uuid::Uuid),

    #[error("Transaction empty required field: {0}")]
    TransactionEmptyRequiredField(&'static str),

    #[error("Transaction already deleted: {0}")]
    TransactionAlreadyDeleted(uuid::Uuid),

    #[error("Invalid transaction type: {0}")]
    TransactionInvalidType(i32),

    #[error("Invalid payment method: {0}")]
    TransactionInvalidPaymentMethod(String),

    #[error("Transaction amount cannot be zero")]
    TransactionAmountZero,

    // PrizeRank domain errors
    #[error("Prize rank not found: {0}")]
    PrizeRankNotFound(uuid::Uuid),

    #[error("Prize rank already deleted: {0}")]
    PrizeRankAlreadyDeleted(uuid::Uuid),

    #[error("Pair already has an active prize rank entry")]
    PrizeRankPairAlreadyExists,

    #[error("Invalid rank: must be >= 1")]
    PrizeRankInvalidRank,

    #[error("Invalid gross amount: must be >= 0")]
    PrizeRankInvalidGrossAmount,

    #[error("Invalid shuttle deduction: must be >= 0")]
    PrizeRankInvalidShuttleDeduction,

    #[error("Shuttle deduction cannot exceed gross amount")]
    PrizeRankShuttleDeductionExceedsGross,

    // Infrastructure errors
    #[error("Database error: {0}")]
    Database(String),

    #[error("Password hashing error")]
    PasswordHash,

    #[error("Invalid request: {0}")]
    BadRequest(String),
}

impl AppError {
    /// Converts sea_orm::DbErr to AppError with human-friendly messages
    pub fn from_db_err(err: sea_orm::DbErr) -> Self {
        let err_msg = err.to_string();

        // Parse database constraint violations and return friendly messages
        if err_msg.contains("duplicate key value violates unique constraint") {
            if err_msg.contains("users_email_key") {
                return AppError::EmailAlreadyTaken("email".to_string());
            }
            if err_msg.contains("users_pkey") {
                return AppError::BadRequest("Invalid user ID".to_string());
            }
            if err_msg.contains("idx_player_registrations_unique") {
                return AppError::PlayerAlreadyRegistered;
            }
            // Generic duplicate key error
            return AppError::BadRequest("A record with this value already exists".to_string());
        }

        if err_msg.contains("violates foreign key constraint") {
            if err_msg.contains("user_role_assignments_role_id_fkey") {
                return AppError::BadRequest("Invalid role ID".to_string());
            }
            if err_msg.contains("user_role_assignments_user_id_fkey") {
                return AppError::UserNotFound(uuid::Uuid::nil());
            }
            if err_msg.contains("tournament_admins_tournament_id_fkey") {
                return AppError::TournamentNotFound(uuid::Uuid::nil());
            }
            if err_msg.contains("tournament_admins_user_id_fkey") {
                return AppError::UserNotFound(uuid::Uuid::nil());
            }
            if err_msg.contains("players_tournament_id_fkey") {
                return AppError::TournamentNotFound(uuid::Uuid::nil());
            }
            if err_msg.contains("players_community_id_fkey") {
                return AppError::CommunityNotFound(uuid::Uuid::nil());
            }
            if err_msg.contains("player_registrations_tournament_id_fkey") {
                return AppError::TournamentNotFound(uuid::Uuid::nil());
            }
            if err_msg.contains("player_registrations_player_id_fkey") {
                return AppError::PlayerNotFound(uuid::Uuid::nil());
            }
            // Generic foreign key error
            return AppError::BadRequest("Referenced record does not exist".to_string());
        }

        if err_msg.contains("violates not null constraint") {
            return AppError::BadRequest("Required field cannot be empty".to_string());
        }

        // Default: return the original error message
        AppError::Database(format!("Database operation failed: {}", err_msg))
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match &self {
            AppError::InvalidCredentials => StatusCode::UNAUTHORIZED,
            AppError::Unauthorized => StatusCode::UNAUTHORIZED,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::TokenCreation => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::UserNotFound(_) => StatusCode::NOT_FOUND,
            AppError::EmailAlreadyTaken(_) => StatusCode::CONFLICT,
            AppError::UserAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::TournamentNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TournamentEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::TournamentAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::CommunityNotFound(_) => StatusCode::NOT_FOUND,
            AppError::CommunityEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::CommunityAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::PlayerNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PlayerEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::PlayerAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::PlayerPairNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PlayerPairEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::PlayerPairAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::CourtNotFound(_) => StatusCode::NOT_FOUND,
            AppError::CourtEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::CourtAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::PlayerRegistrationNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PlayerAlreadyRegistered => StatusCode::CONFLICT,
            AppError::GroupNotFound(_) => StatusCode::NOT_FOUND,
            AppError::GroupEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::GroupAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::GroupMemberNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PhaseNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PhaseEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::PhaseAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::RoundNotFound(_) => StatusCode::NOT_FOUND,
            AppError::RoundEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::RoundAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::MatchNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TransactionTypeNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TransactionNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TransactionEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::TransactionAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::TransactionInvalidType(_) => StatusCode::BAD_REQUEST,
            AppError::TransactionInvalidPaymentMethod(_) => StatusCode::BAD_REQUEST,
            AppError::TransactionAmountZero => StatusCode::BAD_REQUEST,
            AppError::PrizeRankNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PrizeRankAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::PrizeRankPairAlreadyExists => StatusCode::CONFLICT,
            AppError::PrizeRankInvalidRank => StatusCode::BAD_REQUEST,
            AppError::PrizeRankInvalidGrossAmount => StatusCode::BAD_REQUEST,
            AppError::PrizeRankInvalidShuttleDeduction => StatusCode::BAD_REQUEST,
            AppError::PrizeRankShuttleDeductionExceedsGross => StatusCode::BAD_REQUEST,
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

pub struct OptionalJsonExtractor<T>(pub T);

impl<T, S> axum::extract::FromRequest<S> for OptionalJsonExtractor<T>
where
    T: DeserializeOwned + Default,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(req: axum::extract::Request, state: &S) -> Result<Self, Self::Rejection> {
        if req
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .is_none()
        {
            return Ok(OptionalJsonExtractor(T::default()));
        }

        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(OptionalJsonExtractor(value)),
            Err(rejection) => {
                // If the body is empty (EOF error), use default value
                if rejection.body_text().contains("EOF while parsing") {
                    Ok(OptionalJsonExtractor(T::default()))
                } else {
                    Err(AppError::BadRequest(rejection.body_text()))
                }
            }
        }
    }
}
