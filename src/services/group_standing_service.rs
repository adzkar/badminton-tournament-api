use std::{collections::HashSet, sync::Arc};
use uuid::Uuid;

use crate::domain::models::group::Group;
use crate::domain::models::group_standing::{GroupStanding, TiebreakMethod};
use crate::domain::repositories::group_repository::{GroupListParams, GroupRepository};
use crate::domain::repositories::group_standing_repository::GroupStandingRepository;
use crate::domain::repositories::match_repository::MatchRepository;
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

pub struct GroupStandingService {
    standing_repo: Arc<dyn GroupStandingRepository>,
    group_repo: Arc<dyn GroupRepository>,
    match_repo: Arc<dyn MatchRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl GroupStandingService {
    pub fn new(
        standing_repo: Arc<dyn GroupStandingRepository>,
        group_repo: Arc<dyn GroupRepository>,
        match_repo: Arc<dyn MatchRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            standing_repo,
            group_repo,
            match_repo,
            access_policy,
        }
    }

    fn actor(user_id: Option<Uuid>, is_superadmin: bool) -> TournamentActor {
        TournamentActor {
            user_id,
            is_superadmin,
        }
    }

    async fn require_group_access(
        &self,
        group_id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        self.access_policy
            .require_access(Self::actor(user_id, is_superadmin), path_tournament_id)
            .await?;

        let group = self.group_repo.find_by_id(group_id).await?;
        if group.tournament_id != path_tournament_id {
            return Err(AppError::GroupNotFound(group_id));
        }
        Ok(())
    }

