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
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::auth_dto::{LoginDto, LoginResponseDto, UserProfileDto};
use crate::domain::repositories::user_repository::UserRepository;
use crate::error::AppError;

pub struct AuthService {
    user_repo: Arc<dyn UserRepository>,
    jwt_secret: String,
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

    /// Decode a bearer token and validate it against current user and role state.
    ///
    /// Token validation errors are deliberately collapsed into `Unauthorized`; the JWT secret
    /// and detailed decode diagnostics are never exposed to clients.
    pub async fn authenticate_token(&self, token: &str) -> Result<Claims, AppError> {
        let token_data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(self.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .map_err(|error| {
            tracing::debug!(error = %error, "authentication token rejected");
            AppError::Unauthorized
        })?;

        self.fresh_claims(&token_data.claims).await
    }

    /// Validate token claims against the user's current authentication state.
    ///
    /// Signed JWT claims prove only that the subject authenticated when the token was minted.
    /// This lookup replaces stale embedded email and role claims with current database state so
    /// deletion and demotion take effect immediately.
    async fn fresh_claims(&self, claims: &Claims) -> Result<Claims, AppError> {
        let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)?;
        let user = match self.user_repo.find_by_id(user_id).await {
            Ok(user) => user,
            Err(AppError::UserNotFound(_)) => return Err(AppError::Unauthorized),
            Err(error) => return Err(error),
        };
        let roles = self.user_repo.find_roles_by_user_id(user.id).await?;
        let role_names: Vec<String> = roles.iter().map(|role| role.name.clone()).collect();

        Ok(Claims {
            sub: user.id.to_string(),
            email: user.email,
            roles: role_names,
            exp: claims.exp,
        })
    }

    pub async fn get_profile(&self, user_id: Uuid) -> Result<UserProfileDto, AppError> {
        let user = self.user_repo.find_by_id(user_id).await?;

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
