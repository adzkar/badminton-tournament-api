use crate::error::AppError;
use crate::services::auth_service::Claims;
use axum::{extract::Request, middleware::Next, response::Response};

/// Middleware to check if user has superadmin role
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

/// Middleware to check if user has admin or superadmin role (for tournament endpoints)
pub async fn require_admin_or_superadmin(
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let claims = request
        .extensions()
        .get::<Claims>()
        .ok_or(AppError::Unauthorized)?;

    if !claims.roles.contains(&"superadmin".to_string())
        && !claims.roles.contains(&"admin".to_string())
    {
        return Err(AppError::Forbidden);
    }
    Ok(next.run(request).await)
}
