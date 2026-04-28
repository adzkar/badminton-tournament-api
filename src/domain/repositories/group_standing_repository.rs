use crate::domain::models::group_standing::{GroupStanding, TiebreakMethod};
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait GroupStandingRepository: Send + Sync {
    async fn list_by_group(&self, group_id: Uuid) -> Result<Vec<GroupStanding>, AppError>;
    async fn find_by_group_and_pair(
        &self,
        group_id: Uuid,
        pair_id: Uuid,
    ) -> Result<Option<GroupStanding>, AppError>;
    async fn create_or_update(&self, standing: GroupStanding) -> Result<GroupStanding, AppError>;
    async fn update(
        &self,
        group_id: Uuid,
        pair_id: Uuid,
        matches_played: i16,
        wins: i16,
        losses: i16,
        pf: i16,
        pa: i16,
        pd: i16,
    ) -> Result<GroupStanding, AppError>;
    async fn set_position(
        &self,
        group_id: Uuid,
        pair_id: Uuid,
        position: i16,
        tiebreak_method: Option<TiebreakMethod>,
    ) -> Result<GroupStanding, AppError>;
    async fn reset_group(&self, group_id: Uuid) -> Result<(), AppError>;
    async fn check_all_group_matches_complete(&self, group_id: Uuid) -> Result<bool, AppError>;
}
