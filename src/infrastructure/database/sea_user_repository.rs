use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, Order,
    PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::role::Role;
use crate::domain::models::user::User;
use crate::domain::repositories::user_repository::{UserListParams, UserRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::{roles, tournament_admins, user_roles, users};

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
    async fn list(&self, params: UserListParams) -> Result<Vec<User>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);
        let offset = (page - 1) * page_size;

        let mut query = users::Entity::find();

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(users::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive)
        if let Some(search) = &params.search {
            let search_lower = search.to_lowercase();
            query = query.filter(
                users::Column::Name
                    .like(format!("%{}%", search_lower))
                    .or(users::Column::Email.like(format!("%{}%", search_lower))),
            );
        }

        // Apply pagination
        let results = query
            .order_by(users::Column::CreatedAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(offset as u64)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| User {
                id: m.id,
                name: m.name,
                email: m.email,
                password_hash: m.password_hash,
                created_at: m.created_at.to_utc(),
                updated_at: m.updated_at.to_utc(),
            })
            .collect())
    }

    async fn count(&self, search: Option<&str>, include_deleted: bool) -> Result<u64, AppError> {
        let mut query = users::Entity::find();

        // Apply soft delete filter
        if !include_deleted {
            query = query.filter(users::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive)
        if let Some(search) = search {
            let search_lower = search.to_lowercase();
            query = query.filter(
                users::Column::Name
                    .like(format!("%{}%", search_lower))
                    .or(users::Column::Email.like(format!("%{}%", search_lower))),
            );
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_email(&self, email: &str) -> Result<Option<User>, AppError> {
        let result = users::Entity::find()
            .filter(users::Column::Email.eq(email))
            .filter(users::Column::DeletedAt.is_null()) // soft delete filter — always required
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(result.map(|m| User {
            id: m.id,
            name: m.name,
            email: m.email,
            password_hash: m.password_hash,
            created_at: m.created_at.to_utc(),
            updated_at: m.updated_at.to_utc(),
        }))
    }

    async fn find_by_id(&self, id: Uuid) -> Result<User, AppError> {
        let result = users::Entity::find_by_id(id)
            .filter(users::Column::DeletedAt.is_null()) // soft delete filter — always required
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::UserNotFound(id))?;

        Ok(User {
            id: result.id,
            name: result.name,
            email: result.email,
            password_hash: result.password_hash,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn find_roles_by_user_id(&self, user_id: Uuid) -> Result<Vec<Role>, AppError> {
        let user_role_rows = user_roles::Entity::find()
            .filter(user_roles::Column::UserId.eq(user_id))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        let role_ids: Vec<i16> = user_role_rows.iter().map(|r| r.role_id).collect();

        let role_rows = roles::Entity::find()
            .filter(roles::Column::Id.is_in(role_ids))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(role_rows
            .into_iter()
            .map(|r| Role {
                id: r.id,
                name: r.name,
            })
            .collect())
    }

    async fn find_tournament_ids_by_user_id(&self, user_id: Uuid) -> Result<Vec<Uuid>, AppError> {
        let tournament_admin_rows = tournament_admins::Entity::find()
            .filter(tournament_admins::Column::UserId.eq(user_id))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(tournament_admin_rows
            .into_iter()
            .map(|r| r.tournament_id)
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

        let result = new_user
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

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

        user_role
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(())
    }

    async fn update_role(&self, user_id: Uuid, role_id: i16) -> Result<(), AppError> {
        // Delete existing role assignment
        user_roles::Entity::delete_many()
            .filter(user_roles::Column::UserId.eq(user_id))
            .exec(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Assign new role
        let user_role = user_roles::ActiveModel {
            user_id: Set(user_id),
            role_id: Set(role_id),
        };

        user_role
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(())
    }

    async fn assign_tournament_admins(
        &self,
        user_id: Uuid,
        tournament_ids: Vec<Uuid>,
    ) -> Result<(), AppError> {
        for tournament_id in tournament_ids {
            let tournament_admin = tournament_admins::ActiveModel {
                tournament_id: Set(tournament_id),
                user_id: Set(user_id),
                granted_at: Set(Utc::now().into()),
            };
            tournament_admin
                .insert(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;
        }
        Ok(())
    }

    async fn remove_all_tournament_admins(&self, user_id: Uuid) -> Result<(), AppError> {
        tournament_admins::Entity::delete_many()
            .filter(tournament_admins::Column::UserId.eq(user_id))
            .exec(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(())
    }

    async fn update(
        &self,
        id: Uuid,
        name: Option<String>,
        email: Option<String>,
    ) -> Result<User, AppError> {
        // Find the user first to check if it exists and is not deleted
        let user = users::Entity::find_by_id(id)
            .filter(users::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::UserNotFound(id))?;

        let mut user_active: users::ActiveModel = user.into_active_model();

        if let Some(name) = name {
            user_active.name = Set(name);
        }
        if let Some(email) = email {
            user_active.email = Set(email);
        }
        user_active.updated_at = Set(Utc::now().into());

        let result = user_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(User {
            id: result.id,
            name: result.name,
            email: result.email,
            password_hash: result.password_hash,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        // Check if user exists and is not already deleted
        let user = users::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::UserNotFound(id))?;

        if user.deleted_at.is_some() {
            return Err(AppError::UserAlreadyDeleted(id));
        }

        let mut user_active: users::ActiveModel = user.into_active_model();
        user_active.deleted_at = Set(Some(Utc::now().into()));
        user_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<User, AppError> {
        // Check if user exists and is deleted
        let user = users::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::UserNotFound(id))?;

        if user.deleted_at.is_none() {
            return Err(AppError::UserNotFound(id));
        }

        let mut user_active: users::ActiveModel = user.into_active_model();
        user_active.deleted_at = Set(None);
        user_active.updated_at = Set(Utc::now().into());

        let result = user_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(User {
            id: result.id,
            name: result.name,
            email: result.email,
            password_hash: result.password_hash,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }
}
