use crate::domain::models::round::RoundWithPhase;
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct RoundListParams {
    pub page: u64,
    pub page_size: u64,
    pub phase_id: Uuid,
    pub include_deleted: bool,
    pub search: Option<String>,
}

#[async_trait]
pub trait RoundRepository: Send + Sync {
    async fn list_with_phase(
        &self,
        params: RoundListParams,
    ) -> Result<Vec<RoundWithPhase>, AppError>;
    async fn count(
        &self,
        phase_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
    ) -> Result<u64, AppError>;
    async fn find_by_id_with_phase(&self, id: Uuid) -> Result<RoundWithPhase, AppError>;
    async fn find_by_id_with_phase_including_deleted(
        &self,
        id: Uuid,
    ) -> Result<RoundWithPhase, AppError>;
    async fn create(
        &self,
        phase_id: Uuid,
        name: String,
        sequence: i16,
    ) -> Result<RoundWithPhase, AppError>;
    async fn update(
        &self,
        id: Uuid,
        name: Option<String>,
        sequence: Option<i16>,
    ) -> Result<RoundWithPhase, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<RoundWithPhase, AppError>;
}
