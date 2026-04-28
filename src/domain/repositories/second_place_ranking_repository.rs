use crate::domain::models::second_place_ranking::{SecondPlaceRanking, Advancement};
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait SecondPlaceRankingRepository: Send + Sync {
    async fn list_by_tournament(&self, tournament_id: Uuid) -> Result<Vec<SecondPlaceRanking>, AppError>;
    async fn find_by_pair(&self, pair_id: Uuid) -> Result<Option<SecondPlaceRanking>, AppError>;
    async fn create_or_update(&self, ranking: SecondPlaceRanking) -> Result<SecondPlaceRanking, AppError>;
    async fn set_rank_and_advancement(
        &self,
        pair_id: Uuid,
        rank: i16,
        advancement: Advancement,
    ) -> Result<SecondPlaceRanking, AppError>;
    async fn reset_tournament(&self, tournament_id: Uuid) -> Result<(), AppError>;
}
