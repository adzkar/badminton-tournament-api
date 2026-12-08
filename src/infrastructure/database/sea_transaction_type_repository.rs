use async_trait::async_trait;
use sea_orm::{
    ColumnTrait, DatabaseConnection, EntityTrait, Order, QueryFilter, QueryOrder, QuerySelect,
};
use std::sync::Arc;

use crate::domain::models::transaction_type::TransactionType;
use crate::domain::pagination;
use crate::domain::repositories::transaction_type_repository::{
    TransactionTypeListParams, TransactionTypeRepository,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::transaction_type;
use crate::infrastructure::database::search_filters::ilike_contains;

pub struct SeaTransactionTypeRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaTransactionTypeRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl TransactionTypeRepository for SeaTransactionTypeRepository {
    async fn list(
        &self,
        params: TransactionTypeListParams,
    ) -> Result<Vec<TransactionType>, AppError> {
        let (page, page_size) = pagination::normalize(params.page, params.page_size);
        let offset = (page - 1) * page_size;

        let mut query = transaction_type::Entity::find();

        // Apply search filter (case-insensitive)
        if let Some(search) = &params.search {
            query = query.filter(ilike_contains(transaction_type::Column::Name, search));
        }

        // Apply pagination
        let results = query
            .order_by(transaction_type::Column::Id, Order::Asc)
            .limit(page_size)
            .offset(offset)
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| TransactionType {
                id: m.id,
                name: m.name,
            })
            .collect())
    }

    async fn find_by_id(&self, id: i16) -> Result<TransactionType, AppError> {
        let result = transaction_type::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::TransactionTypeNotFound(id))?;

        Ok(TransactionType {
            id: result.id,
            name: result.name,
        })
    }

    async fn find_by_ids(&self, ids: Vec<i16>) -> Result<Vec<TransactionType>, AppError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let results = transaction_type::Entity::find()
            .filter(transaction_type::Column::Id.is_in(ids))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| TransactionType {
                id: m.id,
                name: m.name,
            })
            .collect())
    }
}
