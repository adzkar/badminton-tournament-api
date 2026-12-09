use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use sea_orm::{DbErr, RuntimeErr};
use serde::de::DeserializeOwned;
use thiserror::Error;

use crate::api::dto::response_dto::ErrorResponse;

const RATE_LIMIT_UNAVAILABLE_RETRY_AFTER_SECONDS: u64 = 5;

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

    #[error("Email already taken")]
    EmailAlreadyTaken,

    #[error("User already deleted: {0}")]
    UserAlreadyDeleted(uuid::Uuid),

    #[error("User is not deleted: {0}")]
    UserNotDeleted(uuid::Uuid),

    // Tournament domain errors
    #[error("Tournament not found: {0}")]
    TournamentNotFound(uuid::Uuid),

    #[error("Tournament empty required field: {0}")]
    TournamentEmptyRequiredField(&'static str),

    #[error("Tournament already deleted: {0}")]
    TournamentAlreadyDeleted(uuid::Uuid),

    #[error("Tournament is not deleted: {0}")]
    TournamentNotDeleted(uuid::Uuid),

    // Community domain errors
    #[error("Community not found: {0}")]
    CommunityNotFound(uuid::Uuid),

    #[error("Community empty required field: {0}")]
    CommunityEmptyRequiredField(&'static str),

    #[error("Community already deleted: {0}")]
    CommunityAlreadyDeleted(uuid::Uuid),

    #[error("Community is not deleted: {0}")]
    CommunityNotDeleted(uuid::Uuid),

    // Player domain errors
    #[error("Player not found: {0}")]
    PlayerNotFound(uuid::Uuid),

    #[error("Player empty required field: {0}")]
    PlayerEmptyRequiredField(&'static str),

    #[error("Player already deleted: {0}")]
    PlayerAlreadyDeleted(uuid::Uuid),

    #[error("Player is not deleted: {0}")]
    PlayerNotDeleted(uuid::Uuid),

    // PlayerPair domain errors
    #[error("Player pair not found: {0}")]
    PlayerPairNotFound(uuid::Uuid),

    #[error("Player pair empty required field: {0}")]
    PlayerPairEmptyRequiredField(&'static str),

    #[error("Player pair already deleted: {0}")]
    PlayerPairAlreadyDeleted(uuid::Uuid),

    #[error("Player pair is not deleted: {0}")]
    PlayerPairNotDeleted(uuid::Uuid),

    #[error("A pair with these players already exists")]
    PlayerPairAlreadyExists,

    // Court domain errors
    #[error("Court not found: {0}")]
    CourtNotFound(uuid::Uuid),

    #[error("Court empty required field: {0}")]
    CourtEmptyRequiredField(&'static str),

    #[error("Court already deleted: {0}")]
    CourtAlreadyDeleted(uuid::Uuid),

    #[error("Court is not deleted: {0}")]
    CourtNotDeleted(uuid::Uuid),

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

    #[error("Group is not deleted: {0}")]
    GroupNotDeleted(uuid::Uuid),

    // GroupMember domain errors
    #[error("Group member not found: {0}")]
    GroupMemberNotFound(uuid::Uuid),

    // GroupStanding domain errors
    #[error("Group standing not found for group {group_id} and pair {pair_id}")]
    GroupStandingNotFound {
        group_id: uuid::Uuid,
        pair_id: uuid::Uuid,
    },

    // Phase domain errors
    #[error("Phase not found: {0}")]
    PhaseNotFound(uuid::Uuid),

    #[error("Phase empty required field: {0}")]
    PhaseEmptyRequiredField(&'static str),

    #[error("Phase already deleted: {0}")]
    PhaseAlreadyDeleted(uuid::Uuid),

    #[error("Phase is not deleted: {0}")]
    PhaseNotDeleted(uuid::Uuid),

    #[error("A phase with this sequence already exists")]
    PhaseSequenceAlreadyExists,

    // Round domain errors
    #[error("Round not found: {0}")]
    RoundNotFound(uuid::Uuid),

    #[error("Round empty required field: {0}")]
    RoundEmptyRequiredField(&'static str),

    #[error("Round already deleted: {0}")]
    RoundAlreadyDeleted(uuid::Uuid),

    #[error("Round is not deleted: {0}")]
    RoundNotDeleted(uuid::Uuid),

    #[error("A round with this sequence already exists")]
    RoundSequenceAlreadyExists,

    // Match domain errors
    #[error("Match not found: {0}")]
    MatchNotFound(uuid::Uuid),

    #[error("Match lifecycle conflict for {match_id}: {reason}")]
    MatchLifecycleConflict {
        match_id: uuid::Uuid,
        reason: String,
    },

    #[error("Match bracket topology is invalid or ambiguous for {match_id}: {reason}")]
    MatchBracketTopologyInvalid {
        match_id: uuid::Uuid,
        reason: String,
    },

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

    #[error(
        "Transaction {0} belongs to a prize payout; mark the prize rank as paid or void it instead"
    )]
    TransactionLinkedToPrizePayout(uuid::Uuid),

    #[error("Transaction is not deleted: {0}")]
    TransactionNotDeleted(uuid::Uuid),

    #[error("Invalid transaction type: {0}")]
    TransactionInvalidType(i32),

    #[error("Invalid payment method: {0}")]
    TransactionInvalidPaymentMethod(String),

    #[error("Transaction amount cannot be zero")]
    TransactionAmountZero,

    #[error("Invalid amount {amount} for transaction type {transaction_type}")]
    TransactionInvalidAmountForType { transaction_type: i16, amount: i32 },

    #[error("Transaction date cannot be more than one calendar day in the future")]
    TransactionInvalidDate,

    // PrizeRank domain errors
    #[error("Prize rank not found: {0}")]
    PrizeRankNotFound(uuid::Uuid),

    #[error("Prize rank already deleted: {0}")]
    PrizeRankAlreadyDeleted(uuid::Uuid),

    #[error("Prize rank is not deleted: {0}")]
    PrizeRankNotDeleted(uuid::Uuid),

    #[error("Pair already has an active prize rank entry")]
    PrizeRankPairAlreadyExists,

    #[error("Invalid rank: must be >= 1")]
    PrizeRankInvalidRank,

    #[error("Rank {0} has no prize configuration for this tournament")]
    PrizeRankNotConfigured(i32),

    #[error("Rank {rank} already holds the configured maximum of {max_pairs} pair(s)")]
    PrizeRankRankFull { rank: i32, max_pairs: i32 },

    #[error("Prize rank {0} is paid; void the payout before changing it")]
    PrizeRankPaid(uuid::Uuid),

    #[error("Prize rank {0} is already marked as paid")]
    PrizeRankAlreadyPaid(uuid::Uuid),

    #[error("Prize rank {0} is not paid")]
    PrizeRankNotPaid(uuid::Uuid),

    // Tournament prize configuration errors
    #[error("Prize configuration not found: {0}")]
    TournamentPrizeNotFound(uuid::Uuid),

    #[error("Prize configuration already deleted: {0}")]
    TournamentPrizeAlreadyDeleted(uuid::Uuid),

    #[error("Prize configuration is not deleted: {0}")]
    TournamentPrizeNotDeleted(uuid::Uuid),

    #[error("A live prize configuration already exists for this rank")]
    TournamentPrizeRankAlreadyExists,

    #[error("Invalid rank: must be >= 1")]
    TournamentPrizeInvalidRank,

    #[error("Invalid prize amount: must be >= 0")]
    TournamentPrizeInvalidAmount,

    #[error("Invalid max_pairs: must be >= 1")]
    TournamentPrizeInvalidMaxPairs,

    #[error("Rank {rank} is held by {assigned} live prize rank(s)")]
    TournamentPrizeInUse { rank: i32, assigned: u64 },

    // Infrastructure errors
    #[error("Database operation failed")]
    Database,

    #[error("Too many requests")]
    RateLimited { retry_after_seconds: u64 },

    #[error("Rate limiter unavailable")]
    RateLimitUnavailable,

    #[error("Password hashing error")]
    PasswordHash,

    #[error("Invalid request: {0}")]
    BadRequest(String),
}

impl AppError {
    /// Converts sea_orm::DbErr to AppError with human-friendly messages
    pub fn from_db_err(err: sea_orm::DbErr) -> Self {
        let details = DatabaseErrorDetails::from(&err);
        log_database_error(&details);

        if details.is_unique_violation() {
            match details.constraint.as_deref() {
                Some("users_email_key") | Some("uq_users_live_email") => {
                    return AppError::EmailAlreadyTaken
                }
                Some("uq_prize_rank_live_tournament_pair") => {
                    return AppError::PrizeRankPairAlreadyExists
                }
                Some("uq_tournament_prize_live_tournament_rank") => {
                    return AppError::TournamentPrizeRankAlreadyExists
                }
                Some("uq_phase_live_tournament_sequence") => {
                    return AppError::PhaseSequenceAlreadyExists
                }
                Some("uq_round_live_phase_sequence") => {
                    return AppError::RoundSequenceAlreadyExists
                }
                Some("uq_player_pairs_live_canonical") => return AppError::PlayerPairAlreadyExists,
                Some("users_pkey") => return AppError::BadRequest("Invalid user ID".to_string()),
                Some("idx_player_registrations_unique") => {
                    return AppError::PlayerAlreadyRegistered
                }
                _ => {
                    return AppError::BadRequest(
                        "A record with this value already exists".to_string(),
                    )
                }
            }
        }

        if details.is_foreign_key_violation() {
            match details.constraint.as_deref() {
                Some("user_roles_role_id_fkey") => {
                    return AppError::BadRequest("Invalid role ID".to_string())
                }
                Some("user_roles_user_id_fkey") => return AppError::UserNotFound(uuid::Uuid::nil()),
                Some("fk_tournament_admins_tournament") => {
                    return AppError::TournamentNotFound(uuid::Uuid::nil())
                }
                Some("fk_tournament_admins_user") => {
                    return AppError::UserNotFound(uuid::Uuid::nil())
                }
                Some("fk_players_tournament_id") => {
                    return AppError::TournamentNotFound(uuid::Uuid::nil())
                }
                Some("fk_players_community_id") => {
                    return AppError::CommunityNotFound(uuid::Uuid::nil())
                }
                Some("fk_player_registrations_tournament_id") => {
                    return AppError::TournamentNotFound(uuid::Uuid::nil())
                }
                Some("fk_player_registrations_player_id") => {
                    return AppError::PlayerNotFound(uuid::Uuid::nil())
                }
                _ => return AppError::BadRequest("Referenced record does not exist".to_string()),
            }
        }

        if details.is_not_null_violation() {
            return AppError::BadRequest("Required field cannot be empty".to_string());
        }

        if details.is_check_violation() {
            return match details.constraint.as_deref() {
                Some("ck_tournaments_financial_nonnegative") => {
                    AppError::BadRequest("Financial amounts must be non-negative".to_string())
                }
                Some("ck_tournaments_status_valid") => AppError::BadRequest(
                    "Tournament status must be draft, active, or completed".to_string(),
                ),
                Some("ck_tournaments_date_order") => {
                    AppError::BadRequest("End date cannot be before start date".to_string())
                }
                _ => {
                    AppError::BadRequest("Invalid data violates a database constraint".to_string())
                }
            };
        }

        AppError::Database
    }
}

#[derive(Debug, Default)]
struct DatabaseErrorDetails {
    error_kind: &'static str,
    sqlstate: Option<String>,
    message: Option<String>,
    constraint: Option<String>,
    table: Option<String>,
}

impl DatabaseErrorDetails {
    fn from(err: &DbErr) -> Self {
        let error_kind = match err {
            DbErr::ConnectionAcquire(_) => "connection_acquire",
            DbErr::Conn(_) => "connection",
            DbErr::Exec(_) => "execution",
            DbErr::Query(_) => "query",
            DbErr::RecordNotFound(_) => "record_not_found",
            _ => "other",
        };

        let mut details = Self {
            error_kind,
            ..Self::default()
        };

        let runtime_error = match err {
            DbErr::Conn(runtime) | DbErr::Exec(runtime) | DbErr::Query(runtime) => Some(runtime),
            _ => None,
        };

        if let Some(RuntimeErr::SqlxError(sqlx_error)) = runtime_error {
            if let Some(database_error) = sqlx_error.as_database_error() {
                details.sqlstate = database_error.code().map(|code| code.into_owned());
                details.message = Some(database_error.message().to_string());
                details.constraint = database_error.constraint().map(str::to_string);
                details.table = database_error.table().map(str::to_string);
            }
        }

        details
    }

    fn is_unique_violation(&self) -> bool {
        self.sqlstate.as_deref() == Some("23505")
    }

    fn is_foreign_key_violation(&self) -> bool {
        self.sqlstate.as_deref() == Some("23503")
    }

    fn is_not_null_violation(&self) -> bool {
        self.sqlstate.as_deref() == Some("23502")
    }

    fn is_check_violation(&self) -> bool {
        self.sqlstate.as_deref() == Some("23514")
    }

    fn maps_to_client_error(&self) -> bool {
        self.is_unique_violation()
            || self.is_foreign_key_violation()
            || self.is_not_null_violation()
            || self.is_check_violation()
    }
}

fn log_database_error(details: &DatabaseErrorDetails) {
    let database_message = details.message.as_deref().map(redact_quoted_literals);

    if details.maps_to_client_error() {
        tracing::warn!(
            error_kind = details.error_kind,
            sqlstate = details.sqlstate.as_deref().unwrap_or("unavailable"),
            database_message = database_message.as_deref().unwrap_or("unavailable"),
            constraint = details.constraint.as_deref().unwrap_or("unavailable"),
            table = details.table.as_deref().unwrap_or("unavailable"),
            "database operation failed"
        );
    } else {
        tracing::error!(
            error_kind = details.error_kind,
            sqlstate = details.sqlstate.as_deref().unwrap_or("unavailable"),
            database_message = database_message.as_deref().unwrap_or("unavailable"),
            constraint = details.constraint.as_deref().unwrap_or("unavailable"),
            table = details.table.as_deref().unwrap_or("unavailable"),
            "database operation failed"
        );
    }
}

fn redact_quoted_literals(message: &str) -> String {
    let mut redacted = String::with_capacity(message.len());
    let mut remaining = message;

    loop {
        let double_quote = remaining.find('"');
        let single_quote = remaining.find('\'');
        let Some((quote_start, quote)) = [(double_quote, '"'), (single_quote, '\'')]
            .into_iter()
            .filter_map(|(index, quote)| index.map(|index| (index, quote)))
            .min_by_key(|(index, _)| *index)
        else {
            break;
        };

        redacted.push_str(&remaining[..quote_start]);
        redacted.push_str("[redacted]");
        let after_quote = &remaining[quote_start + quote.len_utf8()..];
        if let Some(closing_offset) = after_quote.rfind(quote) {
            remaining = &after_quote[closing_offset + quote.len_utf8()..];
        } else {
            remaining = "";
            break;
        }
    }

    redacted.push_str(remaining);
    redacted
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match &self {
            AppError::InvalidCredentials => StatusCode::UNAUTHORIZED,
            AppError::Unauthorized => StatusCode::UNAUTHORIZED,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::TokenCreation => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::UserNotFound(_) => StatusCode::NOT_FOUND,
            AppError::EmailAlreadyTaken => StatusCode::CONFLICT,
            AppError::UserAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::UserNotDeleted(_) => StatusCode::CONFLICT,
            AppError::TournamentNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TournamentEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::TournamentAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::TournamentNotDeleted(_) => StatusCode::CONFLICT,
            AppError::CommunityNotFound(_) => StatusCode::NOT_FOUND,
            AppError::CommunityEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::CommunityAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::CommunityNotDeleted(_) => StatusCode::CONFLICT,
            AppError::PlayerNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PlayerEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::PlayerAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::PlayerNotDeleted(_) => StatusCode::CONFLICT,
            AppError::PlayerPairNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PlayerPairEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::PlayerPairAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::PlayerPairNotDeleted(_) => StatusCode::CONFLICT,
            AppError::PlayerPairAlreadyExists => StatusCode::CONFLICT,
            AppError::CourtNotFound(_) => StatusCode::NOT_FOUND,
            AppError::CourtEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::CourtAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::CourtNotDeleted(_) => StatusCode::CONFLICT,
            AppError::PlayerRegistrationNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PlayerAlreadyRegistered => StatusCode::CONFLICT,
            AppError::GroupNotFound(_) => StatusCode::NOT_FOUND,
            AppError::GroupEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::GroupAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::GroupNotDeleted(_) => StatusCode::CONFLICT,
            AppError::GroupMemberNotFound(_) => StatusCode::NOT_FOUND,
            AppError::GroupStandingNotFound { .. } => StatusCode::NOT_FOUND,
            AppError::PhaseNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PhaseEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::PhaseAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::PhaseNotDeleted(_) => StatusCode::CONFLICT,
            AppError::PhaseSequenceAlreadyExists => StatusCode::CONFLICT,
            AppError::RoundNotFound(_) => StatusCode::NOT_FOUND,
            AppError::RoundEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::RoundAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::RoundNotDeleted(_) => StatusCode::CONFLICT,
            AppError::RoundSequenceAlreadyExists => StatusCode::CONFLICT,
            AppError::MatchNotFound(_) => StatusCode::NOT_FOUND,
            AppError::MatchLifecycleConflict { .. } => StatusCode::CONFLICT,
            AppError::MatchBracketTopologyInvalid { .. } => StatusCode::CONFLICT,
            AppError::TransactionTypeNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TransactionNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TransactionEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::TransactionAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::TransactionNotDeleted(_) => StatusCode::CONFLICT,
            AppError::TransactionLinkedToPrizePayout(_) => StatusCode::CONFLICT,
            AppError::TransactionInvalidType(_) => StatusCode::BAD_REQUEST,
            AppError::TransactionInvalidPaymentMethod(_) => StatusCode::BAD_REQUEST,
            AppError::TransactionAmountZero => StatusCode::BAD_REQUEST,
            AppError::TransactionInvalidAmountForType { .. } => StatusCode::BAD_REQUEST,
            AppError::TransactionInvalidDate => StatusCode::BAD_REQUEST,
            AppError::PrizeRankNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PrizeRankAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::PrizeRankNotDeleted(_) => StatusCode::CONFLICT,
            AppError::PrizeRankPairAlreadyExists => StatusCode::CONFLICT,
            AppError::PrizeRankInvalidRank => StatusCode::BAD_REQUEST,
            AppError::PrizeRankNotConfigured(_) => StatusCode::BAD_REQUEST,
            AppError::PrizeRankRankFull { .. } => StatusCode::CONFLICT,
            AppError::PrizeRankPaid(_) => StatusCode::CONFLICT,
            AppError::PrizeRankAlreadyPaid(_) => StatusCode::CONFLICT,
            AppError::PrizeRankNotPaid(_) => StatusCode::CONFLICT,
            AppError::TournamentPrizeNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TournamentPrizeAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::TournamentPrizeNotDeleted(_) => StatusCode::CONFLICT,
            AppError::TournamentPrizeRankAlreadyExists => StatusCode::CONFLICT,
            AppError::TournamentPrizeInvalidRank => StatusCode::BAD_REQUEST,
            AppError::TournamentPrizeInvalidAmount => StatusCode::BAD_REQUEST,
            AppError::TournamentPrizeInvalidMaxPairs => StatusCode::BAD_REQUEST,
            AppError::TournamentPrizeInUse { .. } => StatusCode::CONFLICT,
            AppError::Database => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            AppError::RateLimitUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            AppError::PasswordHash => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
        };

        let retry_after_seconds = match &self {
            Self::RateLimited {
                retry_after_seconds,
            } => Some(*retry_after_seconds),
            Self::RateLimitUnavailable => Some(RATE_LIMIT_UNAVAILABLE_RETRY_AFTER_SECONDS),
            _ => None,
        };
        let error_response = ErrorResponse::new(self.to_string(), serde_json::json!({}));
        let mut response = (status, Json(error_response)).into_response();

        if let Some(retry_after_seconds) = retry_after_seconds {
            if let Ok(value) = HeaderValue::from_str(&retry_after_seconds.to_string()) {
                response.headers_mut().insert(header::RETRY_AFTER, value);
            }
        }

        response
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unexpected_database_errors_use_generic_external_message() {
        let sensitive_detail = "secret_table sensitive-user@example.com SQLSTATE XX999";
        let error = AppError::from_db_err(sea_orm::DbErr::Custom(format!(
            "database internals exposed: {sensitive_detail}"
        )));

        assert!(matches!(error, AppError::Database));
        let response = error.into_response();
        assert_eq!(StatusCode::INTERNAL_SERVER_ERROR, response.status());
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body should collect");
        let body = String::from_utf8(body.to_vec()).expect("response body should be utf8");

        assert!(body.contains("Database operation failed"));
        assert!(!body.contains("secret_table"));
        assert!(!body.contains("sensitive-user@example.com"));
        assert!(!body.contains("SQLSTATE"));
    }

    #[test]
    fn group_standing_not_found_is_not_found_and_identifies_group_and_pair() {
        let group_id = uuid::Uuid::new_v4();
        let pair_id = uuid::Uuid::new_v4();
        let error = AppError::GroupStandingNotFound { group_id, pair_id };

        assert_eq!(
            error.to_string(),
            format!("Group standing not found for group {group_id} and pair {pair_id}")
        );
        assert_eq!(StatusCode::NOT_FOUND, error.into_response().status());
    }

    #[test]
    fn database_log_message_redacts_quoted_literals() {
        assert_eq!(
            redact_quoted_literals(
                "invalid input value for enum status: \"sensitive-value\"; detail: 'hidden'"
            ),
            "invalid input value for enum status: [redacted]; detail: [redacted]"
        );
        assert_eq!(
            redact_quoted_literals("value: \"quoted\" injected\nnewline"),
            "value: [redacted] injected newline"
        );
    }

    #[test]
    fn client_error_sqlstates_are_identified_for_log_severity() {
        for sqlstate in ["23505", "23503", "23502", "23514"] {
            let details = DatabaseErrorDetails {
                sqlstate: Some(sqlstate.to_string()),
                ..DatabaseErrorDetails::default()
            };
            assert!(details.maps_to_client_error());
        }

        let unexpected = DatabaseErrorDetails {
            sqlstate: Some("XX999".to_string()),
            ..DatabaseErrorDetails::default()
        };
        assert!(!unexpected.maps_to_client_error());
    }

    #[test]
    fn unexpected_database_error_display_is_generic() {
        let error = AppError::from_db_err(sea_orm::DbErr::Custom(
            "relation private_schema.private_table does not exist".to_string(),
        ));

        assert_eq!(error.to_string(), "Database operation failed");
    }

    #[test]
    fn rate_limit_unavailable_response_is_generic_and_retryable() {
        let response = AppError::RateLimitUnavailable.into_response();
        assert_eq!(StatusCode::SERVICE_UNAVAILABLE, response.status());
        assert_eq!(
            Some(&HeaderValue::from_static("5")),
            response.headers().get(header::RETRY_AFTER)
        );
    }
}
