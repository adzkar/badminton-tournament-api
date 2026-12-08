use crate::domain::pagination;
use serde::Serialize;

// --- Success Response Wrapper ---

#[derive(Serialize)]
pub struct SuccessResponse<T> {
    pub message: String,
    pub data: T,
}

impl<T> SuccessResponse<T> {
    pub fn new(message: impl Into<String>, data: T) -> Self {
        Self {
            message: message.into(),
            data,
        }
    }
}

// --- List Response Wrapper ---

#[derive(Serialize)]
pub struct ListResponse<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

impl<T> ListResponse<T> {
    /// `page` and `limit` take the requested values; the response reports the
    /// effective ones.
    pub fn new(items: Vec<T>, total: i64, page: i64, limit: i64) -> Self {
        let (page, limit) = pagination::normalize(
            u64::try_from(page).unwrap_or(i64::MAX as u64),
            u64::try_from(limit).unwrap_or(i64::MAX as u64),
        );
        Self {
            items,
            total,
            page: page as i64,
            limit: limit as i64,
        }
    }
}

// --- Error Response Wrapper ---

#[derive(Serialize)]
pub struct ErrorResponse {
    pub message: String,
    pub error: serde_json::Value,
}

impl ErrorResponse {
    pub fn new(message: impl Into<String>, error: impl Into<serde_json::Value>) -> Self {
        Self {
            message: message.into(),
            error: error.into(),
        }
    }
}
