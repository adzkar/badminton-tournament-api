use axum::{extract::State, Extension, Json};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::auth_dto::{LoginDto, LoginResponseDto, RegisterDto, UserProfileDto};
use crate::api::dto::response_dto::SuccessResponse;
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::{AuthService, Claims};

/// POST /auth/login
/// Returns JWT token + user info on success.
pub async fn login(
    State(auth_service): State<Arc<AuthService>>,
    JsonExtractor(dto): JsonExtractor<LoginDto>,
) -> Result<Json<SuccessResponse<LoginResponseDto>>, AppError> {
    let response = auth_service.login(dto).await?;
    Ok(Json(SuccessResponse::new("Login successful", response)))
}

/// POST /auth/register
/// Creates a new user account and returns user profile.
pub async fn register(
    State(auth_service): State<Arc<AuthService>>,
    JsonExtractor(dto): JsonExtractor<RegisterDto>,
) -> Result<Json<SuccessResponse<UserProfileDto>>, AppError> {
    let profile = auth_service
        .register(dto.email, dto.password, dto.name)
        .await?;
    Ok(Json(SuccessResponse::new(
        "Registration successful",
        profile,
    )))
}

/// POST /auth/logout
/// JWT is stateless — logout is a client-side operation (discard token).
/// This endpoint exists as a semantic contract for clients; it always returns 200.
pub async fn logout() -> Json<SuccessResponse<serde_json::Value>> {
    Json(SuccessResponse::new(
        "Logged out successfully",
        serde_json::json!({}),
    ))
}

/// GET /auth/profile
/// Protected — requires valid Bearer token.
pub async fn profile(
    State(auth_service): State<Arc<AuthService>>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<SuccessResponse<UserProfileDto>>, AppError> {
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)?;

    let profile = auth_service.get_profile(user_id).await?;
    Ok(Json(SuccessResponse::new(
        "Profile retrieved successfully",
        profile,
    )))
}
