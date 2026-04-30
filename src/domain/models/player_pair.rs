use crate::api::dto::player_pair_dto::PlayerPairStatus;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PlayerRegistrationInfo {
    pub registered: bool,
    pub registered_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct PlayerPairWithPlayers {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player1_id: Uuid,
    pub player1_name: String,
    pub player1_community_id: Uuid,
    pub player1_community_name: String,
    pub player1_registration: PlayerRegistrationInfo,
    pub player2_id: Uuid,
    pub player2_name: String,
    pub player2_community_id: Uuid,
    pub player2_community_name: String,
    pub player2_registration: PlayerRegistrationInfo,
    pub status: PlayerPairStatus,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
