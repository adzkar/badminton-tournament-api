use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::second_place_ranking::SecondPlaceRanking;
use crate::domain::repositories::second_place_ranking_repository::SecondPlaceRankingRepository;
use crate::error::AppError;

pub struct SecondPlaceRankingService {
    ranking_repo: Arc<dyn SecondPlaceRankingRepository>,
}

impl SecondPlaceRankingService {
    pub fn new(ranking_repo: Arc<dyn SecondPlaceRankingRepository>) -> Self {
        Self { ranking_repo }
    }

    pub async fn list_by_tournament(
        &self,
        tournament_id: Uuid,
        _user_id: Option<Uuid>,
        _is_superadmin: bool,
    ) -> Result<Vec<SecondPlaceRanking>, AppError> {
        // TODO: Add RBAC check for tournament access
        self.ranking_repo.list_by_tournament(tournament_id).await
    }

    // TODO: Method will be used for resetting tournament rankings in future implementations
    #[allow(dead_code)]
    pub async fn reset_tournament(
        &self,
        tournament_id: Uuid,
        _user_id: Option<Uuid>,
        _is_superadmin: bool,
    ) -> Result<(), AppError> {
        // TODO: Add RBAC check for tournament access
        self.ranking_repo.reset_tournament(tournament_id).await
    }
}
