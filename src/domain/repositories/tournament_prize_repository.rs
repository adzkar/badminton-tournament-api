use crate::domain::models::tournament_prize::TournamentPrize;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct TournamentPrizeCreateParams {
    pub tournament_id: Uuid,
    pub rank: i32,
    pub amount: i32,
    pub max_pairs: i32,
}

#[derive(Clone)]
pub struct TournamentPrizeUpdateParams {
    pub amount: Option<i32>,
    pub max_pairs: Option<i32>,
}

#[async_trait]
pub trait TournamentPrizeRepository: Send + Sync {
    /// List a tournament's prize configuration ordered by rank.
    async fn list(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
    ) -> Result<Vec<TournamentPrize>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<TournamentPrize, AppError>;
    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<TournamentPrize, AppError>;
    async fn create(
        &self,
        params: TournamentPrizeCreateParams,
    ) -> Result<TournamentPrize, AppError>;
    /// Update amount and/or `max_pairs` while holding the configuration row lock.
    /// Lowering `max_pairs` below the number of live prize ranks at that rank is rejected.
    async fn update(
        &self,
        id: Uuid,
        params: TournamentPrizeUpdateParams,
    ) -> Result<TournamentPrize, AppError>;
    /// Soft-delete while holding the configuration row lock.
    /// Rejected while live prize ranks still hold the rank.
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<TournamentPrize, AppError>;
}
