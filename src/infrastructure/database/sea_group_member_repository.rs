use async_trait::async_trait;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, QueryFilter,
    Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group_member::GroupMember;
use crate::domain::repositories::group_member_repository::GroupMemberRepository;
use crate::error::AppError;
use crate::infrastructure::database::entities::group_members;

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
