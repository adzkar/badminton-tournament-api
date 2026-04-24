use axum::{extract::State, Json};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::auth_dto::{LoginDto, LoginResponseDto, RegisterDto, UserProfileDto};
use crate::error::AppError;
use crate::services::auth_service::AuthService;

/// POST /auth/login
/// Returns JWT token + user info on success.
pub async fn login(
    State(auth_service): State<Arc<AuthService>>,
    Json(dto): Json<LoginDto>,
) -> Result<Json<LoginResponseDto>, AppError> {
    let response = auth_service.login(dto).await?;
    Ok(Json(response))
}

/// POST /auth/register
/// Creates a new user account and returns user profile.
pub async fn register(
    State(auth_service): State<Arc<AuthService>>,
    Json(dto): Json<RegisterDto>,
) -> Result<Json<UserProfileDto>, AppError> {
    let profile = auth_service
        .register(dto.email, dto.password, dto.name)
        .await?;
    Ok(Json(profile))
}

/// POST /auth/logout
/// JWT is stateless — logout is a client-side operation (discard token).
/// This endpoint exists as a semantic contract for clients; it always returns 200.
pub async fn logout() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "message": "Logged out successfully" }))
}

/// GET /auth/profile
/// Protected — requires valid Bearer token.
pub async fn profile(
    State(auth_service): State<Arc<AuthService>>,
    // TODO: Add AuthUser extractor when middleware is fixed
    user_id: String, // Temporary: will get from JWT token
) -> Result<Json<UserProfileDto>, AppError> {
    let user_id = Uuid::parse_str(&user_id).map_err(|_| AppError::Unauthorized)?;

    let profile = auth_service.get_profile(user_id).await?;
    Ok(Json(profile))
}
