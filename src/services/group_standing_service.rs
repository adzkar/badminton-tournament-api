use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group::Group;
use crate::domain::models::group_standing::GroupStanding;
use crate::domain::repositories::group_repository::GroupRepository;
use crate::domain::repositories::group_standing_repository::GroupStandingRepository;
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

pub struct GroupStandingService {
    standing_repo: Arc<dyn GroupStandingRepository>,
    group_repo: Arc<dyn GroupRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl GroupStandingService {
    pub fn new(
        standing_repo: Arc<dyn GroupStandingRepository>,
        group_repo: Arc<dyn GroupRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            standing_repo,
            group_repo,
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
        let groups = self.group_repo.list_by_tournament(tournament_id).await?;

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

    /// Calculate and update positions for all pairs in a group using the transactional implementation.
    pub async fn calculate_positions(&self, group_id: Uuid) -> Result<(), AppError> {
        self.standing_repo.recalculate_positions(group_id).await
    }
}
