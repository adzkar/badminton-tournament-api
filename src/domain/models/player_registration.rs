use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PlayerRegistration {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player_id: Uuid,
    pub registered_at: DateTime<Utc>,
    pub registered_by: String,
    pub device_info: Option<String>,
}
