use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, QueryFilter,
    Set,
};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::second_place_ranking::{SecondPlaceRanking, Advancement};
use crate::domain::repositories::second_place_ranking_repository::SecondPlaceRankingRepository;
use crate::error::AppError;
use crate::infrastructure::database::entities::second_place_ranking;

pub struct SeaSecondPlaceRankingRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaSecondPlaceRankingRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl SecondPlaceRankingRepository for SeaSecondPlaceRankingRepository {
    async fn list_by_tournament(&self, tournament_id: Uuid) -> Result<Vec<SecondPlaceRanking>, AppError> {
        let results = second_place_ranking::Entity::find()
            .filter(second_place_ranking::Column::TournamentId.eq(tournament_id))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(results
            .into_iter()
            .map(|m| SecondPlaceRanking {
                id: m.id,
                tournament_id: m.tournament_id,
                pair_id: m.pair_id,
                group_id: m.group_id,
                rank: m.rank,
                advancement: m
                    .advancement
                    .and_then(|s| Advancement::from_str(&s).ok()),
                updated_at: m.updated_at.to_utc(),
            })
            .collect())
    }

    async fn find_by_pair(&self, pair_id: Uuid) -> Result<Option<SecondPlaceRanking>, AppError> {
        let result = second_place_ranking::Entity::find()
            .filter(second_place_ranking::Column::PairId.eq(pair_id))
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(result.map(|m| SecondPlaceRanking {
            id: m.id,
            tournament_id: m.tournament_id,
            pair_id: m.pair_id,
            group_id: m.group_id,
            rank: m.rank,
            advancement: m
                .advancement
                .and_then(|s| Advancement::from_str(&s).ok()),
            updated_at: m.updated_at.to_utc(),
        }))
    }

    async fn create_or_update(&self, ranking: SecondPlaceRanking) -> Result<SecondPlaceRanking, AppError> {
        let existing = self.find_by_pair(ranking.pair_id).await?;

        if let Some(existing) = existing {
            // Update existing
            let mut active: second_place_ranking::ActiveModel =
                second_place_ranking::Entity::find_by_id(existing.id)
                    .one(self.db.as_ref())
                    .await
                    .map_err(AppError::from_db_err)?
                    .ok_or(AppError::BadRequest("Pair not found".to_string()))?
                    .into_active_model();

            active.rank = Set(ranking.rank);
            active.advancement = Set(ranking.advancement.map(|a| a.as_str().to_string()));
            active.updated_at = Set(Utc::now().into());

            let result = active
                .update(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            Ok(SecondPlaceRanking {
                id: result.id,
                tournament_id: result.tournament_id,
                pair_id: result.pair_id,
                group_id: result.group_id,
                rank: result.rank,
                advancement: result
                    .advancement
                    .and_then(|s| Advancement::from_str(&s).ok()),
                updated_at: result.updated_at.to_utc(),
            })
        } else {
            // Create new
            let new_ranking = second_place_ranking::ActiveModel {
                id: Set(Uuid::new_v4()),
                tournament_id: Set(ranking.tournament_id),
                pair_id: Set(ranking.pair_id),
                group_id: Set(ranking.group_id),
                rank: Set(ranking.rank),
                advancement: Set(ranking.advancement.map(|a| a.as_str().to_string())),
                updated_at: Set(Utc::now().into()),
            };

            let result = new_ranking
                .insert(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            Ok(SecondPlaceRanking {
                id: result.id,
                tournament_id: result.tournament_id,
                pair_id: result.pair_id,
                group_id: result.group_id,
                rank: result.rank,
                advancement: result
                    .advancement
                    .and_then(|s| Advancement::from_str(&s).ok()),
                updated_at: result.updated_at.to_utc(),
            })
        }
    }

    async fn set_rank_and_advancement(
        &self,
        pair_id: Uuid,
        rank: i16,
        advancement: Advancement,
    ) -> Result<SecondPlaceRanking, AppError> {
        let existing = self
            .find_by_pair(pair_id)
            .await?
            .ok_or(AppError::BadRequest("Pair ranking not found".to_string()))?;

        let mut active: second_place_ranking::ActiveModel =
            second_place_ranking::Entity::find_by_id(existing.id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::BadRequest("Pair ranking not found".to_string()))?
                .into_active_model();

        active.rank = Set(Some(rank));
        active.advancement = Set(Some(advancement.as_str().to_string()));
        active.updated_at = Set(Utc::now().into());

        let result = active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(SecondPlaceRanking {
            id: result.id,
            tournament_id: result.tournament_id,
            pair_id: result.pair_id,
            group_id: result.group_id,
            rank: result.rank,
            advancement: result
                .advancement
                .and_then(|s| Advancement::from_str(&s).ok()),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn reset_tournament(&self, tournament_id: Uuid) -> Result<(), AppError> {
        // Delete all rankings for this tournament
        second_place_ranking::Entity::delete_many()
            .filter(second_place_ranking::Column::TournamentId.eq(tournament_id))
            .exec(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }
}
