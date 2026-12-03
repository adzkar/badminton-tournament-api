use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, QueryFilter,
    QuerySelect, QueryTrait, Set,
};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group_standing::{GroupStanding, TiebreakMethod};
use crate::domain::repositories::group_standing_repository::GroupStandingRepository;
use crate::error::AppError;
use crate::infrastructure::database::entities::{group_standing, groups, player_pairs};

pub struct SeaGroupStandingRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaGroupStandingRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl GroupStandingRepository for SeaGroupStandingRepository {
    async fn list_by_group(
        &self,
        group_id: Uuid,
        exclude_deleted_related: bool,
    ) -> Result<Vec<GroupStanding>, AppError> {
        let mut query =
            group_standing::Entity::find().filter(group_standing::Column::GroupId.eq(group_id));
        if exclude_deleted_related {
            query = query.filter(
                group_standing::Column::PairId.in_subquery(
                    player_pairs::Entity::find()
                        .filter(player_pairs::Column::DeletedAt.is_null())
                        .select_only()
                        .column(player_pairs::Column::Id)
                        .into_query(),
                ),
            );
        }
        let results = query
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| GroupStanding {
                id: m.id,
                group_id: m.group_id,
                pair_id: m.pair_id,
                matches_played: m.matches_played,
                wins: m.wins,
                losses: m.losses,
                pf: m.pf,
                pa: m.pa,
                pd: m.pd,
                position: m.position,
                tiebreak_method: m
                    .tiebreak_method
                    .and_then(|s| TiebreakMethod::from_str(&s).ok()),
                updated_at: m.updated_at.to_utc(),
            })
            .collect())
    }

    async fn list_by_tournament(
        &self,
        tournament_id: Uuid,
        exclude_deleted_related: bool,
    ) -> Result<Vec<GroupStanding>, AppError> {
        let mut query = group_standing::Entity::find()
            .inner_join(groups::Entity)
            .filter(groups::Column::TournamentId.eq(tournament_id));
        if exclude_deleted_related {
            query = query.filter(groups::Column::DeletedAt.is_null()).filter(
                group_standing::Column::PairId.in_subquery(
                    player_pairs::Entity::find()
                        .filter(player_pairs::Column::DeletedAt.is_null())
                        .select_only()
                        .column(player_pairs::Column::Id)
                        .into_query(),
                ),
            );
        }
        let results = query
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| GroupStanding {
                id: m.id,
                group_id: m.group_id,
                pair_id: m.pair_id,
                matches_played: m.matches_played,
                wins: m.wins,
                losses: m.losses,
                pf: m.pf,
                pa: m.pa,
                pd: m.pd,
                position: m.position,
                tiebreak_method: m
                    .tiebreak_method
                    .and_then(|s| TiebreakMethod::from_str(&s).ok()),
                updated_at: m.updated_at.to_utc(),
            })
            .collect())
    }

    async fn find_by_group_and_pair(
        &self,
        group_id: Uuid,
        pair_id: Uuid,
    ) -> Result<Option<GroupStanding>, AppError> {
        let result = group_standing::Entity::find()
            .filter(group_standing::Column::GroupId.eq(group_id))
            .filter(group_standing::Column::PairId.eq(pair_id))
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(result.map(|m| GroupStanding {
            id: m.id,
            group_id: m.group_id,
            pair_id: m.pair_id,
            matches_played: m.matches_played,
            wins: m.wins,
            losses: m.losses,
            pf: m.pf,
            pa: m.pa,
            pd: m.pd,
            position: m.position,
            tiebreak_method: m
                .tiebreak_method
                .and_then(|s| TiebreakMethod::from_str(&s).ok()),
            updated_at: m.updated_at.to_utc(),
        }))
    }

    async fn create_or_update(&self, standing: GroupStanding) -> Result<GroupStanding, AppError> {
        let existing = self
            .find_by_group_and_pair(standing.group_id, standing.pair_id)
            .await?;

        if let Some(existing) = existing {
            // Update existing
            let mut active: group_standing::ActiveModel =
                group_standing::Entity::find_by_id(existing.id)
                    .one(self.db.as_ref())
                    .await
                    .map_err(AppError::from_db_err)?
                    .ok_or(AppError::GroupNotFound(standing.group_id))?
                    .into_active_model();

            active.matches_played = Set(standing.matches_played);
            active.wins = Set(standing.wins);
            active.losses = Set(standing.losses);
            active.pf = Set(standing.pf);
            active.pa = Set(standing.pa);
            active.pd = Set(standing.pd);
            active.position = Set(standing.position);
            active.tiebreak_method = Set(standing.tiebreak_method.map(|t| t.as_str().to_string()));
            active.updated_at = Set(Utc::now().into());

            let result = active
                .update(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            Ok(GroupStanding {
                id: result.id,
                group_id: result.group_id,
                pair_id: result.pair_id,
                matches_played: result.matches_played,
                wins: result.wins,
                losses: result.losses,
                pf: result.pf,
                pa: result.pa,
                pd: result.pd,
                position: result.position,
                tiebreak_method: result
                    .tiebreak_method
                    .and_then(|s| TiebreakMethod::from_str(&s).ok()),
                updated_at: result.updated_at.to_utc(),
            })
        } else {
            // Create new
            let new_standing = group_standing::ActiveModel {
                id: Set(Uuid::new_v4()),
                group_id: Set(standing.group_id),
                pair_id: Set(standing.pair_id),
                matches_played: Set(standing.matches_played),
                wins: Set(standing.wins),
                losses: Set(standing.losses),
                pf: Set(standing.pf),
                pa: Set(standing.pa),
                pd: Set(standing.pd),
                position: Set(standing.position),
                tiebreak_method: Set(standing.tiebreak_method.map(|t| t.as_str().to_string())),
                updated_at: Set(Utc::now().into()),
            };

            let result = new_standing
                .insert(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            Ok(GroupStanding {
                id: result.id,
                group_id: result.group_id,
                pair_id: result.pair_id,
                matches_played: result.matches_played,
                wins: result.wins,
                losses: result.losses,
                pf: result.pf,
                pa: result.pa,
                pd: result.pd,
                position: result.position,
                tiebreak_method: result
                    .tiebreak_method
                    .and_then(|s| TiebreakMethod::from_str(&s).ok()),
                updated_at: result.updated_at.to_utc(),
            })
        }
    }

    async fn update(
        &self,
        group_id: Uuid,
        pair_id: Uuid,
        matches_played: i16,
        wins: i16,
        losses: i16,
        pf: i16,
        pa: i16,
        pd: i16,
    ) -> Result<GroupStanding, AppError> {
        let existing = self
            .find_by_group_and_pair(group_id, pair_id)
            .await?
            .ok_or(AppError::GroupNotFound(group_id))?;

        let mut active: group_standing::ActiveModel =
            group_standing::Entity::find_by_id(existing.id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::GroupNotFound(group_id))?
                .into_active_model();

        active.matches_played = Set(matches_played);
        active.wins = Set(wins);
        active.losses = Set(losses);
        active.pf = Set(pf);
        active.pa = Set(pa);
        active.pd = Set(pd);
        active.updated_at = Set(Utc::now().into());

        let result = active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(GroupStanding {
            id: result.id,
            group_id: result.group_id,
            pair_id: result.pair_id,
            matches_played: result.matches_played,
            wins: result.wins,
            losses: result.losses,
            pf: result.pf,
            pa: result.pa,
            pd: result.pd,
            position: result.position,
            tiebreak_method: result
                .tiebreak_method
                .and_then(|s| TiebreakMethod::from_str(&s).ok()),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn set_position(
        &self,
        group_id: Uuid,
        pair_id: Uuid,
        position: i16,
        tiebreak_method: Option<TiebreakMethod>,
    ) -> Result<GroupStanding, AppError> {
        let existing = self
            .find_by_group_and_pair(group_id, pair_id)
            .await?
            .ok_or(AppError::GroupNotFound(group_id))?;

        let mut active: group_standing::ActiveModel =
            group_standing::Entity::find_by_id(existing.id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::GroupNotFound(group_id))?
                .into_active_model();

        active.position = Set(Some(position));
        active.tiebreak_method = Set(tiebreak_method.map(|t| t.as_str().to_string()));
        active.updated_at = Set(Utc::now().into());

        let result = active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(GroupStanding {
            id: result.id,
            group_id: result.group_id,
            pair_id: result.pair_id,
            matches_played: result.matches_played,
            wins: result.wins,
            losses: result.losses,
            pf: result.pf,
            pa: result.pa,
            pd: result.pd,
            position: result.position,
            tiebreak_method: result
                .tiebreak_method
                .and_then(|s| TiebreakMethod::from_str(&s).ok()),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn clear_position(
        &self,
        group_id: Uuid,
        pair_id: Uuid,
    ) -> Result<GroupStanding, AppError> {
        let existing = self
            .find_by_group_and_pair(group_id, pair_id)
            .await?
            .ok_or(AppError::GroupNotFound(group_id))?;

        let mut active: group_standing::ActiveModel =
            group_standing::Entity::find_by_id(existing.id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::GroupNotFound(group_id))?
                .into_active_model();

        active.position = Set(None);
        active.tiebreak_method = Set(None);
        active.updated_at = Set(Utc::now().into());

        let result = active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(GroupStanding {
            id: result.id,
            group_id: result.group_id,
            pair_id: result.pair_id,
            matches_played: result.matches_played,
            wins: result.wins,
            losses: result.losses,
            pf: result.pf,
            pa: result.pa,
            pd: result.pd,
            position: result.position,
            tiebreak_method: result
                .tiebreak_method
                .and_then(|s| TiebreakMethod::from_str(&s).ok()),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn reset_group(&self, group_id: Uuid) -> Result<(), AppError> {
        // Delete all standings for this group
        group_standing::Entity::delete_many()
            .filter(group_standing::Column::GroupId.eq(group_id))
            .exec(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }
}
