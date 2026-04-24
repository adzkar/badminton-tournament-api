use crate::domain::models::role::Role;
use crate::domain::models::user::User;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, AppError>;
    async fn find_roles_by_user_id(&self, user_id: Uuid) -> Result<Vec<Role>, AppError>;
    async fn create(
        &self,
        email: String,
        password_hash: String,
        name: String,
    ) -> Result<User, AppError>;
    async fn assign_role(&self, user_id: Uuid, role_id: i16) -> Result<(), AppError>;
}
