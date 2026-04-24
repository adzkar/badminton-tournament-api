use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String, // user UUID as string
    pub email: String,
    pub roles: Vec<String>,
    pub exp: usize, // Unix timestamp expiry
}

use bcrypt::verify;
use chrono::Utc;
use jsonwebtoken::{encode, EncodingKey, Header};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::auth_dto::{LoginDto, LoginResponseDto, UserProfileDto};
use crate::domain::repositories::user_repository::UserRepository;
use crate::error::AppError;

pub struct AuthService {
    user_repo: Arc<dyn UserRepository>,
    pub jwt_secret: String,
}

impl AuthService {
    pub fn new(user_repo: Arc<dyn UserRepository>, jwt_secret: String) -> Self {
        Self {
            user_repo,
            jwt_secret,
        }
    }

    pub async fn login(&self, dto: LoginDto) -> Result<LoginResponseDto, AppError> {
        // 1. Look up user by email
        let user = self
            .user_repo
            .find_by_email(&dto.email)
            .await?
            .ok_or(AppError::InvalidCredentials)?;

        // 2. Verify password against bcrypt hash
        let valid =
            verify(&dto.password, &user.password_hash).map_err(|_| AppError::PasswordHash)?;

        if !valid {
            return Err(AppError::InvalidCredentials);
        }

        // 3. Fetch user roles
        let roles = self.user_repo.find_roles_by_user_id(user.id).await?;
        let role_names: Vec<String> = roles.iter().map(|r| r.name.clone()).collect();

        // 4. Mint JWT — 24 hour expiry
        let exp = (Utc::now() + chrono::Duration::hours(24)).timestamp() as usize;

        let claims = Claims {
            sub: user.id.to_string(),
            email: user.email.clone(),
            roles: role_names.clone(),
            exp,
        };

        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.jwt_secret.as_bytes()),
        )
        .map_err(|_| AppError::TokenCreation)?;

        // 5. Return token + user info in one response
        Ok(LoginResponseDto {
            token,
            user: UserProfileDto {
                id: user.id,
                name: user.name,
                email: user.email,
                roles: role_names,
                created_at: user.created_at,
                updated_at: user.updated_at,
            },
        })
    }

    pub async fn get_profile(&self, user_id: Uuid) -> Result<UserProfileDto, AppError> {
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or(AppError::UserNotFound(user_id))?;

        let roles = self.user_repo.find_roles_by_user_id(user.id).await?;
        let role_names: Vec<String> = roles.iter().map(|r| r.name.clone()).collect();

        Ok(UserProfileDto {
            id: user.id,
            name: user.name,
            email: user.email,
            roles: role_names,
            created_at: user.created_at,
            updated_at: user.updated_at,
        })
    }

    pub async fn register(
        &self,
        email: String,
        password: String,
        name: String,
    ) -> Result<UserProfileDto, AppError> {
        // Check if email already exists
        if self.user_repo.find_by_email(&email).await?.is_some() {
            return Err(AppError::EmailAlreadyTaken(email));
        }

        // Hash password
        let password_hash =
            bcrypt::hash(&password, bcrypt::DEFAULT_COST).map_err(|_| AppError::PasswordHash)?;

        // Create user
        let user = self.user_repo.create(email, password_hash, name).await?;

        // Assign default role (user)
        let user_role = crate::domain::models::role::Role {
            id: 2,
            name: "user".to_string(),
        };
        self.user_repo.assign_role(user.id, user_role.id).await?;

        let roles = self.user_repo.find_roles_by_user_id(user.id).await?;
        let role_names: Vec<String> = roles.iter().map(|r| r.name.clone()).collect();

        Ok(UserProfileDto {
            id: user.id,
            name: user.name,
            email: user.email,
            roles: role_names,
            created_at: user.created_at,
            updated_at: user.updated_at,
        })
    }
}
