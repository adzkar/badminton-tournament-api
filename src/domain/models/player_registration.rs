use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub enum RegisteredBy {
    Player,
    Admin,
    Superadmin,
}

impl RegisteredBy {
    pub fn as_str(&self) -> &'static str {
        match self {
            RegisteredBy::Player => "self",
            RegisteredBy::Admin => "admin",
            RegisteredBy::Superadmin => "superadmin",
        }
    }

    pub fn from_str(s: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "self" => Ok(RegisteredBy::Player),
            "admin" => Ok(RegisteredBy::Admin),
            "superadmin" => Ok(RegisteredBy::Superadmin),
            _ => Err(format!("Invalid registered_by value: {}", s)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlayerRegistration {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player_id: Uuid,
    pub registered_at: DateTime<Utc>,
    // TODO: Field is used in infrastructure layer mapping (sea_player_registration_repository.rs) and passed through service layer
    #[allow(dead_code)]
    pub registered_by: RegisteredBy,
    // TODO: Field is used in infrastructure layer mapping (sea_player_registration_repository.rs) and passed through service layer
    #[allow(dead_code)]
    pub device_info: Option<String>,
}
