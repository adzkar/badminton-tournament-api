use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, EntityTrait, IntoActiveModel,
    Order, PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::phase::{Phase, PhaseType};
use crate::domain::pagination;
use crate::domain::repositories::phase_repository::{PhaseListParams, PhaseRepository};
use crate::error::AppError;
use crate::infrastructure::database::entities::phase;
use crate::infrastructure::database::search_filters::like_contains;
use crate::infrastructure::database::tournament_access::check_tournament_access;

pub struct SeaPhaseRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaPhaseRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl PhaseRepository for SeaPhaseRepository {
    async fn list(&self, params: PhaseListParams) -> Result<Vec<Phase>, AppError> {
        let (page, page_size) = pagination::normalize(params.page, params.page_size);

        let mut query = phase::Entity::find();

        // Filter by tournament_id
        query = query.filter(phase::Column::TournamentId.eq(params.tournament_id));

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(phase::Column::DeletedAt.is_null());
        }

        // Apply search filter if provided
        if let Some(search_term) = params.search {
            query = query.filter(
                Condition::any()
                    .add(like_contains(
                        (phase::Entity, phase::Column::Name),
                        &search_term,
                    ))
                    .add(like_contains(
                        (phase::Entity, phase::Column::Type),
                        &search_term,
                    )),
            );
        }

