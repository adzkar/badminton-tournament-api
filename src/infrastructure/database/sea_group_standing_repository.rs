use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, QueryFilter, QuerySelect, QueryTrait, Set, TransactionTrait,
};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::group_standing::{GroupStanding, TiebreakMethod};
use crate::domain::repositories::group_standing_repository::{
    GroupStandingRepository, MatchStandingResult, StandingPositionUpdate,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::{group_standing, groups, player_pairs};
use crate::infrastructure::database::group_standing_tx::calculate_positions_in_txn;
use crate::infrastructure::database::tournament_integrity::ensure_group_pair_same_tournament;

pub struct SeaGroupStandingRepository {
    db: Arc<DatabaseConnection>,
}

struct StandingDelta {
    pair_id: Uuid,
    matches_played: i16,
    wins: i16,
    losses: i16,
    pf: i16,
    pa: i16,
    create_if_missing: bool,
    clamp_counts: bool,
}

impl SeaGroupStandingRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn count_after_delta(value: i16, delta: i16, clamp: bool) -> i16 {
        let updated = value + delta;
        if clamp {
            updated.max(0)
        } else {
            updated
        }
    }

    pub(crate) async fn lock_group_for_update(
        connection: &impl ConnectionTrait,
        group_id: Uuid,
    ) -> Result<(), AppError> {
        groups::Entity::find_by_id(group_id)
            .lock_exclusive()
            .one(connection)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::GroupNotFound(group_id))?;
        Ok(())
    }

    async fn apply_standing_delta(
        connection: &impl ConnectionTrait,
        group_id: Uuid,
        delta: StandingDelta,
    ) -> Result<(), AppError> {
        ensure_group_pair_same_tournament(connection, group_id, delta.pair_id).await?;
        let existing = group_standing::Entity::find()
            .filter(group_standing::Column::GroupId.eq(group_id))
            .filter(group_standing::Column::PairId.eq(delta.pair_id))
            .lock_exclusive()
            .one(connection)
            .await
            .map_err(AppError::from_db_err)?;

        if existing.is_none() && !delta.create_if_missing {
            return Ok(());
        }

        let base = existing.clone().unwrap_or(group_standing::Model {
            id: Uuid::new_v4(),
            group_id,
            pair_id: delta.pair_id,
            matches_played: 0,
            wins: 0,
            losses: 0,
            pf: 0,
            pa: 0,
            pd: 0,
            position: None,
            tiebreak_method: None,
            updated_at: Utc::now().into(),
        });
        let matches_played = Self::count_after_delta(
            base.matches_played,
            delta.matches_played,
            delta.clamp_counts,
        );
        let wins = Self::count_after_delta(base.wins, delta.wins, delta.clamp_counts);
        let losses = Self::count_after_delta(base.losses, delta.losses, delta.clamp_counts);
        let pf = base.pf + delta.pf;
        let pa = base.pa + delta.pa;
        let pd = pf - pa;

        if let Some(existing) = existing {
            let mut active: group_standing::ActiveModel = existing.into_active_model();
            active.matches_played = Set(matches_played);
            active.wins = Set(wins);
            active.losses = Set(losses);
            active.pf = Set(pf);
            active.pa = Set(pa);
            active.pd = Set(pd);
            active.updated_at = Set(Utc::now().into());
            active
                .update(connection)
                .await
                .map_err(AppError::from_db_err)?;
        } else {
            group_standing::ActiveModel {
                id: Set(base.id),
                group_id: Set(group_id),
                pair_id: Set(delta.pair_id),
                matches_played: Set(matches_played),
                wins: Set(wins),
                losses: Set(losses),
                pf: Set(pf),
                pa: Set(pa),
                pd: Set(pd),
                position: Set(None),
                tiebreak_method: Set(None),
                updated_at: Set(Utc::now().into()),
            }
            .insert(connection)
            .await
            .map_err(AppError::from_db_err)?;
        }

        Ok(())
    }

    pub(crate) async fn apply_match_result_inner(
        connection: &impl ConnectionTrait,
        result: MatchStandingResult,
        reverse: bool,
    ) -> Result<(), AppError> {
        let direction = if reverse { -1 } else { 1 };
        let create_if_missing = !reverse;
        let clamp_counts = reverse;
        Self::apply_standing_delta(
            connection,
            result.group_id,
            StandingDelta {
                pair_id: result.winner_pair_id,
                matches_played: direction,
                wins: direction,
                losses: 0,
                pf: result.winner_score * direction,
                pa: result.loser_score * direction,
                create_if_missing,
                clamp_counts,
            },
        )
        .await?;
        Self::apply_standing_delta(
            connection,
            result.group_id,
            StandingDelta {
                pair_id: result.loser_pair_id,
                matches_played: direction,
                wins: 0,
                losses: direction,
                pf: result.loser_score * direction,
                pa: result.winner_score * direction,
                create_if_missing,
                clamp_counts,
            },
        )
        .await
    }

    async fn find_active_standing_for_update(
        connection: &impl ConnectionTrait,
        group_id: Uuid,
        pair_id: Uuid,
    ) -> Result<group_standing::ActiveModel, AppError> {
        ensure_group_pair_same_tournament(connection, group_id, pair_id).await?;
        let existing = group_standing::Entity::find()
            .filter(group_standing::Column::GroupId.eq(group_id))
            .filter(group_standing::Column::PairId.eq(pair_id))
            .lock_exclusive()
            .one(connection)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::GroupStandingNotFound { group_id, pair_id })?;
        Ok(existing.into_active_model())
    }

    pub(crate) async fn apply_position_update(
        connection: &impl ConnectionTrait,
        group_id: Uuid,
        update: StandingPositionUpdate,
    ) -> Result<(), AppError> {
        let mut active =
            Self::find_active_standing_for_update(connection, group_id, update.pair_id).await?;
        active.position = Set(update.position);
        active.tiebreak_method = Set(update
            .tiebreak_method
            .map(|value| value.as_str().to_string()));
        active.updated_at = Set(Utc::now().into());
        active
            .update(connection)
            .await
            .map_err(AppError::from_db_err)?;
        Ok(())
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
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::lock_group_for_update(&txn, standing.group_id).await?;
        ensure_group_pair_same_tournament(&txn, standing.group_id, standing.pair_id).await?;

        let existing = group_standing::Entity::find()
            .filter(group_standing::Column::GroupId.eq(standing.group_id))
            .filter(group_standing::Column::PairId.eq(standing.pair_id))
            .one(&txn)
            .await
            .map_err(AppError::from_db_err)?;

        let result = if let Some(existing) = existing {
            // Update existing
            let mut active: group_standing::ActiveModel = existing.into_active_model();

            active.matches_played = Set(standing.matches_played);
            active.wins = Set(standing.wins);
            active.losses = Set(standing.losses);
            active.pf = Set(standing.pf);
            active.pa = Set(standing.pa);
            active.pd = Set(standing.pd);
            active.position = Set(standing.position);
            active.tiebreak_method = Set(standing.tiebreak_method.map(|t| t.as_str().to_string()));
            active.updated_at = Set(Utc::now().into());

            active.update(&txn).await.map_err(AppError::from_db_err)?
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

            new_standing
                .insert(&txn)
                .await
                .map_err(AppError::from_db_err)?
        };
        txn.commit().await.map_err(AppError::from_db_err)?;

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
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::lock_group_for_update(&txn, group_id).await?;
        let mut active = Self::find_active_standing_for_update(&txn, group_id, pair_id).await?;

        active.matches_played = Set(matches_played);
        active.wins = Set(wins);
        active.losses = Set(losses);
        active.pf = Set(pf);
        active.pa = Set(pa);
        active.pd = Set(pd);
        active.updated_at = Set(Utc::now().into());

        let result = active.update(&txn).await.map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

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
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::lock_group_for_update(&txn, group_id).await?;
        let mut active = Self::find_active_standing_for_update(&txn, group_id, pair_id).await?;

        active.position = Set(Some(position));
        active.tiebreak_method = Set(tiebreak_method.map(|t| t.as_str().to_string()));
        active.updated_at = Set(Utc::now().into());

        let result = active.update(&txn).await.map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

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
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::lock_group_for_update(&txn, group_id).await?;
        let mut active = Self::find_active_standing_for_update(&txn, group_id, pair_id).await?;

        active.position = Set(None);
        active.tiebreak_method = Set(None);
        active.updated_at = Set(Utc::now().into());

        let result = active.update(&txn).await.map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)?;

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

    async fn apply_match_result(&self, result: MatchStandingResult) -> Result<(), AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::lock_group_for_update(&txn, result.group_id).await?;
        Self::apply_match_result_inner(&txn, result, false).await?;
        txn.commit().await.map_err(AppError::from_db_err)
    }

    async fn reverse_match_result(&self, result: MatchStandingResult) -> Result<(), AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::lock_group_for_update(&txn, result.group_id).await?;
        Self::apply_match_result_inner(&txn, result, true).await?;
        txn.commit().await.map_err(AppError::from_db_err)
    }

    async fn recalculate_positions(&self, group_id: Uuid) -> Result<(), AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::lock_group_for_update(&txn, group_id).await?;
        calculate_positions_in_txn(&txn, group_id).await?;
        txn.commit().await.map_err(AppError::from_db_err)
    }

    async fn replace_positions(
        &self,
        group_id: Uuid,
        updates: Vec<StandingPositionUpdate>,
    ) -> Result<(), AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::lock_group_for_update(&txn, group_id).await?;
        for update in updates {
            Self::apply_position_update(&txn, group_id, update).await?;
        }
        txn.commit().await.map_err(AppError::from_db_err)
    }

    async fn reset_group(&self, group_id: Uuid) -> Result<(), AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        Self::lock_group_for_update(&txn, group_id).await?;
        // Delete all standings for this group
        group_standing::Entity::delete_many()
            .filter(group_standing::Column::GroupId.eq(group_id))
            .exec(&txn)
            .await
            .map_err(AppError::from_db_err)?;
        txn.commit().await.map_err(AppError::from_db_err)
    }
}
