use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, Order, PaginatorTrait, QueryFilter, QueryOrder, Set, TransactionTrait,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group::Group;
use crate::domain::pagination;
use crate::domain::repositories::group_repository::{GroupListParams, GroupRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::{group_members, groups, player_pairs, players};
use crate::infrastructure::database::search_filters::ilike_contains;
use crate::infrastructure::database::tournament_access::check_tournament_access;
use crate::infrastructure::database::tournament_integrity::ensure_group_pair_same_tournament;

pub struct SeaGroupRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaGroupRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn to_domain(model: groups::Model) -> Group {
        Group {
            id: model.id,
            tournament_id: model.tournament_id,
            name: model.name,
            created_at: model.created_at.to_utc(),
            updated_at: model.updated_at.to_utc(),
            deleted_at: model.deleted_at.map(|dt| dt.to_utc()),
        }
    }

    async fn insert_group(
        connection: &impl ConnectionTrait,
        tournament_id: Uuid,
        name: String,
    ) -> Result<Group, AppError> {
        let result = groups::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            name: Set(name),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        }
        .insert(connection)
        .await
        .map_err(AppError::from_db_err)?;
        Ok(Self::to_domain(result))
    }

    async fn insert_member(
        connection: &impl ConnectionTrait,
        group_id: Uuid,
        pair_id: Uuid,
    ) -> Result<(), AppError> {
        ensure_group_pair_same_tournament(connection, group_id, pair_id).await?;
        group_members::ActiveModel {
            id: Set(Uuid::new_v4()),
            group_id: Set(group_id),
            pair_id: Set(pair_id),
        }
        .insert(connection)
        .await
        .map_err(AppError::from_db_err)?;
        Ok(())
    }

    async fn replace_members(
        connection: &impl ConnectionTrait,
        group_id: Uuid,
        pair_ids: &[Uuid],
    ) -> Result<(), AppError> {
        group_members::Entity::delete_many()
            .filter(group_members::Column::GroupId.eq(group_id))
            .exec(connection)
            .await
            .map_err(AppError::from_db_err)?;
        for pair_id in pair_ids {
            Self::insert_member(connection, group_id, *pair_id).await?;
        }
        Ok(())
    }

    async fn update_group_fields(
        connection: &impl ConnectionTrait,
        id: Uuid,
        name: Option<String>,
    ) -> Result<Group, AppError> {
        let group = groups::Entity::find_by_id(id)
            .filter(groups::Column::DeletedAt.is_null())
            .one(connection)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::GroupNotFound(id))?;

        let mut group_active: groups::ActiveModel = group.into_active_model();
        if let Some(name) = name {
            group_active.name = Set(name);
        }
        group_active.updated_at = Set(Utc::now().into());

        let result = group_active
            .update(connection)
            .await
            .map_err(AppError::from_db_err)?;
        Ok(Self::to_domain(result))
    }
}

#[async_trait]
impl GroupRepository for SeaGroupRepository {
    async fn list(&self, params: GroupListParams) -> Result<Vec<Group>, AppError> {
        let (page, page_size) = pagination::normalize(params.page, params.page_size);

        let mut query = groups::Entity::find();

        // Filter by tournament_id
        query = query.filter(groups::Column::TournamentId.eq(params.tournament_id));

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(groups::Column::DeletedAt.is_null());
        }

