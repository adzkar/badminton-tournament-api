use crate::domain::models::prize_rank::PrizeRank;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct PrizeRankListParams {
    pub page: u64,
    pub page_size: u64,
    pub tournament_id: Uuid,
    pub include_deleted: bool,
}

/// Placement for a new prize rank. Money is not client input: the repository
/// derives it from the locked rank configuration and the pair's unpaid shuttle
/// balance (ADR-0011, ADR-0012).
#[derive(Clone)]
pub struct PrizeRankCreateParams {
    pub tournament_id: Uuid,
    pub rank: i32,
    pub pair_id: Uuid,
    /// Sum of both players' shuttle-bucket outstanding from billing.
    pub pair_shuttle_outstanding: i64,
}

#[derive(Clone)]
pub struct PrizeRankUpdateParams {
    pub rank: Option<i32>,
    pub pair_id: Option<Uuid>,
    /// Shuttle-bucket outstanding of the effective pair after the update.
    pub pair_shuttle_outstanding: i64,
}

#[async_trait]
pub trait PrizeRankRepository: Send + Sync {
    async fn list(&self, params: PrizeRankListParams) -> Result<Vec<PrizeRank>, AppError>;
    async fn count(&self, tournament_id: Uuid, include_deleted: bool) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<PrizeRank, AppError>;
    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<PrizeRank, AppError>;
    async fn find_by_pair_id(
        &self,
        tournament_id: Uuid,
        pair_id: Uuid,
    ) -> Result<Option<PrizeRank>, AppError>;
    /// Insert under the rank configuration lock. Rejects an unconfigured rank
    /// and a rank that already holds `max_pairs` live rows.
    async fn create(&self, params: PrizeRankCreateParams) -> Result<PrizeRank, AppError>;
    /// Update placement under the row lock and the effective rank's
    /// configuration lock, refreshing the stored amounts.
    async fn update(&self, id: Uuid, params: PrizeRankUpdateParams) -> Result<PrizeRank, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    /// Restore under the rank configuration lock with the same bounds as
    /// create, refreshing the stored amounts.
    async fn restore(&self, id: Uuid, pair_shuttle_outstanding: i64)
        -> Result<PrizeRank, AppError>;
}
