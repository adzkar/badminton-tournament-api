use crate::domain::models::group_standing::{GroupStanding, TiebreakMethod};
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait GroupStandingRepository: Send + Sync {
    async fn list_by_group(&self, group_id: Uuid) -> Result<Vec<GroupStanding>, AppError>;
    async fn list_by_tournament(&self, tournament_id: Uuid)
        -> Result<Vec<GroupStanding>, AppError>;
    // TODO: Method will be used for finding specific standings in future implementations
    #[allow(dead_code)]
    async fn find_by_group_and_pair(
        &self,
        group_id: Uuid,
        pair_id: Uuid,
    ) -> Result<Option<GroupStanding>, AppError>;
    // TODO: Method will be used for upsert operations in future implementations
    #[allow(dead_code)]
    async fn create_or_update(&self, standing: GroupStanding) -> Result<GroupStanding, AppError>;
    // TODO: Method will be used for updating standing statistics in future implementations
    #[allow(dead_code)]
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
    // TODO: Method will be used for positioning and tiebreak handling in future implementations
    #[allow(dead_code)]
    async fn set_position(
        &self,
        group_id: Uuid,
        pair_id: Uuid,
        position: i16,
        tiebreak_method: Option<TiebreakMethod>,
    ) -> Result<GroupStanding, AppError>;
    // TODO: Method will be used for resetting group standings in future implementations
    #[allow(dead_code)]
    async fn reset_group(&self, group_id: Uuid) -> Result<(), AppError>;
    // TODO: Method will be used for match completion validation in future implementations
    #[allow(dead_code)]
    async fn check_all_group_matches_complete(&self, group_id: Uuid) -> Result<bool, AppError>;
}
