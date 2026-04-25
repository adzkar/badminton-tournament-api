use crate::domain::models::role::Role;
use crate::error::AppError;

#[async_trait::async_trait]
pub trait RoleRepository: Send + Sync {
    async fn list(&self, params: RoleListParams) -> Result<Vec<Role>, AppError>;
    async fn count(&self, search: Option<&str>) -> Result<u64, AppError>;
}

#[derive(Clone)]
pub struct RoleListParams {
    pub page: u64,
    pub page_size: u64,
    pub search: Option<String>,
}
