use crate::api::dto::player_pair_dto::PlayerPairStatus;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Return pair member IDs in the canonical storage order required by DG-14.
///
/// Canonical ordering makes reversed representations of the same pair identical for
/// uniqueness enforcement while preserving the unchanged tuple for a self-pair so validation
/// can still reject it explicitly.
pub fn canonical_player_order(player1_id: Uuid, player2_id: Uuid) -> (Uuid, Uuid) {
    if player1_id <= player2_id {
        (player1_id, player2_id)
    } else {
        (player2_id, player1_id)
    }
}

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
