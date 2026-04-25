use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct RoleListQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
}

fn default_page() -> u64 {
    1
}

fn default_page_size() -> u64 {
    10
}

#[derive(Serialize)]
pub struct RoleListDto {
    pub id: i16,
    pub name: String,
}
