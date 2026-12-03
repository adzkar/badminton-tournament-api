use super::common_dto::{default_page, default_page_size};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct GroupQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub include_deleted: bool,
}

#[derive(Serialize)]
pub struct GroupDto {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub name: String,
    pub members: Vec<GroupMemberDto>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
pub struct GroupMemberDto {
    pub id: Uuid,
    pub pair_id: Uuid,
    pub player1: PlayerInfo,
    pub player2: PlayerInfo,
}

#[derive(Serialize)]
pub struct PlayerInfo {
    pub id: Uuid,
    pub name: String,
    pub community: String,
}

#[derive(Deserialize)]
pub struct CreateGroupDto {
    pub name: String,
    pub pair_ids: Vec<Uuid>,
}

#[derive(Deserialize)]
pub struct UpdateGroupDto {
    pub name: Option<String>,
    pub pair_ids: Option<Vec<Uuid>>,
}
