use async_trait::async_trait;
use sea_orm::{DatabaseConnection, EntityTrait, Order, PaginatorTrait, QueryFilter, QueryOrder};
use std::sync::Arc;

use crate::domain::models::role::Role;
use crate::domain::pagination;
use crate::domain::repositories::role_repository::{RoleListParams, RoleRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::roles;
use crate::infrastructure::database::search_filters::ilike_contains;

pub struct SeaRoleRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaRoleRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl RoleRepository for SeaRoleRepository {
    async fn list(&self, params: RoleListParams) -> Result<Vec<Role>, AppError> {
        let (page, page_size) = pagination::normalize(params.page, params.page_size);

        let mut query = roles::Entity::find();

        // Apply search filter (case-insensitive)
        if let Some(search) = &params.search {
            query = query.filter(ilike_contains(roles::Column::Name, search));
        }

        // Apply pagination
        let results = query
            .order_by(roles::Column::Id, Order::Asc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| Role {
                id: m.id,
                name: m.name,
            })
            .collect())
    }

    async fn count(&self, search: Option<&str>) -> Result<u64, AppError> {
        let mut query = roles::Entity::find();

        // Apply search filter (case-insensitive)
        if let Some(search) = search {
            query = query.filter(ilike_contains(roles::Column::Name, search));
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }
}
