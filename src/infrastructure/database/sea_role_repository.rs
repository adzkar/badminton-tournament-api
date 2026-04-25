use async_trait::async_trait;
use sea_orm::{
    ColumnTrait, DatabaseConnection, EntityTrait, Order, PaginatorTrait, QueryFilter, QueryOrder,
};
use std::sync::Arc;

use crate::domain::models::role::Role;
use crate::domain::repositories::role_repository::{RoleListParams, RoleRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::roles;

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
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);
        let offset = (page - 1) * page_size;

        let mut query = roles::Entity::find();

        // Apply search filter (case-insensitive)
        if let Some(search) = &params.search {
            let search_lower = search.to_lowercase();
            query = query.filter(roles::Column::Name.like(format!("%{}%", search_lower)));
        }

        // Apply pagination
        let results = query
            .order_by(roles::Column::Id, Order::Asc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(offset as u64)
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
            let search_lower = search.to_lowercase();
            query = query.filter(roles::Column::Name.like(format!("%{}%", search_lower)));
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }
}
