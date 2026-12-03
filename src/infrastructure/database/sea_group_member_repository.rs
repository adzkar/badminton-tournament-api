use async_trait::async_trait;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set,
    TransactionTrait,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group_member::GroupMember;
use crate::domain::models::player::Player;
use crate::domain::repositories::group_member_repository::{
    GroupMemberRepository, GroupMemberWithEnrichment,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::{
    communities, group_members, player_pairs, players,
};
use crate::infrastructure::database::tournament_integrity::ensure_group_pair_same_tournament;

pub struct SeaGroupMemberRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaGroupMemberRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl GroupMemberRepository for SeaGroupMemberRepository {
    async fn list_by_group_with_enrichment(
        &self,
        group_id: Uuid,
        exclude_deleted_related: bool,
    ) -> Result<Vec<GroupMemberWithEnrichment>, AppError> {
        let results = self
            .list_by_group_ids_with_enrichment(vec![group_id], exclude_deleted_related)
            .await?;

        Ok(results
            .into_iter()
            .filter(|(gid, _)| gid == &group_id)
            .map(|(_, member)| member)
            .collect())
    }

    async fn list_by_group_ids_with_enrichment(
        &self,
        group_ids: Vec<Uuid>,
        exclude_deleted_related: bool,
    ) -> Result<Vec<(Uuid, GroupMemberWithEnrichment)>, AppError> {
        if group_ids.is_empty() {
            return Ok(Vec::new());
        }

        // Perform batch query with proper JOINs to avoid N+1
        let mut query = group_members::Entity::find()
            .find_also_related(player_pairs::Entity)
            .filter(group_members::Column::GroupId.is_in(group_ids.clone()));
        if exclude_deleted_related {
            query = query.filter(player_pairs::Column::DeletedAt.is_null());
        }
        let results = query
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Collect all player IDs and community IDs for batch fetching
        let mut player_ids: Vec<Uuid> = Vec::new();
        let mut community_ids: Vec<Uuid> = Vec::new();
        let mut members_with_pairs: Vec<(group_members::Model, player_pairs::Model, Uuid)> =
            Vec::new();

        for (member, pair_opt) in results {
            let pair = pair_opt.ok_or(AppError::GroupMemberNotFound(member.id))?;
            let group_id = member.group_id;
            player_ids.push(pair.player1_id);
            player_ids.push(pair.player2_id);
            members_with_pairs.push((member, pair, group_id));
        }

        // Deduplicate IDs
        let player_ids: Vec<Uuid> = player_ids
            .into_iter()
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();

        // Batch fetch all players
        let players_map: std::collections::HashMap<Uuid, players::Model> = if !player_ids.is_empty()
        {
            {
                let mut query =
                    players::Entity::find().filter(players::Column::Id.is_in(player_ids));
                if exclude_deleted_related {
                    query = query.filter(players::Column::DeletedAt.is_null());
                }
                query
                    .all(self.db.as_ref())
                    .await
                    .map_err(AppError::from_db_err)?
                    .into_iter()
                    .map(|p| (p.id, p))
                    .collect()
            }
        } else {
            std::collections::HashMap::new()
        };

        // Collect all community IDs
        for player in players_map.values() {
            community_ids.push(player.community_id);
        }

        // Deduplicate community IDs
        let community_ids: Vec<Uuid> = community_ids
            .into_iter()
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();

        // Batch fetch all communities
        let communities_map: std::collections::HashMap<Uuid, communities::Model> =
            if !community_ids.is_empty() {
                {
                    let mut query = communities::Entity::find()
                        .filter(communities::Column::Id.is_in(community_ids));
                    if exclude_deleted_related {
                        query = query.filter(communities::Column::DeletedAt.is_null());
                    }
                    query
                        .all(self.db.as_ref())
                        .await
                        .map_err(AppError::from_db_err)?
                        .into_iter()
                        .map(|c| (c.id, c))
                        .collect()
                }
            } else {
                std::collections::HashMap::new()
            };

        // Assemble enriched members
        let mut enriched_members = Vec::new();
        for (member, pair, group_id) in members_with_pairs {
            let (Some(player1), Some(player2)) = (
                players_map.get(&pair.player1_id),
                players_map.get(&pair.player2_id),
            ) else {
                continue;
            };

            let (Some(community1), Some(community2)) = (
                communities_map.get(&player1.community_id),
                communities_map.get(&player2.community_id),
            ) else {
                continue;
            };

            enriched_members.push((
                group_id,
                GroupMemberWithEnrichment {
                    id: member.id,
                    pair_id: member.pair_id,
                    player1: Player {
                        id: player1.id,
                        tournament_id: player1.tournament_id,
                        community_id: player1.community_id,
                        name: player1.name.clone(),
                        phone: player1.phone.clone(),
                        created_at: player1.created_at.to_utc(),
                        updated_at: player1.updated_at.to_utc(),
                        deleted_at: player1.deleted_at.map(|dt| dt.to_utc()),
                    },
                    player2: Player {
                        id: player2.id,
                        tournament_id: player2.tournament_id,
                        community_id: player2.community_id,
                        name: player2.name.clone(),
                        phone: player2.phone.clone(),
                        created_at: player2.created_at.to_utc(),
                        updated_at: player2.updated_at.to_utc(),
                        deleted_at: player2.deleted_at.map(|dt| dt.to_utc()),
                    },
                    player1_community: community1.name.clone(),
                    player2_community: community2.name.clone(),
                },
            ));
        }

        Ok(enriched_members)
    }

    async fn create(&self, group_id: Uuid, pair_id: Uuid) -> Result<GroupMember, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        ensure_group_pair_same_tournament(&txn, group_id, pair_id).await?;

        let new_member = group_members::ActiveModel {
            id: Set(Uuid::new_v4()),
            group_id: Set(group_id),
            pair_id: Set(pair_id),
        };

        let result = new_member
            .insert(&txn)
            .await
            .map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

        Ok(GroupMember {
            id: result.id,
            group_id: result.group_id,
            pair_id: result.pair_id,
        })
    }

    async fn delete_by_group(&self, group_id: Uuid) -> Result<(), AppError> {
        group_members::Entity::delete_many()
            .filter(group_members::Column::GroupId.eq(group_id))
            .exec(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn find_group_by_pair(&self, pair_id: Uuid) -> Result<Option<Uuid>, AppError> {
        let result = group_members::Entity::find()
            .filter(group_members::Column::PairId.eq(pair_id))
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(result.map(|m| m.group_id))
    }
}
