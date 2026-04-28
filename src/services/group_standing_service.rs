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
}
