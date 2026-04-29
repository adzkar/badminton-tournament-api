use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Round {
    pub id: Uuid,
    pub phase_id: Uuid,
    pub name: String,
    pub sequence: i16,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct RoundWithPhase {
    pub id: Uuid,
    pub phase_id: Uuid,
    pub phase_name: String,
    pub name: String,
    pub sequence: i16,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
