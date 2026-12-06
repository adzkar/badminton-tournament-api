use chrono::Utc;
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::second_place_ranking::{
    Advancement, SecondPlaceRanking, SecondPlaceRankingWithEnrichment,
};
use crate::domain::repositories::group_standing_repository::GroupStandingRepository;
use crate::domain::repositories::phase_repository::PhaseRepository;
use crate::domain::repositories::second_place_ranking_repository::SecondPlaceRankingRepository;
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

pub struct SecondPlaceRankingService {
    ranking_repo: Arc<dyn SecondPlaceRankingRepository>,
    standing_repo: Arc<dyn GroupStandingRepository>,
    phase_repo: Arc<dyn PhaseRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl SecondPlaceRankingService {
    pub fn new(
        ranking_repo: Arc<dyn SecondPlaceRankingRepository>,
        standing_repo: Arc<dyn GroupStandingRepository>,
        phase_repo: Arc<dyn PhaseRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            ranking_repo,
            standing_repo,
            phase_repo,
            access_policy,
        }
    }

    pub async fn list_by_tournament(
        &self,
        tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<SecondPlaceRankingWithEnrichment>, AppError> {
        self.access_policy
            .require_access(
                TournamentActor {
                    user_id,
                    is_superadmin,
                },
                tournament_id,
            )
            .await?;
        self.list_by_tournament_inner(tournament_id, false).await
    }

    /// List second-place rankings for the intentional public viewer surface.
    pub async fn list_public_by_tournament(
        &self,
        tournament_id: Uuid,
    ) -> Result<Vec<SecondPlaceRankingWithEnrichment>, AppError> {
        self.list_by_tournament_inner(tournament_id, true).await
    }

    async fn list_by_tournament_inner(
        &self,
        tournament_id: Uuid,
        exclude_deleted_related: bool,
    ) -> Result<Vec<SecondPlaceRankingWithEnrichment>, AppError> {
        self.ranking_repo
            .list_by_tournament_enriched(tournament_id, exclude_deleted_related)
            .await
    }

    pub async fn generate(
        &self,
        tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<SecondPlaceRanking>, AppError> {
        self.access_policy
            .require_access(
                TournamentActor {
                    user_id,
                    is_superadmin,
                },
                tournament_id,
            )
            .await?;

        // Get knockout phase to determine second_place_slots
        let knockout_phase = self
            .phase_repo
            .find_knockout_phase(tournament_id)
            .await?
            .ok_or(AppError::BadRequest(
                "No knockout phase found for tournament".to_string(),
            ))?;

        let second_place_slots = knockout_phase
            .second_place_slots
            .ok_or(AppError::BadRequest(
                "second_place_slots not set on knockout phase".to_string(),
            ))?;
        let has_playoff_phase = self.phase_repo.has_playoff_phase(tournament_id).await?;

        // Get all group standings for the tournament
        let all_standings = self
            .standing_repo
            .list_by_tournament(tournament_id, true)
            .await?;

        // Filter for second-place finishers (position = 2)
        let mut second_place_teams: Vec<_> = all_standings
            .into_iter()
            .filter(|s| s.position == Some(2))
            .collect();

        // Sort by tiebreakers: wins → pd → pf → pair_id
        second_place_teams.sort_by(|a, b| {
            b.wins
                .cmp(&a.wins)
                .then_with(|| b.pd.cmp(&a.pd))
                .then_with(|| b.pf.cmp(&a.pf))
                .then_with(|| a.pair_id.cmp(&b.pair_id))
        });

        let rankings = second_place_teams
            .iter()
            .enumerate()
            .map(|(rank, standing)| {
                let rank_i16 = (rank + 1) as i16;
                let advancement = if rank_i16 <= second_place_slots {
                    Advancement::DirectKnockout
                } else if has_playoff_phase {
                    Advancement::Playoff
                } else {
                    Advancement::Eliminated
                };

                SecondPlaceRanking {
                    id: Uuid::new_v4(),
                    tournament_id,
                    pair_id: standing.pair_id,
                    group_id: standing.group_id,
                    rank: Some(rank_i16),
                    advancement: Some(advancement),
                    updated_at: Utc::now(),
                }
            })
            .collect();

        self.ranking_repo
            .replace_tournament(tournament_id, rankings)
            .await
    }

    // TODO: Method will be used for resetting tournament rankings in future implementations
    #[allow(dead_code)]
    pub async fn reset_tournament(
        &self,
        tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        self.access_policy
            .require_access(
                TournamentActor {
                    user_id,
                    is_superadmin,
                },
                tournament_id,
            )
            .await?;
        self.ranking_repo.reset_tournament(tournament_id).await
    }
}