        // Apply search filter if provided
        if let Some(search_term) = params.search {
            // Search by group name OR player name
            // First, find groups matching by name case-insensitively
            let mut name_query = groups::Entity::find()
                .filter(groups::Column::TournamentId.eq(params.tournament_id))
                .filter(ilike_contains(
                    (groups::Entity, groups::Column::Name),
                    &search_term,
                ));

            if !params.include_deleted {
                name_query = name_query.filter(groups::Column::DeletedAt.is_null());
            }

            let name_matching_groups = name_query
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .into_iter()
                .map(|g| g.id)
                .collect::<std::collections::HashSet<_>>();

            // Then, find groups with matching player names using proper JOINs
            // Filter by tournament_id first to avoid scanning entire table
            let groups_in_tournament = groups::Entity::find()
                .filter(groups::Column::TournamentId.eq(params.tournament_id));

            let groups_in_tournament = if !params.include_deleted {
                groups_in_tournament.filter(groups::Column::DeletedAt.is_null())
            } else {
                groups_in_tournament
            };

            let tournament_group_ids = groups_in_tournament
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .into_iter()
                .map(|g| g.id)
                .collect::<std::collections::HashSet<_>>();

            // Fetch group_members only for groups in this tournament
            let group_members_with_pairs = if !tournament_group_ids.is_empty() {
                group_members::Entity::find()
                    .find_also_related(player_pairs::Entity)
                    .filter(group_members::Column::GroupId.is_in(tournament_group_ids))
                    .all(self.db.as_ref())
                    .await
                    .map_err(AppError::from_db_err)?
            } else {
                Vec::new()
            };

            // Collect all player IDs for batch fetching
            let mut player_ids: Vec<Uuid> = Vec::new();
            let mut member_group_map: std::collections::HashMap<Uuid, Vec<Uuid>> =
                std::collections::HashMap::new();

            for (gm, pair_opt) in group_members_with_pairs {
                if let Some(pair) = pair_opt {
                    player_ids.push(pair.player1_id);
                    player_ids.push(pair.player2_id);
                    member_group_map
                        .entry(gm.group_id)
                        .or_default()
                        .push(pair.player1_id);
                    member_group_map
                        .entry(gm.group_id)
                        .or_default()
                        .push(pair.player2_id);
                }
            }

            // Deduplicate player IDs
            let player_ids: Vec<Uuid> = player_ids
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .collect();

            // Batch fetch all players
            let players_map: std::collections::HashMap<Uuid, players::Model> =
                if !player_ids.is_empty() {
                    players::Entity::find()
                        .filter(players::Column::Id.is_in(player_ids))
                        .all(self.db.as_ref())
                        .await
                        .map_err(AppError::from_db_err)?
                        .into_iter()
                        .map(|p| (p.id, p))
                        .collect()
                } else {
                    std::collections::HashMap::new()
                };

            // Find groups with matching player names
            let mut player_matching_group_ids = std::collections::HashSet::new();
            for (group_id, player_ids_in_group) in member_group_map {
                for player_id in player_ids_in_group {
                    if let Some(player) = players_map.get(&player_id) {
                        if player
                            .name
                            .to_lowercase()
                            .contains(&search_term.to_lowercase())
                        {
                            player_matching_group_ids.insert(group_id);
                            break;
                        }
                    }
                }
            }

            // Combine both sets
            let all_matching_group_ids: std::collections::HashSet<_> = name_matching_groups
                .union(&player_matching_group_ids)
                .cloned()
                .collect();

            if all_matching_group_ids.is_empty() {
                // No matches, return empty result
                return Ok(Vec::new());
            } else {
                // Filter by matching group IDs
                query = query.filter(groups::Column::Id.is_in(all_matching_group_ids));
            }
        }

