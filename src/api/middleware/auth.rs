use crate::error::AppError;
use crate::services::auth_service::{AuthService, Claims};
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{decode, DecodingKey, Validation};
use std::sync::Arc;

/// JWT authentication middleware function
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
    eprintln!("DEBUG: JWT secret length: {}", secret.len());

    let token_data = decode::<Claims>(
        auth_header,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|e| {
        eprintln!("DEBUG: Token decode error: {:?}", e);
        AppError::Unauthorized
    })?;

    eprintln!(
        "DEBUG: Token validated for user: {}",
        token_data.claims.email
    );

    // Store claims in request extensions for handlers to use
    request.extensions_mut().insert(token_data.claims);

    Ok(next.run(request).await)
}
