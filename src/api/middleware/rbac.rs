use crate::error::AppError;
use crate::services::auth_service::Claims;
use axum::{extract::Request, middleware::Next, response::Response};

/// Middleware to check if user can access tournaments (superadmin only)
pub async fn require_superadmin(request: Request, next: Next) -> Result<Response, AppError> {
    let claims = request
        .extensions()
        .get::<Claims>()
        .ok_or(AppError::Unauthorized)?;

    if !claims.roles.contains(&"superadmin".to_string()) {
        return Err(AppError::Forbidden);
    }

    Ok(next.run(request).await)
}

/// Middleware to check if user can perform write operations (admin or superadmin)
pub async fn require_admin_or_superadmin(
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let claims = request
        .extensions()
        .get::<Claims>()
        .ok_or(AppError::Unauthorized)?;

    let is_admin = claims.roles.contains(&"admin".to_string());
    let is_superadmin = claims.roles.contains(&"superadmin".to_string());

    if !is_admin && !is_superadmin {
        return Err(AppError::Forbidden);
    }

    Ok(next.run(request).await)
}
