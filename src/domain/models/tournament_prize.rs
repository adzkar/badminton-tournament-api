use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Prize configuration for one rank of a tournament (ADR-0011, ADR-0012).
#[derive(Debug, Clone)]
pub struct TournamentPrize {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub rank: i32,
    /// Gross amount each pair holding this rank receives.
    pub amount: i32,
    /// Maximum number of live prize ranks (pairs) allowed at this rank.
    pub max_pairs: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
