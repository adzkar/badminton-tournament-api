use super::common_dto::{default_page, default_page_size};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct TransactionTypeListQueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
}

#[derive(Serialize)]
pub struct TransactionTypeDto {
    pub id: i16,
    pub name: String,
}
