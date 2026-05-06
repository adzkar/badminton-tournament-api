use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PrizeRank {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub rank: i32,
    pub pair_id: Uuid,
    pub gross_amount: i32,
    pub shuttle_deduction: i32,
    pub net_amount: i32,
    pub created_at: DateTime<Utc>,
    // TODO: Field is used in infrastructure layer mapping (sea_prize_rank_repository.rs) but not directly in domain model
    #[allow(dead_code)]
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
