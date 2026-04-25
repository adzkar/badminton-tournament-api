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
#[allow(dead_code)]
pub struct ListResponse<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
}

impl<T> ListResponse<T> {
    #[allow(dead_code)]
    pub fn new(items: Vec<T>, total: i64, page: i64, limit: i64) -> Self {
        Self {
            items,
            total,
            page,
            limit,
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
