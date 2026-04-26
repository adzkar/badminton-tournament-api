use async_trait::async_trait;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, JoinType,
    QueryFilter, RelationTrait, Set,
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
    async fn list_by_group(&self, group_id: Uuid) -> Result<Vec<GroupMember>, AppError> {
        let results = group_members::Entity::find()
            .filter(group_members::Column::GroupId.eq(group_id))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| GroupMember {
                id: m.id,
                group_id: m.group_id,
                pair_id: m.pair_id,
            })
            .collect())
    }

    async fn list_by_group_with_enrichment(
        &self,
        group_id: Uuid,
    ) -> Result<Vec<GroupMemberWithEnrichment>, AppError> {
        // Perform 5 joins: group_members → player_pairs → players (×2) → communities (×2)
        let results = group_members::Entity::find()
            .find_also_related(player_pairs::Entity)
            .filter(group_members::Column::GroupId.eq(group_id))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        let mut enriched_members = Vec::new();

        for (member, pair_opt) in results {
            let pair = pair_opt.ok_or(AppError::GroupMemberNotFound(member.id))?;

            // Fetch player1 and player2 with their communities
            let player1 = players::Entity::find_by_id(pair.player1_id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::PlayerNotFound(pair.player1_id))?;

            let player2 = players::Entity::find_by_id(pair.player2_id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::PlayerNotFound(pair.player2_id))?;

            // Fetch communities for both players
            let community1 = communities::Entity::find_by_id(player1.community_id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::CommunityNotFound(player1.community_id))?;

            let community2 = communities::Entity::find_by_id(player2.community_id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::CommunityNotFound(player2.community_id))?;

            enriched_members.push(GroupMemberWithEnrichment {
                id: member.id,
                group_id: member.group_id,
                pair_id: member.pair_id,
                player1: Player {
                    id: player1.id,
                    tournament_id: player1.tournament_id,
                    community_id: player1.community_id,
                    name: player1.name,
                    phone: player1.phone,
                    created_at: player1.created_at.to_utc(),
                    updated_at: player1.updated_at.to_utc(),
                    deleted_at: player1.deleted_at.map(|dt| dt.to_utc()),
                },
                player2: Player {
                    id: player2.id,
                    tournament_id: player2.tournament_id,
                    community_id: player2.community_id,
                    name: player2.name,
                    phone: player2.phone,
                    created_at: player2.created_at.to_utc(),
                    updated_at: player2.updated_at.to_utc(),
                    deleted_at: player2.deleted_at.map(|dt| dt.to_utc()),
                },
                player1_community: community1.name,
                player2_community: community2.name,
            });
        }

        Ok(enriched_members)
    }

    async fn create(&self, group_id: Uuid, pair_id: Uuid) -> Result<GroupMember, AppError> {
        let new_member = group_members::ActiveModel {
            id: Set(Uuid::new_v4()),
            group_id: Set(group_id),
            pair_id: Set(pair_id),
        };

        let result = new_member
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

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

    async fn delete_by_pair(&self, pair_id: Uuid) -> Result<(), AppError> {
        group_members::Entity::delete_many()
            .filter(group_members::Column::PairId.eq(pair_id))
            .exec(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }
}