        // Apply pagination
        let results = query
            .order_by(groups::Column::CreatedAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| Group {
                id: m.id,
                tournament_id: m.tournament_id,
                name: m.name,
                created_at: m.created_at.to_utc(),
                updated_at: m.updated_at.to_utc(),
                deleted_at: m.deleted_at.map(|dt| dt.to_utc()),
            })
            .collect())
    }

    async fn list_by_tournament(&self, tournament_id: Uuid) -> Result<Vec<Group>, AppError> {
        let results = groups::Entity::find()
            .filter(groups::Column::TournamentId.eq(tournament_id))
            .filter(groups::Column::DeletedAt.is_null())
            .order_by(groups::Column::CreatedAt, Order::Desc)
            .order_by(groups::Column::Id, Order::Asc)
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results.into_iter().map(Self::to_domain).collect())
    }

    async fn count(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
    ) -> Result<u64, AppError> {
        let mut query = groups::Entity::find();

        // Filter by tournament_id
        query = query.filter(groups::Column::TournamentId.eq(tournament_id));

        // Apply soft delete filter
        if !include_deleted {
            query = query.filter(groups::Column::DeletedAt.is_null());
        }

        // Apply search filter if provided
        if let Some(search_term) = search {
            // Search by group name OR player name
            // First, find groups matching by name case-insensitively
            let mut name_query = groups::Entity::find()
                .filter(groups::Column::TournamentId.eq(tournament_id))
                .filter(ilike_contains(
                    (groups::Entity, groups::Column::Name),
                    &search_term,
                ));

            if !include_deleted {
                name_query = name_query.filter(groups::Column::DeletedAt.is_null());
            }

            let name_matching_groups = name_query
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .into_iter()
                .map(|g| g.id)
                .collect::<std::collections::HashSet<_>>();

            // Then, find groups with matching player names using proper JOINs
            // Filter by tournament_id first to avoid scanning entire table
            let groups_in_tournament =
                groups::Entity::find().filter(groups::Column::TournamentId.eq(tournament_id));

            let groups_in_tournament = if !include_deleted {
                groups_in_tournament.filter(groups::Column::DeletedAt.is_null())
            } else {
                groups_in_tournament
            };

            let tournament_group_ids = groups_in_tournament
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .into_iter()
                .map(|g| g.id)
                .collect::<std::collections::HashSet<_>>();

            // Fetch group_members only for groups in this tournament
            let group_members_with_pairs = if !tournament_group_ids.is_empty() {
                group_members::Entity::find()
                    .find_also_related(player_pairs::Entity)
                    .filter(group_members::Column::GroupId.is_in(tournament_group_ids))
                    .all(self.db.as_ref())
                    .await
                    .map_err(AppError::from_db_err)?
            } else {
                Vec::new()
            };

            // Collect all player IDs for batch fetching
            let mut player_ids: Vec<Uuid> = Vec::new();
            let mut member_group_map: std::collections::HashMap<Uuid, Vec<Uuid>> =
                std::collections::HashMap::new();

            for (gm, pair_opt) in group_members_with_pairs {
                if let Some(pair) = pair_opt {
                    player_ids.push(pair.player1_id);
                    player_ids.push(pair.player2_id);
                    member_group_map
                        .entry(gm.group_id)
                        .or_default()
                        .push(pair.player1_id);
                    member_group_map
                        .entry(gm.group_id)
                        .or_default()
                        .push(pair.player2_id);
                }
            }

            // Deduplicate player IDs
            let player_ids: Vec<Uuid> = player_ids
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .collect();

            // Batch fetch all players
            let players_map: std::collections::HashMap<Uuid, players::Model> =
                if !player_ids.is_empty() {
                    players::Entity::find()
                        .filter(players::Column::Id.is_in(player_ids))
                        .all(self.db.as_ref())
                        .await
                        .map_err(AppError::from_db_err)?
                        .into_iter()
                        .map(|p| (p.id, p))
                        .collect()
                } else {
                    std::collections::HashMap::new()
                };

            // Find groups with matching player names
            let mut player_matching_group_ids = std::collections::HashSet::new();
            for (group_id, player_ids_in_group) in member_group_map {
                for player_id in player_ids_in_group {
                    if let Some(player) = players_map.get(&player_id) {
                        if player
                            .name
                            .to_lowercase()
                            .contains(&search_term.to_lowercase())
                        {
                            player_matching_group_ids.insert(group_id);
                            break;
                        }
                    }
                }
            }

            // Combine both sets
            let all_matching_group_ids: std::collections::HashSet<_> = name_matching_groups
                .union(&player_matching_group_ids)
                .cloned()
                .collect();

            if all_matching_group_ids.is_empty() {
                // No matches, return 0
                return Ok(0);
            } else {
                // Filter by matching group IDs
                query = query.filter(groups::Column::Id.is_in(all_matching_group_ids));
            }
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Group, AppError> {
        let result = groups::Entity::find_by_id(id)
            .filter(groups::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::GroupNotFound(id))?;

        Ok(Group {
            id: result.id,
            tournament_id: result.tournament_id,
            name: result.name,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Group, AppError> {
        let result = groups::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::GroupNotFound(id))?;

        Ok(Group {
            id: result.id,
            tournament_id: result.tournament_id,
            name: result.name,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn create(&self, tournament_id: Uuid, name: String) -> Result<Group, AppError> {
        Self::insert_group(self.db.as_ref(), tournament_id, name).await
    }

    async fn create_with_members(
        &self,
        tournament_id: Uuid,
        name: String,
        pair_ids: Vec<Uuid>,
    ) -> Result<Group, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        let group = Self::insert_group(&txn, tournament_id, name).await?;
        for pair_id in &pair_ids {
            Self::insert_member(&txn, group.id, *pair_id).await?;
        }
        txn.commit().await.map_err(AppError::from_db_err)?;
        Ok(group)
    }

    async fn update(&self, id: Uuid, name: Option<String>) -> Result<Group, AppError> {
        Self::update_group_fields(self.db.as_ref(), id, name).await
    }

    async fn update_with_members(
        &self,
        id: Uuid,
        name: Option<String>,
        pair_ids: Option<Vec<Uuid>>,
    ) -> Result<Group, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        let group = Self::update_group_fields(&txn, id, name).await?;
        if let Some(pair_ids) = pair_ids {
            Self::replace_members(&txn, id, &pair_ids).await?;
        }
        txn.commit().await.map_err(AppError::from_db_err)?;
        Ok(group)
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let group = groups::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::GroupNotFound(id))?;

        if group.deleted_at.is_some() {
            return Err(AppError::GroupAlreadyDeleted(id));
        }

        let mut group_active: groups::ActiveModel = group.into_active_model();
        group_active.deleted_at = Set(Some(Utc::now().into()));
        group_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<Group, AppError> {
        let group = groups::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::GroupNotFound(id))?;

        if group.deleted_at.is_none() {
            return Err(AppError::GroupNotDeleted(id));
        }

        let mut group_active: groups::ActiveModel = group.into_active_model();
        group_active.deleted_at = Set(None);
        group_active.updated_at = Set(Utc::now().into());

        let result = group_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Group {
            id: result.id,
            tournament_id: result.tournament_id,
            name: result.name,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError> {
        check_tournament_access(self.db.as_ref(), user_id, tournament_id).await
    }
}
