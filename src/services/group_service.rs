use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group::Group;
use crate::domain::repositories::group_member_repository::GroupMemberRepository;
use crate::domain::repositories::group_repository::{GroupListParams, GroupRepository};
use crate::error::AppError;

pub struct GroupService {
    group_repo: Arc<dyn GroupRepository>,
    group_member_repo: Arc<dyn GroupMemberRepository>,
}

impl GroupService {
    pub fn new(
        group_repo: Arc<dyn GroupRepository>,
        group_member_repo: Arc<dyn GroupMemberRepository>,
    ) -> Self {
        Self {
            group_repo,
            group_member_repo,
        }
    }

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        tournament_id: Uuid,
        include_deleted: bool,
    ) -> Result<Vec<Group>, AppError> {
        let params = GroupListParams {
            page,
            page_size,
            tournament_id,
            include_deleted,
        };

        self.group_repo.list(params).await
    }

    pub async fn count(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
    ) -> Result<u64, AppError> {
        self.group_repo.count(tournament_id, include_deleted).await
    }

    pub async fn find_by_id(&self, id: Uuid) -> Result<Group, AppError> {
        self.group_repo.find_by_id(id).await
    }

    pub async fn create(
        &self,
        tournament_id: Uuid,
        name: String,
        pair_ids: Vec<Uuid>,
    ) -> Result<Group, AppError> {
        // Validate name length (1-10 characters)
        if name.is_empty() || name.len() > 10 {
            return Err(AppError::GroupEmptyRequiredField("name"));
        }

        // Validate pair_ids
        if pair_ids.is_empty() {
            return Err(AppError::GroupEmptyRequiredField("pair_ids"));
        }

        // Check for duplicate pair_ids
        let unique_pairs: std::collections::HashSet<_> = pair_ids.iter().collect();
        if unique_pairs.len() != pair_ids.len() {
            return Err(AppError::BadRequest("Duplicate pair_ids in request".to_string()));
        }

        // Note: Pair ownership validation (all pairs must belong to tournament)
        // should be done by checking player_pairs table. This is a simplified version
        // - in a full implementation, we'd add a method to verify all pairs belong to the tournament.

        // Create the group
        let group = self.group_repo.create(tournament_id, name).await?;

        // Add all members
        for pair_id in pair_ids {
            self.group_member_repo.create(group.id, pair_id).await?;
        }

        Ok(group)
    }

    pub async fn update(
        &self,
        id: Uuid,
        name: Option<String>,
        pair_ids: Option<Vec<Uuid>>,
    ) -> Result<Group, AppError> {
        // Validate name if provided
        if let Some(ref name) = name {
            if name.is_empty() || name.len() > 10 {
                return Err(AppError::GroupEmptyRequiredField("name"));
            }
        }

        // Validate pair_ids if provided
        if let Some(ref pair_ids) = pair_ids {
            if pair_ids.is_empty() {
                return Err(AppError::GroupEmptyRequiredField("pair_ids"));
            }

            // Check for duplicate pair_ids
            let unique_pairs: std::collections::HashSet<_> = pair_ids.iter().collect();
            if unique_pairs.len() != pair_ids.len() {
                return Err(AppError::BadRequest("Duplicate pair_ids in request".to_string()));
            }
        }

        // Update the group name if provided
        let group = if name.is_some() {
            self.group_repo.update(id, name).await?
        } else {
            self.group_repo.find_by_id(id).await?
        };

        // Replace member list if pair_ids provided
        if let Some(pair_ids) = pair_ids {
            // Hard-delete all existing members
            self.group_member_repo.delete_by_group(id).await?;

            // Insert new members
            for pair_id in pair_ids {
                self.group_member_repo.create(id, pair_id).await?;
            }
        }

        Ok(group)
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        self.group_repo.delete(id).await
    }

    pub async fn restore(&self, id: Uuid) -> Result<Group, AppError> {
        self.group_repo.restore(id).await
    }
}
