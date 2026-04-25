use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Tournament {
    pub id: Uuid,
    pub name: String,
    pub started_at: Option<chrono::NaiveDate>,
    pub ended_at: Option<chrono::NaiveDate>,
    pub registration_fee: i32,
    pub shuttle_deposit: i32,
    pub shuttle_price: i32,
    pub status: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // TODO: Field is used in infrastructure layer mapping (sea_tournament_repository.rs) but not directly in domain model
    #[allow(dead_code)]
    pub deleted_at: Option<DateTime<Utc>>,
}
