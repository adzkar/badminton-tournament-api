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

#[derive(Clone)]
pub struct PrizeRankCreateParams {
    pub tournament_id: Uuid,
    pub rank: i32,
    pub pair_id: Uuid,
    pub gross_amount: i32,
    pub shuttle_deduction: i32,
    pub net_amount: i32,
}

#[derive(Clone)]
pub struct PrizeRankUpdateParams {
    pub rank: Option<i32>,
    pub pair_id: Option<Uuid>,
    pub gross_amount: Option<i32>,
    pub shuttle_deduction: Option<i32>,
    pub net_amount: Option<i32>,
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
    async fn create(&self, params: PrizeRankCreateParams) -> Result<PrizeRank, AppError>;
    async fn update(&self, id: Uuid, params: PrizeRankUpdateParams) -> Result<PrizeRank, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<PrizeRank, AppError>;
}