    pub async fn list_by_group(
        &self,
        group_id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<GroupStanding>, AppError> {
        self.require_group_access(group_id, path_tournament_id, user_id, is_superadmin)
            .await?;
        self.standing_repo.list_by_group(group_id, false).await
    }

    // TODO: Method will be used for resetting group standings in future implementations
    #[allow(dead_code)]
    pub async fn reset_group(
        &self,
        group_id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        self.require_group_access(group_id, path_tournament_id, user_id, is_superadmin)
            .await?;
        self.standing_repo.reset_group(group_id).await
    }

    pub async fn list_all_by_tournament(
        &self,
        tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<(Group, Vec<GroupStanding>)>, AppError> {
        self.access_policy
            .require_access(Self::actor(user_id, is_superadmin), tournament_id)
            .await?;
        self.list_all_by_tournament_inner(tournament_id, false)
            .await
    }

    /// List all active group standings for the intentional public viewer surface.
    pub async fn list_public_all_by_tournament(
        &self,
        tournament_id: Uuid,
    ) -> Result<Vec<(Group, Vec<GroupStanding>)>, AppError> {
        self.list_all_by_tournament_inner(tournament_id, true).await
    }

    /// List one group's standings publicly after validating its parent tournament path.
    pub async fn list_public_by_group(
        &self,
        group_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<Vec<GroupStanding>, AppError> {
        let group = self.group_repo.find_by_id(group_id).await?;
        if group.tournament_id != tournament_id {
            return Err(AppError::GroupNotFound(group_id));
        }

        self.standing_repo.list_by_group(group_id, true).await
    }

    async fn list_all_by_tournament_inner(
        &self,
        tournament_id: Uuid,
        exclude_deleted_related: bool,
    ) -> Result<Vec<(Group, Vec<GroupStanding>)>, AppError> {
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
            let standings = self
                .standing_repo
                .list_by_group(group.id, exclude_deleted_related)
                .await?;
            result.push((group, standings));
        }

        Ok(result)
    }

    /// Reverse standings incrementally to undo a previously recorded match result
    /// Called before re-applying corrected scores
    pub async fn reverse_standings_after_match(
        &self,
        group_id: Uuid,
        old_winner_pair_id: Uuid,
        old_loser_pair_id: Uuid,
        old_winner_score: i16,
        old_loser_score: i16,
    ) -> Result<(), AppError> {
        // Reverse winner's standing
        if let Some(winner_standing) = self
            .standing_repo
            .find_by_group_and_pair(group_id, old_winner_pair_id)
            .await?
        {
            let matches_played = (winner_standing.matches_played - 1).max(0);
            let wins = (winner_standing.wins - 1).max(0);
            let losses = winner_standing.losses;
            let pf = winner_standing.pf - old_winner_score;
            let pa = winner_standing.pa - old_loser_score;
            let pd = pf - pa;
            self.standing_repo
                .update(
                    group_id,
                    old_winner_pair_id,
                    matches_played,
                    wins,
                    losses,
                    pf,
                    pa,
                    pd,
                )
                .await?;
        }

        // Reverse loser's standing
        if let Some(loser_standing) = self
            .standing_repo
            .find_by_group_and_pair(group_id, old_loser_pair_id)
            .await?
        {
            let matches_played = (loser_standing.matches_played - 1).max(0);
            let wins = loser_standing.wins;
            let losses = (loser_standing.losses - 1).max(0);
            let pf = loser_standing.pf - old_loser_score;
            let pa = loser_standing.pa - old_winner_score;
            let pd = pf - pa;
            self.standing_repo
                .update(
                    group_id,
                    old_loser_pair_id,
                    matches_played,
                    wins,
                    losses,
                    pf,
                    pa,
                    pd,
                )
                .await?;
        }

        self.calculate_positions(group_id).await?;

        Ok(())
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

        // Recalculate positions after updating standings
        self.calculate_positions(group_id).await?;

        Ok(())
    }

    /// Calculate and update positions for all pairs in a group
    /// Tiebreaker order: wins → pd → pf → head-to-head
    /// If all tiebreakers are equal, positions are assigned arbitrarily by pair_id
    pub async fn calculate_positions(&self, group_id: Uuid) -> Result<(), AppError> {
        let all_standings = self.standing_repo.list_by_group(group_id, false).await?;
        let mut standings = self.standing_repo.list_by_group(group_id, true).await?;
        let visible_pair_ids = standings
            .iter()
            .map(|standing| standing.pair_id)
            .collect::<HashSet<_>>();

        for standing in all_standings {
            if !visible_pair_ids.contains(&standing.pair_id)
                && (standing.position.is_some() || standing.tiebreak_method.is_some())
            {
                self.standing_repo
                    .clear_position(group_id, standing.pair_id)
                    .await?;
            }
        }

        if standings.is_empty() {
            return Ok(());
        }

        // Sort by tiebreaker order: wins (desc) → pd (desc) → pf (desc)
        standings.sort_by(|a, b| {
            let wins_cmp = b.wins.cmp(&a.wins);
            if wins_cmp != std::cmp::Ordering::Equal {
                return wins_cmp;
            }
            let pd_cmp = b.pd.cmp(&a.pd);
            if pd_cmp != std::cmp::Ordering::Equal {
                return pd_cmp;
            }
            b.pf.cmp(&a.pf)
        });

        // Group standings by tie (same wins, pd, pf)
        let mut position = 1i16;
        let mut i = 0;

        while i < standings.len() {
            let current = &standings[i];
            let mut tied_group = vec![current.clone()];
            let mut j = i + 1;

            // Find all pairs with same wins, pd, pf
            while j < standings.len() {
                let next = &standings[j];
                if next.wins == current.wins && next.pd == current.pd && next.pf == current.pf {
                    tied_group.push(next.clone());
                    j += 1;
                } else {
                    break;
                }
            }

            // Apply head-to-head tiebreaker if exactly 2 pairs are tied
            let tiebreak_method = if tied_group.len() == 2 {
                // Check head-to-head result
                if let Some(winner_pair_id) = self
                    .get_head_to_head_winner(group_id, tied_group[0].pair_id, tied_group[1].pair_id)
                    .await?
                {
                    // Reorder tied group by head-to-head result
                    tied_group.sort_by(|a, _b| {
                        if a.pair_id == winner_pair_id {
                            std::cmp::Ordering::Less
                        } else {
                            std::cmp::Ordering::Greater
                        }
                    });
                    None // Normal ranking via head-to-head
                } else {
                    // No head-to-head match yet or it was a draw (shouldn't happen in badminton)
                    // Fall through to arbitrary assignment
                    Some(TiebreakMethod::Arbitrary)
                }
            } else if tied_group.len() > 1 {
                // More than 2 tied - use arbitrary assignment
                Some(TiebreakMethod::Arbitrary)
            } else {
                None // Single pair, no tiebreak needed
            };

            // If arbitrary assignment, sort by pair_id lexicographically
            if tiebreak_method == Some(TiebreakMethod::Arbitrary) {
                tied_group.sort_by_key(|a| a.pair_id);
            }

            // Assign positions
            for standing in tied_group {
                self.standing_repo
                    .set_position(
                        group_id,
                        standing.pair_id,
                        position,
                        tiebreak_method.clone(),
                    )
                    .await?;
                position += 1;
            }

            i = j;
        }

        Ok(())
    }

    /// Get the winner of a head-to-head match between two pairs in a group
    /// Returns None if no match exists or match is not completed
    async fn get_head_to_head_winner(
        &self,
        group_id: Uuid,
        pair_a_id: Uuid,
        pair_b_id: Uuid,
    ) -> Result<Option<Uuid>, AppError> {
        self.match_repo
            .find_head_to_head_match(group_id, pair_a_id, pair_b_id)
            .await
    }
}
