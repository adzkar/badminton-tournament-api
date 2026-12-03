use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, Set,
    TransactionTrait,
};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::password_policy::password_meets_minimum_policy;
use crate::infrastructure::database::entities::{roles, user_roles, users};

/// Result of an idempotent superadmin bootstrap operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuperadminSeedOutcome {
    /// A new user was created and assigned the superadmin role.
    Created,
    /// An existing active user was assigned the missing superadmin role.
    RoleEnsured,
    /// An existing active user already had the superadmin role.
    AlreadyPresent,
}

/// Bootstrap failure that never includes the supplied password.
#[derive(Debug, Error)]
pub enum SuperadminSeedError {
    #[error("superadmin seed email must be a non-empty email address")]
    InvalidEmail,

    #[error("superadmin seed password must contain at least 12 characters")]
    WeakPassword,

    #[error("superadmin seed name must not be empty")]
    EmptyName,

    #[error("the email address is already used by a soft-deleted user")]
    EmailAlreadyInUse,

    #[error("superadmin role is missing from the roles table")]
    MissingSuperadminRole,

    #[error("password hashing failed")]
    PasswordHash,

    #[error("database error: {0}")]
    Database(#[from] DbErr),
}

/// Idempotently create or complete a superadmin account from explicit operator input.
///
/// This bootstrap path intentionally has no default credentials. If the user already exists,
/// the password is not changed; the operation only ensures the superadmin role assignment.
pub async fn ensure_superadmin(
    db: &DatabaseConnection,
    email: &str,
    password: &str,
    name: &str,
) -> Result<SuperadminSeedOutcome, SuperadminSeedError> {
    let email = email.trim();
    if email.is_empty() || !email.contains('@') {
        return Err(SuperadminSeedError::InvalidEmail);
    }
    if !password_meets_minimum_policy(password) {
        return Err(SuperadminSeedError::WeakPassword);
    }
    let name = name.trim();
    if name.is_empty() {
        return Err(SuperadminSeedError::EmptyName);
    }

    let txn = db.begin().await?;
    let superadmin_role = roles::Entity::find()
        .filter(roles::Column::Name.eq("superadmin"))
        .one(&txn)
        .await?
        .ok_or(SuperadminSeedError::MissingSuperadminRole)?;

    let existing_user = users::Entity::find()
        .filter(users::Column::Email.eq(email))
        .one(&txn)
        .await?;

    if let Some(user) = existing_user {
        if user.deleted_at.is_some() {
            return Err(SuperadminSeedError::EmailAlreadyInUse);
        }

        let assignment_exists = user_roles::Entity::find_by_id((user.id, superadmin_role.id))
            .one(&txn)
            .await?
            .is_some();

        if !assignment_exists {
            user_roles::ActiveModel {
                user_id: Set(user.id),
                role_id: Set(superadmin_role.id),
            }
            .insert(&txn)
            .await?;
            txn.commit().await?;
            return Ok(SuperadminSeedOutcome::RoleEnsured);
        }

        txn.commit().await?;
        return Ok(SuperadminSeedOutcome::AlreadyPresent);
    }

    let password_for_hash = password.to_string();
    let password_hash =
        tokio::task::spawn_blocking(move || bcrypt::hash(&password_for_hash, bcrypt::DEFAULT_COST))
            .await
            .map_err(|_| SuperadminSeedError::PasswordHash)?
            .map_err(|_| SuperadminSeedError::PasswordHash)?;
    let user_id = Uuid::new_v4();
    let now = chrono::Utc::now();

    users::ActiveModel {
        id: Set(user_id),
        name: Set(name.to_string()),
        email: Set(email.to_string()),
        password_hash: Set(password_hash),
        created_at: Set(now.into()),
        updated_at: Set(now.into()),
        deleted_at: Set(None),
    }
    .insert(&txn)
    .await?;

    user_roles::ActiveModel {
        user_id: Set(user_id),
        role_id: Set(superadmin_role.id),
    }
    .insert(&txn)
    .await?;

    txn.commit().await?;
    Ok(SuperadminSeedOutcome::Created)
}
