use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, JoinType, Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
    RelationTrait, Set, TransactionTrait,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::role::Role;
use crate::domain::models::user::User;
use crate::domain::pagination;
use crate::domain::repositories::user_repository::{UserListParams, UserRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::{roles, tournament_admins, user_roles, users};
use crate::infrastructure::database::search_filters::ilike_contains;

pub struct SeaUserRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaUserRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn to_domain(model: users::Model) -> User {
        User {
            id: model.id,
            name: model.name,
            email: model.email,
            password_hash: model.password_hash,
            created_at: model.created_at.to_utc(),
            updated_at: model.updated_at.to_utc(),
            deleted_at: model.deleted_at.map(|d| d.to_utc()),
        }
    }

    async fn insert_user(
        connection: &impl ConnectionTrait,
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
            .insert(connection)
            .await
            .map_err(AppError::from_db_err)?;
        Ok(Self::to_domain(result))
    }

    async fn insert_role(
        connection: &impl ConnectionTrait,
        user_id: Uuid,
        role_id: i16,
    ) -> Result<(), AppError> {
        user_roles::ActiveModel {
            user_id: Set(user_id),
            role_id: Set(role_id),
        }
        .insert(connection)
        .await
        .map_err(AppError::from_db_err)?;
        Ok(())
    }

    async fn replace_role(
        connection: &impl ConnectionTrait,
        user_id: Uuid,
        role_id: i16,
    ) -> Result<(), AppError> {
        user_roles::Entity::delete_many()
            .filter(user_roles::Column::UserId.eq(user_id))
            .exec(connection)
            .await
            .map_err(AppError::from_db_err)?;
        Self::insert_role(connection, user_id, role_id).await
    }

    async fn insert_tournament_admins(
        connection: &impl ConnectionTrait,
        user_id: Uuid,
        tournament_ids: &[Uuid],
    ) -> Result<(), AppError> {
        for tournament_id in tournament_ids {
            tournament_admins::ActiveModel {
                tournament_id: Set(*tournament_id),
                user_id: Set(user_id),
                granted_at: Set(Utc::now().into()),
            }
            .insert(connection)
            .await
            .map_err(AppError::from_db_err)?;
        }
        Ok(())
    }

    async fn remove_tournament_admins(
        connection: &impl ConnectionTrait,
        user_id: Uuid,
    ) -> Result<(), AppError> {
        tournament_admins::Entity::delete_many()
            .filter(tournament_admins::Column::UserId.eq(user_id))
            .exec(connection)
            .await
            .map_err(AppError::from_db_err)?;
        Ok(())
    }

    async fn update_user_fields(
        connection: &impl ConnectionTrait,
        id: Uuid,
        name: Option<String>,
        email: Option<String>,
    ) -> Result<User, AppError> {
        let user = users::Entity::find_by_id(id)
            .filter(users::Column::DeletedAt.is_null())
            .one(connection)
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
            .update(connection)
            .await
            .map_err(AppError::from_db_err)?;
        Ok(Self::to_domain(result))
    }
}

#[async_trait]
impl UserRepository for SeaUserRepository {
    async fn list(&self, params: UserListParams) -> Result<Vec<User>, AppError> {
        let (page, page_size) = pagination::normalize(params.page, params.page_size);

        let mut query = users::Entity::find();

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(users::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive)
        if let Some(search) = &params.search {
            query = query.filter(
                Condition::any()
                    .add(ilike_contains(users::Column::Name, search))
                    .add(ilike_contains(users::Column::Email, search)),
            );
        }

        // Apply pagination
        let results = query
            .order_by(users::Column::CreatedAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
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
                deleted_at: m.deleted_at.map(|d| d.to_utc()),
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
            query = query.filter(
                Condition::any()
                    .add(ilike_contains(users::Column::Name, search))
                    .add(ilike_contains(users::Column::Email, search)),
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
            deleted_at: m.deleted_at.map(|d| d.to_utc()),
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
            deleted_at: result.deleted_at.map(|d| d.to_utc()),
        })
    }

    async fn find_roles_by_user_id(&self, user_id: Uuid) -> Result<Vec<Role>, AppError> {
        let role_rows = roles::Entity::find()
            .join(JoinType::InnerJoin, roles::Relation::UserRoles.def())
            .filter(user_roles::Column::UserId.eq(user_id))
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
        Self::insert_user(self.db.as_ref(), email, password_hash, name).await
    }

    async fn create_with_assignments(
        &self,
        email: String,
        password_hash: String,
        name: String,
        role_id: i16,
        tournament_ids: Option<Vec<Uuid>>,
    ) -> Result<User, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        let user = Self::insert_user(&txn, email, password_hash, name).await?;
        Self::insert_role(&txn, user.id, role_id).await?;
        if let Some(tournament_ids) = tournament_ids {
            Self::insert_tournament_admins(&txn, user.id, &tournament_ids).await?;
        }
        txn.commit().await.map_err(AppError::from_db_err)?;
        Ok(user)
    }

    async fn assign_role(&self, user_id: Uuid, role_id: i16) -> Result<(), AppError> {
        Self::insert_role(self.db.as_ref(), user_id, role_id).await
    }

    async fn update_role(&self, user_id: Uuid, role_id: i16) -> Result<(), AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::replace_role(&txn, user_id, role_id).await?;
        txn.commit().await.map_err(AppError::from_db_err)
    }

    async fn assign_tournament_admins(
        &self,
        user_id: Uuid,
        tournament_ids: Vec<Uuid>,
    ) -> Result<(), AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::insert_tournament_admins(&txn, user_id, &tournament_ids).await?;
        txn.commit().await.map_err(AppError::from_db_err)
    }

    async fn remove_all_tournament_admins(&self, user_id: Uuid) -> Result<(), AppError> {
        Self::remove_tournament_admins(self.db.as_ref(), user_id).await
    }

    async fn update(
        &self,
        id: Uuid,
        name: Option<String>,
        email: Option<String>,
    ) -> Result<User, AppError> {
        Self::update_user_fields(self.db.as_ref(), id, name, email).await
    }

    async fn update_with_assignments(
        &self,
        id: Uuid,
        name: Option<String>,
        email: Option<String>,
        role_id: Option<i16>,
        tournament_ids: Option<Vec<Uuid>>,
    ) -> Result<User, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        let user = Self::update_user_fields(&txn, id, name, email).await?;
        if let Some(role_id) = role_id {
            Self::replace_role(&txn, id, role_id).await?;
        }
        if let Some(tournament_ids) = tournament_ids {
            Self::remove_tournament_admins(&txn, id).await?;
            Self::insert_tournament_admins(&txn, id, &tournament_ids).await?;
        }
        txn.commit().await.map_err(AppError::from_db_err)?;
        Ok(user)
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
            return Err(AppError::UserNotDeleted(id));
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
            deleted_at: result.deleted_at.map(|d| d.to_utc()),
        })
    }
}