        // Apply pagination
        let results = query
            .order_by(phase::Column::Sequence, Order::Asc)
            .order_by(phase::Column::CreatedAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| Phase {
                id: m.id,
                tournament_id: m.tournament_id,
                phase_type: PhaseType::from_str(&m.r#type).unwrap_or(PhaseType::Group),
                name: m.name,
                sequence: m.sequence,
                second_place_slots: m.second_place_slots,
                created_at: m.created_at.to_utc(),
                updated_at: m.updated_at.to_utc(),
                deleted_at: m.deleted_at.map(|dt| dt.to_utc()),
            })
            .collect())
    }

    async fn count(
        &self,
        tournament_id: Uuid,
        include_deleted: bool,
        search: Option<String>,
    ) -> Result<u64, AppError> {
        let mut query = phase::Entity::find();

        // Filter by tournament_id
        query = query.filter(phase::Column::TournamentId.eq(tournament_id));

        // Apply soft delete filter
        if !include_deleted {
            query = query.filter(phase::Column::DeletedAt.is_null());
        }

        // Apply search filter if provided
        if let Some(search_term) = search {
            query = query.filter(
                Condition::any()
                    .add(like_contains(
                        (phase::Entity, phase::Column::Name),
                        &search_term,
                    ))
                    .add(like_contains(
                        (phase::Entity, phase::Column::Type),
                        &search_term,
                    )),
            );
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Phase, AppError> {
        let result = phase::Entity::find_by_id(id)
            .filter(phase::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PhaseNotFound(id))?;

        Ok(Phase {
            id: result.id,
            tournament_id: result.tournament_id,
            phase_type: PhaseType::from_str(&result.r#type).unwrap_or(PhaseType::Group),
            name: result.name,
            sequence: result.sequence,
            second_place_slots: result.second_place_slots,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn find_by_id_including_deleted(&self, id: Uuid) -> Result<Phase, AppError> {
        let result = phase::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PhaseNotFound(id))?;

        Ok(Phase {
            id: result.id,
            tournament_id: result.tournament_id,
            phase_type: PhaseType::from_str(&result.r#type).unwrap_or(PhaseType::Group),
            name: result.name,
            sequence: result.sequence,
            second_place_slots: result.second_place_slots,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn find_knockout_phase(&self, tournament_id: Uuid) -> Result<Option<Phase>, AppError> {
        let result = phase::Entity::find()
            .filter(phase::Column::TournamentId.eq(tournament_id))
            .filter(phase::Column::Type.eq("knockout"))
            .filter(phase::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(result.map(|m| Phase {
            id: m.id,
            tournament_id: m.tournament_id,
            phase_type: PhaseType::from_str(&m.r#type).unwrap_or(PhaseType::Group),
            name: m.name,
            sequence: m.sequence,
            second_place_slots: m.second_place_slots,
            created_at: m.created_at.to_utc(),
            updated_at: m.updated_at.to_utc(),
            deleted_at: m.deleted_at.map(|dt| dt.to_utc()),
        }))
    }

    async fn has_playoff_phase(&self, tournament_id: Uuid) -> Result<bool, AppError> {
        let count = phase::Entity::find()
            .filter(phase::Column::TournamentId.eq(tournament_id))
            .filter(phase::Column::Type.eq("playoff"))
            .filter(phase::Column::DeletedAt.is_null())
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(count > 0)
    }

    async fn create(
        &self,
        tournament_id: Uuid,
        phase_type: PhaseType,
        name: String,
        sequence: i16,
    ) -> Result<Phase, AppError> {
        let new_phase = phase::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            r#type: Set(phase_type.as_str().to_string()),
            name: Set(name),
            sequence: Set(sequence),
            second_place_slots: Set(None),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        };

        let result = new_phase
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Phase {
            id: result.id,
            tournament_id: result.tournament_id,
            phase_type: PhaseType::from_str(&result.r#type).unwrap_or(PhaseType::Group),
            name: result.name,
            sequence: result.sequence,
            second_place_slots: result.second_place_slots,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn update(
        &self,
        id: Uuid,
        phase_type: Option<PhaseType>,
        name: Option<String>,
        sequence: Option<i16>,
        second_place_slots: Option<i16>,
    ) -> Result<Phase, AppError> {
        let phase_entity = phase::Entity::find_by_id(id)
            .filter(phase::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PhaseNotFound(id))?;

        let mut phase_active: phase::ActiveModel = phase_entity.into_active_model();

        if let Some(phase_type) = phase_type {
            phase_active.r#type = Set(phase_type.as_str().to_string());
        }
        if let Some(name) = name {
            phase_active.name = Set(name);
        }
        if let Some(sequence) = sequence {
            phase_active.sequence = Set(sequence);
        }
        if let Some(second_place_slots) = second_place_slots {
            phase_active.second_place_slots = Set(Some(second_place_slots));
        }
        phase_active.updated_at = Set(Utc::now().into());

        let result = phase_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Phase {
            id: result.id,
            tournament_id: result.tournament_id,
            phase_type: PhaseType::from_str(&result.r#type).unwrap_or(PhaseType::Group),
            name: result.name,
            sequence: result.sequence,
            second_place_slots: result.second_place_slots,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        let phase_entity = phase::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PhaseNotFound(id))?;

        if phase_entity.deleted_at.is_some() {
            return Err(AppError::PhaseAlreadyDeleted(id));
        }

        let mut phase_active: phase::ActiveModel = phase_entity.into_active_model();
        phase_active.deleted_at = Set(Some(Utc::now().into()));
        phase_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<Phase, AppError> {
        let phase_entity = phase::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PhaseNotFound(id))?;

        if phase_entity.deleted_at.is_none() {
            return Err(AppError::PhaseNotDeleted(id));
        }

        let mut phase_active: phase::ActiveModel = phase_entity.into_active_model();
        phase_active.deleted_at = Set(None);
        phase_active.updated_at = Set(Utc::now().into());

        let result = phase_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Phase {
            id: result.id,
            tournament_id: result.tournament_id,
            phase_type: PhaseType::from_str(&result.r#type).unwrap_or(PhaseType::Group),
            name: result.name,
            sequence: result.sequence,
            second_place_slots: result.second_place_slots,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
            deleted_at: result.deleted_at.map(|dt| dt.to_utc()),
        })
    }

    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError> {
        check_tournament_access(self.db.as_ref(), user_id, tournament_id).await
    }
}
