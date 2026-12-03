use bcrypt::{hash, verify, DEFAULT_COST};

use crate::error::AppError;

/// Hash a password without blocking Tokio async worker threads.
pub async fn hash_password(password: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || hash(&password, DEFAULT_COST))
        .await
        .map_err(|_| AppError::PasswordHash)?
        .map_err(|_| AppError::PasswordHash)
}

/// Verify a password hash without blocking Tokio async worker threads.
pub async fn verify_password(password: String, password_hash: String) -> Result<bool, AppError> {
    tokio::task::spawn_blocking(move || verify(&password, &password_hash))
        .await
        .map_err(|_| AppError::PasswordHash)?
        .map_err(|_| AppError::PasswordHash)
}
