use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::role::Role;
use crate::domain::models::user::User;
use crate::domain::repositories::user_repository::UserRepository;
use crate::entities::{roles, user_roles, users};
use crate::error::AppError;

pub struct SeaUserRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaUserRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl UserRepository for SeaUserRepository {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, AppError> {
        let result = users::Entity::find()
            .filter(users::Column::Email.eq(email))
            .filter(users::Column::DeletedAt.is_null()) // soft delete filter — always required
            .one(self.db.as_ref())
            .await?;

        Ok(result.map(|m| User {
            id: m.id,
            name: m.name,
            email: m.email,
            password_hash: m.password_hash,
            created_at: m.created_at.to_utc(),
            updated_at: m.updated_at.to_utc(),
        }))
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, AppError> {
        let result = users::Entity::find_by_id(id)
            .filter(users::Column::DeletedAt.is_null()) // soft delete filter — always required
            .one(self.db.as_ref())
            .await?;

        Ok(result.map(|m| User {
            id: m.id,
            name: m.name,
            email: m.email,
            password_hash: m.password_hash,
            created_at: m.created_at.to_utc(),
            updated_at: m.updated_at.to_utc(),
        }))
    }

    async fn find_roles_by_user_id(&self, user_id: Uuid) -> Result<Vec<Role>, AppError> {
        let user_role_rows = user_roles::Entity::find()
            .filter(user_roles::Column::UserId.eq(user_id))
            .all(self.db.as_ref())
            .await?;

        let role_ids: Vec<i16> = user_role_rows.iter().map(|r| r.role_id).collect();

        let role_rows = roles::Entity::find()
            .filter(roles::Column::Id.is_in(role_ids))
            .all(self.db.as_ref())
            .await?;

        Ok(role_rows
            .into_iter()
            .map(|r| Role {
                id: r.id,
                name: r.name,
            })
            .collect())
    }

    async fn create(
        &self,
        email: String,
        password_hash: String,
        name: String,
    ) -> Result<User, AppError> {
        let new_user = users::ActiveModel {
            id: Set(Uuid::new_v4()),
            name: Set(name),
            email: Set(email),
            password_hash: Set(password_hash),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        };

        let result = new_user.insert(self.db.as_ref()).await?;

        Ok(User {
            id: result.id,
            name: result.name,
            email: result.email,
            password_hash: result.password_hash,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn assign_role(&self, user_id: Uuid, role_id: i16) -> Result<(), AppError> {
        let user_role = user_roles::ActiveModel {
            user_id: Set(user_id),
            role_id: Set(role_id),
        };

        user_role.insert(self.db.as_ref()).await?;
        Ok(())
    }
}
