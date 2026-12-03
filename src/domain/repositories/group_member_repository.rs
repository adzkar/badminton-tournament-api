use crate::domain::models::group_member::GroupMember;
use crate::domain::models::player::Player;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct GroupMemberWithEnrichment {
    pub id: Uuid,
    pub pair_id: Uuid,
    pub player1: Player,
    pub player2: Player,
    pub player1_community: String,
    pub player2_community: String,
}

#[async_trait]
pub trait GroupMemberRepository: Send + Sync {
    async fn list_by_group_with_enrichment(
        &self,
        group_id: Uuid,
        exclude_deleted_related: bool,
    ) -> Result<Vec<GroupMemberWithEnrichment>, AppError>;
    async fn list_by_group_ids_with_enrichment(
        &self,
        group_ids: Vec<Uuid>,
        exclude_deleted_related: bool,
    ) -> Result<Vec<(Uuid, GroupMemberWithEnrichment)>, AppError>;
    async fn create(&self, group_id: Uuid, pair_id: Uuid) -> Result<GroupMember, AppError>;
    async fn delete_by_group(&self, group_id: Uuid) -> Result<(), AppError>;
    async fn find_group_by_pair(&self, pair_id: Uuid) -> Result<Option<Uuid>, AppError>;
}
