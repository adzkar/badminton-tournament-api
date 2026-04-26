use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, Order,
    PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group::Group;
use crate::domain::repositories::group_repository::{GroupListParams, GroupRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::{group_members, groups, player_pairs, players};
use crate::infrastructure::database::tournament_access::check_tournament_access;

pub struct SeaGroupRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaGroupRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl GroupRepository for SeaGroupRepository {
    async fn list(&self, params: GroupListParams) -> Result<Vec<Group>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);
        let offset = (page - 1) * page_size;

        let mut query = groups::Entity::find();

        // Filter by tournament_id
        query = query.filter(groups::Column::TournamentId.eq(params.tournament_id));

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(groups::Column::DeletedAt.is_null());
        }

        // Apply search filter if provided
        if let Some(search_term) = params.search {
            let search_pattern = format!("%{}%", search_term);
            // Search by group name OR player name
            // First, find groups matching by name
            let mut name_query = groups::Entity::find()
                .filter(groups::Column::TournamentId.eq(params.tournament_id))
                .filter(groups::Column::Name.like(&search_pattern));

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

            // Then, find groups with matching player names
            let group_members_with_pairs = group_members::Entity::find()
                .find_also_related(player_pairs::Entity)
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            let mut player_matching_group_ids = std::collections::HashSet::new();
            for (gm, pair_opt) in group_members_with_pairs {
                if let Some(pair) = pair_opt {
                    // Fetch player1 and player2
                    if let Ok(Some(player1)) = players::Entity::find_by_id(pair.player1_id)
                        .one(self.db.as_ref())
                        .await
                        .map_err(AppError::from_db_err)
                    {
                        if player1
                            .name
                            .to_lowercase()
                            .contains(&search_term.to_lowercase())
                        {
                            player_matching_group_ids.insert(gm.group_id);
                            continue;
                        }
                    }
                    if let Ok(Some(player2)) = players::Entity::find_by_id(pair.player2_id)
                        .one(self.db.as_ref())
                        .await
                        .map_err(AppError::from_db_err)
                    {
                        if player2
                            .name
                            .to_lowercase()
                            .contains(&search_term.to_lowercase())
                        {
                            player_matching_group_ids.insert(gm.group_id);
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
            .fetch_page(offset as u64)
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
            let search_pattern = format!("%{}%", search_term);
            // Search by group name OR player name
            // First, find groups matching by name
            let mut name_query = groups::Entity::find()
                .filter(groups::Column::TournamentId.eq(tournament_id))
                .filter(groups::Column::Name.like(&search_pattern));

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

            // Then, find groups with matching player names
            let group_members_with_pairs = group_members::Entity::find()
                .find_also_related(player_pairs::Entity)
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            let mut player_matching_group_ids = std::collections::HashSet::new();
            for (gm, pair_opt) in group_members_with_pairs {
                if let Some(pair) = pair_opt {
                    // Fetch player1 and player2
                    if let Ok(Some(player1)) = players::Entity::find_by_id(pair.player1_id)
                        .one(self.db.as_ref())
                        .await
                        .map_err(AppError::from_db_err)
                    {
                        if player1
                            .name
                            .to_lowercase()
                            .contains(&search_term.to_lowercase())
                        {
                            player_matching_group_ids.insert(gm.group_id);
                            continue;
                        }
                    }
                    if let Ok(Some(player2)) = players::Entity::find_by_id(pair.player2_id)
                        .one(self.db.as_ref())
                        .await
                        .map_err(AppError::from_db_err)
                    {
                        if player2
                            .name
                            .to_lowercase()
                            .contains(&search_term.to_lowercase())
                        {
                            player_matching_group_ids.insert(gm.group_id);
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

    async fn create(&self, tournament_id: Uuid, name: String) -> Result<Group, AppError> {
        let new_group = groups::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            name: Set(name),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        };

        let result = new_group
            .insert(self.db.as_ref())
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

    async fn update(&self, id: Uuid, name: Option<String>) -> Result<Group, AppError> {
        let group = groups::Entity::find_by_id(id)
            .filter(groups::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::GroupNotFound(id))?;

        let mut group_active: groups::ActiveModel = group.into_active_model();

        if let Some(name) = name {
            group_active.name = Set(name);
        }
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
            return Err(AppError::GroupNotFound(id));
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
