use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, QueryFilter, Set, TransactionTrait,
};
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::second_place_ranking::{
    Advancement, PlayerInfo, SecondPlaceRanking, SecondPlaceRankingWithEnrichment,
};
use crate::domain::repositories::second_place_ranking_repository::SecondPlaceRankingRepository;
use crate::error::AppError;
use crate::infrastructure::database::entities::{
    communities, groups, player_pairs, players, second_place_ranking,
};

pub struct SeaSecondPlaceRankingRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaSecondPlaceRankingRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn to_domain(model: second_place_ranking::Model) -> SecondPlaceRanking {
        SecondPlaceRanking {
            id: model.id,
            tournament_id: model.tournament_id,
            pair_id: model.pair_id,
            group_id: model.group_id,
            rank: model.rank,
            advancement: model
                .advancement
                .and_then(|value| Advancement::from_str(&value).ok()),
            updated_at: model.updated_at.to_utc(),
        }
    }

    async fn insert_ranking(
        connection: &impl ConnectionTrait,
        ranking: SecondPlaceRanking,
    ) -> Result<SecondPlaceRanking, AppError> {
        let result = second_place_ranking::ActiveModel {
            id: Set(ranking.id),
            tournament_id: Set(ranking.tournament_id),
            pair_id: Set(ranking.pair_id),
            group_id: Set(ranking.group_id),
            rank: Set(ranking.rank),
            advancement: Set(ranking.advancement.map(|value| value.as_str().to_string())),
            updated_at: Set(Utc::now().into()),
        }
        .insert(connection)
        .await
        .map_err(AppError::from_db_err)?;
        Ok(Self::to_domain(result))
    }
}

#[async_trait]
impl SecondPlaceRankingRepository for SeaSecondPlaceRankingRepository {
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
            advancement: m.advancement.and_then(|s| Advancement::from_str(&s).ok()),
            updated_at: m.updated_at.to_utc(),
        }))
    }

    async fn create_or_update(
        &self,
        ranking: SecondPlaceRanking,
    ) -> Result<SecondPlaceRanking, AppError> {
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

    async fn list_by_tournament_enriched(
        &self,
        tournament_id: Uuid,
        exclude_deleted_related: bool,
    ) -> Result<Vec<SecondPlaceRankingWithEnrichment>, AppError> {
        let rankings = second_place_ranking::Entity::find()
            .filter(second_place_ranking::Column::TournamentId.eq(tournament_id))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        if rankings.is_empty() {
            return Ok(vec![]);
        }

        // Batch-fetch groups
        let group_ids: Vec<Uuid> = rankings.iter().map(|r| r.group_id).collect();
        let mut groups_query = groups::Entity::find().filter(groups::Column::Id.is_in(group_ids));
        if exclude_deleted_related {
            groups_query = groups_query.filter(groups::Column::DeletedAt.is_null());
        }
        let groups_map: HashMap<Uuid, groups::Model> = groups_query
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|g| (g.id, g))
            .collect();

        // Batch-fetch player pairs
        let pair_ids: Vec<Uuid> = rankings.iter().map(|r| r.pair_id).collect();
        let mut pairs_query =
            player_pairs::Entity::find().filter(player_pairs::Column::Id.is_in(pair_ids));
        if exclude_deleted_related {
            pairs_query = pairs_query.filter(player_pairs::Column::DeletedAt.is_null());
        }
        let pairs_map: HashMap<Uuid, player_pairs::Model> = pairs_query
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|p| (p.id, p))
            .collect();

        // Batch-fetch players
        let player_ids: Vec<Uuid> = pairs_map
            .values()
            .flat_map(|p| vec![p.player1_id, p.player2_id])
            .collect();
        let mut players_query =
            players::Entity::find().filter(players::Column::Id.is_in(player_ids));
        if exclude_deleted_related {
            players_query = players_query.filter(players::Column::DeletedAt.is_null());
        }
        let players_map: HashMap<Uuid, players::Model> = players_query
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|p| (p.id, p))
            .collect();

        // Batch-fetch communities
        let community_ids: Vec<Uuid> = players_map
            .values()
            .map(|p| p.community_id)
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        let mut communities_query =
            communities::Entity::find().filter(communities::Column::Id.is_in(community_ids));
        if exclude_deleted_related {
            communities_query = communities_query.filter(communities::Column::DeletedAt.is_null());
        }
        let communities_map: HashMap<Uuid, communities::Model> = communities_query
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|c| (c.id, c))
            .collect();

        let mut result = Vec::with_capacity(rankings.len());
        for r in rankings {
            let group = match groups_map.get(&r.group_id) {
                Some(g) => g,
                None => continue,
            };
            let pair = match pairs_map.get(&r.pair_id) {
                Some(p) => p,
                None => continue,
            };
            let p1 = match players_map.get(&pair.player1_id) {
                Some(p) => p,
                None => continue,
            };
            let p2 = match players_map.get(&pair.player2_id) {
                Some(p) => p,
                None => continue,
            };
            let c1 = match communities_map.get(&p1.community_id) {
                Some(c) => c,
                None => continue,
            };
            let c2 = match communities_map.get(&p2.community_id) {
                Some(c) => c,
                None => continue,
            };

            result.push(SecondPlaceRankingWithEnrichment {
                id: r.id,
                tournament_id: r.tournament_id,
                pair_id: r.pair_id,
                group_id: r.group_id,
                group_name: group.name.clone(),
                rank: r.rank,
                advancement: r.advancement.and_then(|s| Advancement::from_str(&s).ok()),
                player1: PlayerInfo {
                    id: p1.id,
                    name: p1.name.clone(),
                    community: c1.name.clone(),
                },
                player2: PlayerInfo {
                    id: p2.id,
                    name: p2.name.clone(),
                    community: c2.name.clone(),
                },
                updated_at: r.updated_at.to_utc(),
            });
        }

        Ok(result)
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

    async fn replace_tournament(
        &self,
        tournament_id: Uuid,
        rankings: Vec<SecondPlaceRanking>,
    ) -> Result<Vec<SecondPlaceRanking>, AppError> {
        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;
        second_place_ranking::Entity::delete_many()
            .filter(second_place_ranking::Column::TournamentId.eq(tournament_id))
            .exec(&txn)
            .await
            .map_err(AppError::from_db_err)?;

        let mut created = Vec::with_capacity(rankings.len());
        for ranking in rankings {
            if ranking.tournament_id != tournament_id {
                return Err(AppError::BadRequest(
                    "Ranking does not belong to this tournament".to_string(),
                ));
            }
            created.push(Self::insert_ranking(&txn, ranking).await?);
        }

        txn.commit().await.map_err(AppError::from_db_err)?;
        Ok(created)
    }
}
