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

    pub async fn compute_second_place_rankings(
        &self,
        tournament_id: Uuid,
        _user_id: Option<Uuid>,
        _is_superadmin: bool,
    ) -> Result<Vec<SecondPlaceRanking>, AppError> {
        // TODO: Add RBAC check for tournament access

        // TODO: Implement second place ranking computation logic:
        // 1. Fetch all groups in the tournament's group phase
        // 2. For each group, get the second-place finisher (position = 2)
        // 3. Sort second-place finishers by: wins (desc), pd (desc), pf (desc)
        // 4. Assign ranks (1, 2, 3, etc.)
        // 5. Determine advancement based on phase.second_place_slots:
        //    - Top N ranks: direct_knockout
        //    - Next ranks: playoff (if playoff phase exists)
        //    - Remaining: eliminated
        // 6. Update or create rankings for each second-place finisher

        // For now, return existing rankings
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
