use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Court {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub name: String,
    pub deleted_at: Option<DateTime<Utc>>,
}
