use crate::domain::models::group::Group;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct GroupListParams {
    pub page: u64,
    pub page_size: u64,
    pub tournament_id: Uuid,
    pub include_deleted: bool,
    pub search: Option<String>,
}

#[async_trait]
pub trait GroupRepository: Send + Sync {
    async fn list(&self, params: GroupListParams) -> Result<Vec<Group>, AppError>;
    /// List every active group in a tournament without applying list pagination.
    async fn list_by_tournament(&self, tournament_id: Uuid) -> Result<Vec<Group>, AppError>;
    async fn count(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
    ) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Group, AppError>;
    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Group, AppError>;
    async fn create(&self, tournament_id: Uuid, name: String) -> Result<Group, AppError>;
    /// Create a group and all initial member rows in one transaction.
    async fn create_with_members(
        &self,
        tournament_id: Uuid,
        name: String,
        pair_ids: Vec<Uuid>,
    ) -> Result<Group, AppError>;
    async fn update(&self, id: Uuid, name: Option<String>) -> Result<Group, AppError>;
    /// Update the group name and atomically replace its member rows when supplied.
    async fn update_with_members(
        &self,
        id: Uuid,
        name: Option<String>,
        pair_ids: Option<Vec<Uuid>>,
    ) -> Result<Group, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<Group, AppError>;
    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError>;
}
