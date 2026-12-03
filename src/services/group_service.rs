use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group::Group;
use crate::domain::repositories::group_member_repository::{
    GroupMemberRepository, GroupMemberWithEnrichment,
};
use crate::domain::repositories::group_repository::{GroupListParams, GroupRepository};
use crate::domain::repositories::player_pair_repository::PlayerPairRepository;
use crate::error::AppError;
use crate::services::tournament_access_policy::{TournamentAccessPolicy, TournamentActor};

#[derive(Debug)]
pub struct GroupListWithEnrichmentParams {
    pub page: u64,
    pub page_size: u64,
    pub tournament_id: Uuid,
    pub include_deleted: bool,
    pub search: Option<String>,
    pub user_id: Option<Uuid>,
    pub is_superadmin: bool,
}

pub struct GroupService {
    group_repo: Arc<dyn GroupRepository>,
    group_member_repo: Arc<dyn GroupMemberRepository>,
    player_pair_repo: Arc<dyn PlayerPairRepository>,
    access_policy: Arc<TournamentAccessPolicy>,
}

impl GroupService {
    pub fn new(
        group_repo: Arc<dyn GroupRepository>,
        group_member_repo: Arc<dyn GroupMemberRepository>,
        player_pair_repo: Arc<dyn PlayerPairRepository>,
        access_policy: Arc<TournamentAccessPolicy>,
    ) -> Self {
        Self {
            group_repo,
            group_member_repo,
            player_pair_repo,
            access_policy,
        }
    }

    fn actor(user_id: Option<Uuid>, is_superadmin: bool) -> TournamentActor {
        TournamentActor {
            user_id,
            is_superadmin,
        }
    }

    async fn require_path_access(
        &self,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        tournament_id: Uuid,
    ) -> Result<(), AppError> {
        self.access_policy
            .require_access(Self::actor(user_id, is_superadmin), tournament_id)
            .await
    }

    async fn authorize_group(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        include_deleted: bool,
    ) -> Result<Group, AppError> {
        self.require_path_access(user_id, is_superadmin, path_tournament_id)
            .await?;

        let group = if include_deleted {
            self.group_repo.find_by_id_including_deleted(id).await?
        } else {
            self.group_repo.find_by_id(id).await?
        };
        if group.tournament_id != path_tournament_id {
            return Err(AppError::GroupNotFound(id));
        }
        Ok(group)
    }

    /// List active groups and members for the intentional public viewer surface.
    pub async fn list_public_with_enrichment(
        &self,
        tournament_id: Uuid,
        page: u64,
        page_size: u64,
        search: Option<String>,
    ) -> Result<Vec<(Group, Vec<GroupMemberWithEnrichment>)>, AppError> {
        let groups = self
            .group_repo
            .list(GroupListParams {
                page,
                page_size,
                tournament_id,
                include_deleted: false,
                search,
            })
            .await?;

        let mut result = Vec::new();
        for group in groups {
            let members = self
                .group_member_repo
                .list_by_group_with_enrichment(group.id, true)
                .await?;
            result.push((group, members));
        }

        Ok(result)
    }

    /// Count active groups for the intentional public viewer surface.
    pub async fn count_public(
        &self,
        tournament_id: Uuid,
        search: Option<String>,
    ) -> Result<u64, AppError> {
        self.group_repo.count(tournament_id, false, search).await
    }

    pub async fn count(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<u64, AppError> {
        self.require_path_access(user_id, is_superadmin, tournament_id)
            .await?;

        self.group_repo
            .count(tournament_id, include_deleted, search)
            .await
    }

    pub async fn find_by_id_with_enrichment(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(Group, Vec<GroupMemberWithEnrichment>), AppError> {
        let group = self
            .authorize_group(id, path_tournament_id, user_id, is_superadmin, false)
            .await?;

        let members = self
            .group_member_repo
            .list_by_group_with_enrichment(id, false)
            .await?;

        Ok((group, members))
    }

    pub async fn list_with_enrichment(
        &self,
        params: GroupListWithEnrichmentParams,
    ) -> Result<Vec<(Group, Vec<GroupMemberWithEnrichment>)>, AppError> {
        self.require_path_access(params.user_id, params.is_superadmin, params.tournament_id)
            .await?;

        let group_list_params = GroupListParams {
            page: params.page,
            page_size: params.page_size,
            tournament_id: params.tournament_id,
            include_deleted: params.include_deleted,
            search: params.search,
        };

        let groups = self.group_repo.list(group_list_params).await?;

        // Batch fetch all members for all groups in a single query
        let group_ids: Vec<Uuid> = groups.iter().map(|g| g.id).collect();
        let members_by_group = self
            .group_member_repo
            .list_by_group_ids_with_enrichment(group_ids, false)
            .await?;

        // Group members by group_id
        let mut members_map: std::collections::HashMap<Uuid, Vec<GroupMemberWithEnrichment>> =
            std::collections::HashMap::new();
        for (group_id, member) in members_by_group {
            members_map.entry(group_id).or_default().push(member);
        }

        // Assemble result
        let mut result = Vec::new();
        for group in groups {
            let members = members_map.get(&group.id).cloned().unwrap_or_default();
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
            .list_by_group_with_enrichment(group.id, false)
            .await?;

        Ok((group, members))
    }

    pub async fn update_with_enrichment(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
        name: Option<String>,
        pair_ids: Option<Vec<Uuid>>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(Group, Vec<GroupMemberWithEnrichment>), AppError> {
        let group = self
            .update(
                id,
                path_tournament_id,
                name,
                pair_ids,
                user_id,
                is_superadmin,
            )
            .await?;

        let members = self
            .group_member_repo
            .list_by_group_with_enrichment(id, false)
            .await?;

        Ok((group, members))
    }

    pub async fn restore_with_enrichment(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(Group, Vec<GroupMemberWithEnrichment>), AppError> {
        let group = self
            .restore(id, path_tournament_id, user_id, is_superadmin)
            .await?;

        let members = self
            .group_member_repo
            .list_by_group_with_enrichment(id, false)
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
        self.require_path_access(user_id, is_superadmin, tournament_id)
            .await?;

        // Validate name length (1-10 characters)
        if name.is_empty() {
            return Err(AppError::GroupEmptyRequiredField("name"));
        }
        if name.len() > 10 {
            return Err(AppError::BadRequest(
                "Group name must be 10 characters or less".to_string(),
            ));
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
        path_tournament_id: Uuid,
        name: Option<String>,
        pair_ids: Option<Vec<Uuid>>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Group, AppError> {
        let existing_group = self
            .authorize_group(id, path_tournament_id, user_id, is_superadmin, false)
            .await?;

        // Validate name if provided
        if let Some(ref name) = name {
            if name.is_empty() {
                return Err(AppError::GroupEmptyRequiredField("name"));
            }
            if name.len() > 10 {
                return Err(AppError::BadRequest(
                    "Group name must be 10 characters or less".to_string(),
                ));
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
                .check_pairs_belong_to_tournament(pair_ids, existing_group.tournament_id)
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
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<(), AppError> {
        self.authorize_group(id, path_tournament_id, user_id, is_superadmin, false)
            .await?;

        self.group_repo.delete(id).await
    }

    pub async fn restore(
        &self,
        id: Uuid,
        path_tournament_id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<Group, AppError> {
        self.authorize_group(id, path_tournament_id, user_id, is_superadmin, true)
            .await?;

        self.group_repo.restore(id).await
    }
}
