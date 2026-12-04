use crate::domain::models::role::Role;
use crate::domain::models::user::User;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct UserListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
    pub include_deleted: bool,
}

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn list(&self, params: UserListParams) -> Result<Vec<User>, AppError>;
    async fn count(&self, search: Option<&str>, include_deleted: bool) -> Result<u64, AppError>;
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<User, AppError>;
    async fn find_roles_by_user_id(&self, user_id: Uuid) -> Result<Vec<Role>, AppError>;
    async fn find_tournament_ids_by_user_id(&self, user_id: Uuid) -> Result<Vec<Uuid>, AppError>;
    async fn create(
        &self,
        email: String,
        password_hash: String,
        name: String,
    ) -> Result<User, AppError>;
    /// Create a user, role assignment, and optional tournament-admin assignments atomically.
    async fn create_with_assignments(
        &self,
        email: String,
        password_hash: String,
        name: String,
        role_id: i16,
        tournament_ids: Option<Vec<Uuid>>,
    ) -> Result<User, AppError>;
    async fn update(
        &self,
        id: Uuid,
        name: Option<String>,
        email: Option<String>,
    ) -> Result<User, AppError>;
    /// Update user fields and replace role/tournament-admin assignments in one transaction.
    async fn update_with_assignments(
        &self,
        id: Uuid,
        name: Option<String>,
        email: Option<String>,
        role_id: Option<i16>,
        tournament_ids: Option<Vec<Uuid>>,
    ) -> Result<User, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<User, AppError>;
    async fn assign_role(&self, user_id: Uuid, role_id: i16) -> Result<(), AppError>;
    async fn update_role(&self, user_id: Uuid, role_id: i16) -> Result<(), AppError>;
    async fn assign_tournament_admins(
        &self,
        user_id: Uuid,
        tournament_ids: Vec<Uuid>,
    ) -> Result<(), AppError>;
    async fn remove_all_tournament_admins(&self, user_id: Uuid) -> Result<(), AppError>;
}
