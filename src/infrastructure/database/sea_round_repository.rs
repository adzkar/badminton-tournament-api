use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, JoinType,
    Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, RelationTrait, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::round::{Round, RoundWithPhase};
use crate::domain::repositories::round_repository::{RoundListParams, RoundRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::{phase, round};

pub struct SeaRoundRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaRoundRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl RoundRepository for SeaRoundRepository {
    async fn list(&self, params: RoundListParams) -> Result<Vec<Round>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);
        let offset = (page - 1) * page_size;

        let mut query = round::Entity::find();

        // Filter by phase_id
        query = query.filter(round::Column::PhaseId.eq(params.phase_id));

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(round::Column::DeletedAt.is_null());
        }

        // Apply search filter if provided
        if let Some(search_term) = params.search {
            let search_pattern = format!("%{}%", search_term);
            query = query.filter(round::Column::Name.like(&search_pattern));
        }

        // Apply pagination
        let results = query
            .order_by(round::Column::Sequence, Order::Asc)
            .order_by(round::Column::CreatedAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(offset)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| Round {
                id: m.id,
                phase_id: m.phase_id,
                name: m.name,
                sequence: m.sequence,
                created_at: m.created_at.to_utc(),
                updated_at: m.updated_at.to_utc(),
                deleted_at: m.deleted_at.map(|dt| dt.to_utc()),
            })
            .collect())
    }

    async fn list_with_phase(
        &self,
        params: RoundListParams,
    ) -> Result<Vec<RoundWithPhase>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);
        let offset = (page - 1) * page_size;

        let mut query = QuerySelect::join(
            round::Entity::find(),
            JoinType::InnerJoin,
            round::Relation::Phase.def(),
        );

        // Filter by phase_id
        query = query.filter(round::Column::PhaseId.eq(params.phase_id));

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(round::Column::DeletedAt.is_null());
        }

        // Apply search filter if provided
        if let Some(search_term) = params.search {
            let search_pattern = format!("%{}%", search_term);
            query = query.filter(round::Column::Name.like(&search_pattern));
        }

        // Apply pagination and get results
        let results = query
            .order_by(round::Column::Sequence, Order::Asc)
            .order_by(round::Column::CreatedAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(offset)
            .await
            .map_err(AppError::from_db_err)?;

        // Convert to RoundWithPhase models with phase lookup
        let mut rounds_with_phase = Vec::new();
        for round_model in results {
            // Get phase information for each round
            let phase_model = phase::Entity::find_by_id(round_model.phase_id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::PhaseNotFound(round_model.phase_id))?;

            rounds_with_phase.push(RoundWithPhase {
                id: round_model.id,
                phase_id: round_model.phase_id,
                phase_name: phase_model.name,
                name: round_model.name,
                sequence: round_model.sequence,
                created_at: round_model.created_at.to_utc(),
                updated_at: round_model.updated_at.to_utc(),
                deleted_at: round_model.deleted_at.map(|dt| dt.to_utc()),
            });
        }

        Ok(rounds_with_phase)
    }

    async fn count(
        &self,
        phase_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
    ) -> Result<u64, AppError> {
        let mut query = round::Entity::find();

        // Filter by phase_id
        query = query.filter(round::Column::PhaseId.eq(phase_id));

        // Apply soft delete filter
        if !include_deleted {
            query = query.filter(round::Column::DeletedAt.is_null());
        }

        // Apply search filter if provided
        if let Some(search_term) = search {
            let search_pattern = format!("%{}%", search_term);
            query = query.filter(round::Column::Name.like(&search_pattern));
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Round, AppError> {
        let result = round::Entity::find_by_id(id)
            .filter(round::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::RoundNotFound(id))?;

        Ok(Round {
            id: result.id,
            phase_id: result.phase_id,
            name: result.name,
            sequence: result.sequence,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn find_by_id_with_phase(&self, id: Uuid) -> Result<RoundWithPhase, AppError> {
        let round_model = round::Entity::find_by_id(id)
            .filter(round::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::RoundNotFound(id))?;

        // Get phase information
        let phase_model = phase::Entity::find_by_id(round_model.phase_id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PhaseNotFound(round_model.phase_id))?;

        Ok(RoundWithPhase {
            id: round_model.id,
            phase_id: round_model.phase_id,
            phase_name: phase_model.name,
            name: round_model.name,
            sequence: round_model.sequence,
            created_at: round_model.created_at.to_utc(),
            updated_at: round_model.updated_at.to_utc(),
            deleted_at: round_model.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn create(&self, phase_id: Uuid, name: String, sequence: i16) -> Result<Round, AppError> {
        let new_round = round::ActiveModel {
            id: Set(Uuid::new_v4()),
            phase_id: Set(phase_id),
            name: Set(name),
            sequence: Set(sequence),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        };

        let result = new_round
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Round {
            id: result.id,
            phase_id: result.phase_id,
            name: result.name,
            sequence: result.sequence,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn update(
        &self,
        id: Uuid,
        name: Option<String>,
        sequence: Option<i16>,
    ) -> Result<Round, AppError> {
        let round_entity = round::Entity::find_by_id(id)
            .filter(round::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::RoundNotFound(id))?;

        let mut round_active: round::ActiveModel = round_entity.into_active_model();

        if let Some(name) = name {
            round_active.name = Set(name);
        }
        if let Some(sequence) = sequence {
            round_active.sequence = Set(sequence);
        }
        round_active.updated_at = Set(Utc::now().into());

        let result = round_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Round {
            id: result.id,
            phase_id: result.phase_id,
            name: result.name,
            sequence: result.sequence,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let round_entity = round::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::RoundNotFound(id))?;

        if round_entity.deleted_at.is_some() {
            return Err(AppError::RoundAlreadyDeleted(id));
        }

        let mut round_active: round::ActiveModel = round_entity.into_active_model();
        round_active.deleted_at = Set(Some(Utc::now().into()));
        round_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<Round, AppError> {
        let round_entity = round::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::RoundNotFound(id))?;

        if round_entity.deleted_at.is_none() {
            return Err(AppError::RoundNotFound(id));
        }

        let mut round_active: round::ActiveModel = round_entity.into_active_model();
        round_active.deleted_at = Set(None);
        round_active.updated_at = Set(Utc::now().into());

        let result = round_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Round {
            id: result.id,
            phase_id: result.phase_id,
            name: result.name,
            sequence: result.sequence,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }
}
