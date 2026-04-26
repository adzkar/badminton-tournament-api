use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group::Group;
use crate::domain::repositories::group_member_repository::{
    GroupMemberRepository, GroupMemberWithEnrichment,
};
use crate::domain::repositories::group_repository::{GroupListParams, GroupRepository};
use crate::domain::repositories::player_pair_repository::PlayerPairRepository;
use crate::error::AppError;

pub struct GroupService {
    group_repo: Arc<dyn GroupRepository>,
    group_member_repo: Arc<dyn GroupMemberRepository>,
    player_pair_repo: Arc<dyn PlayerPairRepository>,
}

impl GroupService {
    pub fn new(
        group_repo: Arc<dyn GroupRepository>,
        group_member_repo: Arc<dyn GroupMemberRepository>,
        player_pair_repo: Arc<dyn PlayerPairRepository>,
    ) -> Self {
        Self {
            group_repo,
            group_member_repo,
            player_pair_repo,
        }
    }

    pub async fn list(
        &self,
        page: u64,
        page_size: u64,
        tournament_id: Uuid,
        include_deleted: bool,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<Group>, AppError> {
        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .group_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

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
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError> {
        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .group_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.group_repo.count(tournament_id, include_deleted).await
    }

    pub async fn find_by_id(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Group, AppError> {
        let group = self.group_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .group_repo
                    .check_tournament_access(uid, group.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        Ok(group)
    }

    pub async fn find_by_id_with_enrichment(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(Group, Vec<GroupMemberWithEnrichment>), AppError> {
        let group = self.group_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .group_repo
                    .check_tournament_access(uid, group.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        let members = self
            .group_member_repo
            .list_by_group_with_enrichment(id)
            .await?;

        Ok((group, members))
    }

    pub async fn list_with_enrichment(
        &self,
        page: u64,
        page_size: u64,
        tournament_id: Uuid,
        include_deleted: bool,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Vec<(Group, Vec<GroupMemberWithEnrichment>)>, AppError> {
        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .group_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        let params = GroupListParams {
            page,
            page_size,
            tournament_id,
            include_deleted,
        };

        let groups = self.group_repo.list(params).await?;

        let mut result = Vec::new();
        for group in groups {
            let members = self
                .group_member_repo
                .list_by_group_with_enrichment(group.id)
                .await?;
            result.push((group, members));
        }

        Ok(result)
    }

    pub async fn create_with_enrichment(
        &self,
        tournament_id: Uuid,
        name: String,
        pair_ids: Vec<Uuid>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(Group, Vec<GroupMemberWithEnrichment>), AppError> {
        let group = self
            .create(
                tournament_id,
                name,
                pair_ids.clone(),
                user_id,
                is_superadmin,
            )
            .await?;

        let members = self
            .group_member_repo
            .list_by_group_with_enrichment(group.id)
            .await?;

        Ok((group, members))
    }

    pub async fn update_with_enrichment(
        &self,
        id: Uuid,
        name: Option<String>,
        pair_ids: Option<Vec<Uuid>>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(Group, Vec<GroupMemberWithEnrichment>), AppError> {
        let group = self
            .update(id, name, pair_ids, user_id, is_superadmin)
            .await?;

        let members = self
            .group_member_repo
            .list_by_group_with_enrichment(id)
            .await?;

        Ok((group, members))
    }

    pub async fn restore_with_enrichment(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(Group, Vec<GroupMemberWithEnrichment>), AppError> {
        let group = self.restore(id, user_id, is_superadmin).await?;

        let members = self
            .group_member_repo
            .list_by_group_with_enrichment(id)
            .await?;

        Ok((group, members))
    }

    pub async fn create(
        &self,
        tournament_id: Uuid,
        name: String,
        pair_ids: Vec<Uuid>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Group, AppError> {
        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .group_repo
                    .check_tournament_access(uid, tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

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
            return Err(AppError::BadRequest(
                "Duplicate pair_ids in request".to_string(),
            ));
        }

        // Pair ownership validation (all pairs must belong to tournament)
        let pairs_belong = self
            .player_pair_repo
            .check_pairs_belong_to_tournament(&pair_ids, tournament_id)
            .await?;
        if !pairs_belong {
            return Err(AppError::BadRequest(
                "One or more pairs do not belong to this tournament".to_string(),
            ));
        }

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
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Group, AppError> {
        // First, find the group to get its tournament_id
        let existing_group = self.group_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .group_repo
                    .check_tournament_access(uid, existing_group.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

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
                return Err(AppError::BadRequest(
                    "Duplicate pair_ids in request".to_string(),
                ));
            }

            // Pair ownership validation (all pairs must belong to tournament)
            let pairs_belong = self
                .player_pair_repo
                .check_pairs_belong_to_tournament(&pair_ids, existing_group.tournament_id)
                .await?;
            if !pairs_belong {
                return Err(AppError::BadRequest(
                    "One or more pairs do not belong to this tournament".to_string(),
                ));
            }
        }

        // Update the group name if provided
        let group = if name.is_some() {
            self.group_repo.update(id, name).await?
        } else {
            existing_group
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

    pub async fn delete(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        // First, find the group to get its tournament_id
        let existing_group = self.group_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .group_repo
                    .check_tournament_access(uid, existing_group.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.group_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Group, AppError> {
        // First, find the group to get its tournament_id (restore works on deleted groups too)
        let existing_group = self.group_repo.find_by_id(id).await?;

        // RBAC check: non-superadmins must have tournament access
        if !is_superadmin {
            if let Some(uid) = user_id {
                let has_access = self
                    .group_repo
                    .check_tournament_access(uid, existing_group.tournament_id)
                    .await?;
                if !has_access {
                    return Err(AppError::Forbidden);
                }
            } else {
                return Err(AppError::Forbidden);
            }
        }

        self.group_repo.restore(id).await
    }
}
