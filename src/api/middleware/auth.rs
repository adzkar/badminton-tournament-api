use crate::error::AppError;
use crate::services::auth_service::AuthService;
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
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

    let fresh_claims = auth_service.authenticate_token(auth_header).await?;

    // Store database-fresh claims in request extensions for handlers to use.
    request.extensions_mut().insert(fresh_claims);

    Ok(next.run(request).await)
}
