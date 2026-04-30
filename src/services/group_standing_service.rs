use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group::Group;
use crate::domain::models::group_standing::GroupStanding;
use crate::domain::repositories::group_repository::{GroupListParams, GroupRepository};
use crate::domain::repositories::group_standing_repository::GroupStandingRepository;
use crate::error::AppError;

pub struct GroupStandingService {
    standing_repo: Arc<dyn GroupStandingRepository>,
    group_repo: Arc<dyn GroupRepository>,
}

impl GroupStandingService {
    pub fn new(
        standing_repo: Arc<dyn GroupStandingRepository>,
        group_repo: Arc<dyn GroupRepository>,
    ) -> Self {
        Self {
            standing_repo,
            group_repo,
        }
    }

    pub async fn list_by_group(
        &self,
        group_id: Uuid,
        _user_id: Option<Uuid>,
        _is_superadmin: bool,
    ) -> Result<Vec<GroupStanding>, AppError> {
        // TODO: Add RBAC check for tournament access
        self.standing_repo.list_by_group(group_id).await
    }

    // TODO: Method will be used for resetting group standings in future implementations
    #[allow(dead_code)]
    pub async fn reset_group(
        &self,
        group_id: Uuid,
        _user_id: Option<Uuid>,
        _is_superadmin: bool,
    ) -> Result<(), AppError> {
        // TODO: Add RBAC check for tournament access
        self.standing_repo.reset_group(group_id).await
    }

    pub async fn list_all_by_tournament(
        &self,
        tournament_id: Uuid,
        _user_id: Option<Uuid>,
        _is_superadmin: bool,
    ) -> Result<Vec<(Group, Vec<GroupStanding>)>, AppError> {
        // TODO: Add RBAC check for tournament access
        let params = GroupListParams {
            page: 1,
            page_size: 1000,
            tournament_id,
            include_deleted: false,
            search: None,
        };

        let groups = self.group_repo.list(params).await?;

        let mut result = Vec::new();
        for group in groups {
            let standings = self.standing_repo.list_by_group(group.id).await?;
            result.push((group, standings));
        }

        Ok(result)
    }

    /// Update standings incrementally after a match is completed
    /// This is called for each completed/walkover match in group stage
    pub async fn update_standings_after_match(
        &self,
        group_id: Uuid,
        winner_pair_id: Uuid,
        loser_pair_id: Uuid,
        winner_score: i16,
        loser_score: i16,
    ) -> Result<(), AppError> {
        // Update winner's standing
        let winner_standing = self
            .standing_repo
            .find_by_group_and_pair(group_id, winner_pair_id)
            .await?;

        let winner_matches_played = winner_standing
            .as_ref()
            .map(|s| s.matches_played)
            .unwrap_or(0)
            + 1;
        let winner_wins = winner_standing.as_ref().map(|s| s.wins).unwrap_or(0) + 1;
        let winner_losses = winner_standing.as_ref().map(|s| s.losses).unwrap_or(0);
        let winner_pf = winner_standing.as_ref().map(|s| s.pf).unwrap_or(0) + winner_score;
        let winner_pa = winner_standing.as_ref().map(|s| s.pa).unwrap_or(0) + loser_score;
        let winner_pd = winner_pf - winner_pa;

        if let Some(_existing) = winner_standing {
            self.standing_repo
                .update(
                    group_id,
                    winner_pair_id,
                    winner_matches_played,
                    winner_wins,
                    winner_losses,
                    winner_pf,
                    winner_pa,
                    winner_pd,
                )
                .await?;
        } else {
            // Create new standing for winner
            let new_standing = GroupStanding {
                id: Uuid::new_v4(),
                group_id,
                pair_id: winner_pair_id,
                matches_played: winner_matches_played,
                wins: winner_wins,
                losses: winner_losses,
                pf: winner_pf,
                pa: winner_pa,
                pd: winner_pd,
                position: None,
                tiebreak_method: None,
                updated_at: chrono::Utc::now(),
            };
            self.standing_repo.create_or_update(new_standing).await?;
        }

        // Update loser's standing
        let loser_standing = self
            .standing_repo
            .find_by_group_and_pair(group_id, loser_pair_id)
            .await?;

        let loser_matches_played = loser_standing
            .as_ref()
            .map(|s| s.matches_played)
            .unwrap_or(0)
            + 1;
        let loser_wins = loser_standing.as_ref().map(|s| s.wins).unwrap_or(0);
        let loser_losses = loser_standing.as_ref().map(|s| s.losses).unwrap_or(0) + 1;
        let loser_pf = loser_standing.as_ref().map(|s| s.pf).unwrap_or(0) + loser_score;
        let loser_pa = loser_standing.as_ref().map(|s| s.pa).unwrap_or(0) + winner_score;
        let loser_pd = loser_pf - loser_pa;

        if let Some(_existing) = loser_standing {
            self.standing_repo
                .update(
                    group_id,
                    loser_pair_id,
                    loser_matches_played,
                    loser_wins,
                    loser_losses,
                    loser_pf,
                    loser_pa,
                    loser_pd,
                )
                .await?;
        } else {
            // Create new standing for loser
            let new_standing = GroupStanding {
                id: Uuid::new_v4(),
                group_id,
                pair_id: loser_pair_id,
                matches_played: loser_matches_played,
                wins: loser_wins,
                losses: loser_losses,
                pf: loser_pf,
                pa: loser_pa,
                pd: loser_pd,
                position: None,
                tiebreak_method: None,
                updated_at: chrono::Utc::now(),
            };
            self.standing_repo.create_or_update(new_standing).await?;
        }

        Ok(())
    }
}
