use chrono::{DateTime, Utc};
use uuid::Uuid;

// TODO: Fields are used in infrastructure layer mapping (sea_player_pair_repository.rs) but not directly in domain model after optimization
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct PlayerPair {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player1_id: Uuid,
    pub player2_id: Uuid,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct PlayerPairWithPlayers {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player1_id: Uuid,
    pub player1_name: String,
    pub player2_id: Uuid,
    pub player2_name: String,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
