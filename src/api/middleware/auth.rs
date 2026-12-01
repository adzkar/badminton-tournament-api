use crate::error::AppError;
use crate::services::auth_service::{AuthService, Claims};
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{decode, DecodingKey, Validation};
use std::sync::Arc;

/// JWT authentication middleware function - REQUIRES valid token
pub async fn auth_middleware(
    State(auth_service): State<Arc<AuthService>>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let auth_header = request
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .ok_or(AppError::Unauthorized)?;

    let secret = &auth_service.jwt_secret;

    let token_data = decode::<Claims>(
        auth_header,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|e| {
        eprintln!("DEBUG: Token decode error: {:?}", e);
        AppError::Unauthorized
    })?;

    // Store claims in request extensions for handlers to use
    request.extensions_mut().insert(token_data.claims);

    Ok(next.run(request).await)
}

/// Optional JWT authentication middleware - extracts claims if present, but doesn't reject if absent
/// Used for public endpoints that work both with and without authentication
pub async fn optional_auth_middleware(
    State(auth_service): State<Arc<AuthService>>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    // Try to extract and validate token if present
    if let Some(auth_header) = request
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
    {
        let secret = &auth_service.jwt_secret;

        // Try to decode the token, but don't reject if invalid - just continue without claims
        if let Ok(token_data) = decode::<Claims>(
            auth_header,
            &DecodingKey::from_secret(secret.as_bytes()),
            &Validation::default(),
        ) {
            // Store claims in request extensions for handlers to use
            request.extensions_mut().insert(token_data.claims);
        }
    }

    Ok(next.run(request).await)
}
