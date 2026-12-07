use crate::domain::models::phase::{Phase, PhaseType};
use crate::error::AppError;
use async_trait::async_trait;
use uuid::Uuid;

#[derive(Clone)]
pub struct PhaseListParams {
    pub page: u64,
    pub page_size: u64,
    pub tournament_id: Uuid,
    pub include_deleted: bool,
    pub search: Option<String>,
}

#[async_trait]
pub trait PhaseRepository: Send + Sync {
    async fn list(&self, params: PhaseListParams) -> Result<Vec<Phase>, AppError>;
    async fn count(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
    ) -> Result<u64, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Phase, AppError>;
    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Phase, AppError>;
    async fn find_knockout_phase(&self, tournament_id: Uuid) -> Result<Option<Phase>, AppError>;
    /// Return whether the tournament has at least one active playoff phase.
    async fn has_playoff_phase(&self, tournament_id: Uuid) -> Result<bool, AppError>;
    async fn create(
        &self,
        tournament_id: Uuid,
        phase_type: PhaseType,
        name: String,
        sequence: i16,
    ) -> Result<Phase, AppError>;
    async fn update(
        &self,
        id: Uuid,
        phase_type: Option<PhaseType>,
        name: Option<String>,
        sequence: Option<i16>,
        second_place_slots: Option<i16>,
    ) -> Result<Phase, AppError>;
    async fn delete(&self, id: Uuid) -> Result<(), AppError>;
    async fn restore(&self, id: Uuid) -> Result<Phase, AppError>;
    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError>;
}
