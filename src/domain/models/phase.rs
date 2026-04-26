use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Phase {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub phase_type: String,
    pub name: String,
    pub sequence: i16,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}
