use crate::domain::models::group_member::GroupMember;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait GroupMemberRepository: Send + Sync {
    async fn list_by_group(&self, group_id: Uuid) -> Result<Vec<GroupMember>, AppError>;
    async fn create(&self, group_id: Uuid, pair_id: Uuid) -> Result<GroupMember, AppError>;
    async fn delete_by_group(&self, group_id: Uuid) -> Result<(), AppError>;
    async fn delete_by_pair(&self, pair_id: Uuid) -> Result<(), AppError>;
}
