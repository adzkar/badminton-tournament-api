use chrono::{DateTime, Utc};
use std::str::FromStr;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub enum RegisteredBy {
    Player,
    Admin,
    SuperAdmin,
}

impl RegisteredBy {
    pub fn as_str(&self) -> &'static str {
        match self {
            RegisteredBy::Player => "self",
            RegisteredBy::Admin => "admin",
            RegisteredBy::SuperAdmin => "superadmin",
        }
    }
}

impl FromStr for RegisteredBy {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "self" => Ok(RegisteredBy::Player),
            "admin" => Ok(RegisteredBy::Admin),
            "superadmin" => Ok(RegisteredBy::SuperAdmin),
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
    pub registered_by: RegisteredBy,
    pub device_info: Option<String>,
}
