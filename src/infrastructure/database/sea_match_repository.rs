use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, IntoActiveModel, Order,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, QueryTrait, Set,
};
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::match_model::{
    Match, MatchStatus, MatchWithDetails, NextMatchSlot, PairDetails,
};
use crate::domain::repositories::match_repository::{
    CompleteMatchParams, CreateMatchParams, MatchListParams, MatchRepository, SeedMatchParams,
    UpdateMatchParams, WalkoverMatchParams,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::{
    communities, phase, player_pairs, players, r#match as match_entity, round,
};
use crate::infrastructure::database::tournament_access::check_tournament_access;

pub struct SeaMatchRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaMatchRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl MatchRepository for SeaMatchRepository {
    async fn list_with_details(
        &self,
        params: MatchListParams,
    ) -> Result<Vec<MatchWithDetails>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);
        let offset = (page - 1) * page_size;

        let mut query = match_entity::Entity::find();

        // Filter by tournament_id
        query = query.filter(match_entity::Column::TournamentId.eq(params.tournament_id));

        // Apply filters
        if let Some(phase_id) = params.phase_id {
            query = query.filter(
                match_entity::Column::RoundId.in_subquery(
                    round::Entity::find()
                        .filter(round::Column::PhaseId.eq(phase_id))
                        .select_only()
                        .column(round::Column::Id)
                        .into_query(),
                ),
            );
        }

        if let Some(round_id) = params.round_id {
            query = query.filter(match_entity::Column::RoundId.eq(round_id));
        }

        if let Some(status) = params.status {
            query = query.filter(match_entity::Column::Status.eq(status.as_str()));
        }

        if let Some(court_id) = params.court_id {
            query = query.filter(match_entity::Column::CourtId.eq(court_id));
        }

        if let Some(pair_id) = params.pair_id {
            query = query.filter(
                match_entity::Column::PairAId
                    .eq(pair_id)
                    .or(match_entity::Column::PairBId.eq(pair_id)),
            );
        }

        if let Some(player_id) = params.player_id {
            query = query.filter(
                match_entity::Column::PlayerAId
                    .eq(player_id)
                    .or(match_entity::Column::PlayerA2Id.eq(player_id))
                    .or(match_entity::Column::PlayerBId.eq(player_id))
                    .or(match_entity::Column::PlayerB2Id.eq(player_id)),
            );
        }

        if let Some(community_id) = params.community_id {
            query = query.filter(
                match_entity::Column::CommunityAId
                    .eq(community_id)
                    .or(match_entity::Column::CommunityBId.eq(community_id)),
            );
        }

        if let Some(date) = params.date {
            let start_of_day = date.and_hms_opt(0, 0, 0).unwrap();
            let end_of_day = date.and_hms_opt(23, 59, 59).unwrap();
            query = query.filter(
                match_entity::Column::ScheduledAt
                    .gte(start_of_day)
                    .and(match_entity::Column::ScheduledAt.lte(end_of_day)),
            );
        }

        // Apply pagination
        let match_entities = query
            .order_by(match_entity::Column::ScheduledAt, Order::Asc)
            .order_by(match_entity::Column::CreatedAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(offset)
            .await
            .map_err(AppError::from_db_err)?;

        if match_entities.is_empty() {
            return Ok(Vec::new());
        }

        // Collect all IDs for batch fetching
        let round_ids: Vec<Uuid> = match_entities.iter().map(|m| m.round_id).collect();
        let court_ids: Vec<Uuid> = match_entities.iter().filter_map(|m| m.court_id).collect();
        let pair_ids: Vec<Uuid> = match_entities
            .iter()
            .filter_map(|m| m.pair_a_id)
            .chain(match_entities.iter().filter_map(|m| m.pair_b_id))
            .collect();

        // Batch fetch rounds
        let rounds: Vec<_> = round::Entity::find()
            .filter(round::Column::Id.is_in(round_ids.clone()))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        let round_map: std::collections::HashMap<Uuid, String> =
            rounds.into_iter().map(|r| (r.id, r.name)).collect();

        // Batch fetch courts
        let court_map: std::collections::HashMap<Uuid, String> = if !court_ids.is_empty() {
            use crate::infrastructure::database::entities::courts;
            let courts: Vec<_> = courts::Entity::find()
                .filter(courts::Column::Id.is_in(court_ids.clone()))
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;
            courts.into_iter().map(|c| (c.id, c.name)).collect()
        } else {
            std::collections::HashMap::new()
        };

        // Batch fetch pairs
        let pairs: Vec<_> = player_pairs::Entity::find()
            .filter(player_pairs::Column::Id.is_in(pair_ids.clone()))
            .filter(player_pairs::Column::DeletedAt.is_null())
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        let player_ids: Vec<Uuid> = pairs
            .iter()
            .map(|p| p.player1_id)
            .chain(pairs.iter().map(|p| p.player2_id))
            .collect();

        let pair_map: std::collections::HashMap<Uuid, (Uuid, Uuid)> = pairs
            .into_iter()
            .map(|p| (p.id, (p.player1_id, p.player2_id)))
            .collect();

        // Batch fetch players
        let players: Vec<_> = players::Entity::find()
            .filter(players::Column::Id.is_in(player_ids.clone()))
            .filter(players::Column::DeletedAt.is_null())
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        let community_ids: Vec<Uuid> = players.iter().map(|p| p.community_id).collect();

        let player_map: std::collections::HashMap<Uuid, (String, Uuid)> = players
            .into_iter()
            .map(|p| (p.id, (p.name, p.community_id)))
            .collect();

        // Batch fetch communities
        let communities: Vec<_> = communities::Entity::find()
            .filter(communities::Column::Id.is_in(community_ids.clone()))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        let community_map: std::collections::HashMap<Uuid, String> =
            communities.into_iter().map(|c| (c.id, c.name)).collect();

        // Batch fetch group memberships
        use crate::infrastructure::database::entities::{group_members, groups};
        let group_memberships: Vec<_> = group_members::Entity::find()
            .filter(group_members::Column::PairId.is_in(pair_ids.clone()))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        let group_ids: Vec<Uuid> = group_memberships.iter().map(|gm| gm.group_id).collect();

        let group_membership_map: std::collections::HashMap<Uuid, Uuid> = group_memberships
            .into_iter()
            .map(|gm| (gm.pair_id, gm.group_id))
            .collect();

        // Batch fetch groups
        let group_map: std::collections::HashMap<Uuid, String> = if !group_ids.is_empty() {
            let groups: Vec<_> = groups::Entity::find()
                .filter(groups::Column::Id.is_in(group_ids.clone()))
                .filter(groups::Column::DeletedAt.is_null())
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;
            groups.into_iter().map(|g| (g.id, g.name)).collect()
        } else {
            std::collections::HashMap::new()
        };

        // Helper function to build pair details from batch-fetched data
        let build_pair_details = |pair_id: Uuid| -> Option<PairDetails> {
            if let Some((player1_id, player2_id)) = pair_map.get(&pair_id) {
                if let (
                    Some((player1_name, player1_community_id)),
                    Some((player2_name, player2_community_id)),
                ) = (player_map.get(player1_id), player_map.get(player2_id))
                {
                    if let (Some(player1_community_name), Some(player2_community_name)) = (
                        community_map.get(player1_community_id),
                        community_map.get(player2_community_id),
                    ) {
                        let (group_id, group_name) =
                            if let Some(gid) = group_membership_map.get(&pair_id) {
                                if let Some(name) = group_map.get(gid) {
                                    (Some(*gid), Some(name.clone()))
                                } else {
                                    (None, None)
                                }
                            } else {
                                (None, None)
                            };

                        return Some(PairDetails {
                            player1_id: *player1_id,
                            player1_name: player1_name.clone(),
                            player1_community_id: *player1_community_id,
                            player1_community_name: player1_community_name.clone(),
                            player2_id: *player2_id,
                            player2_name: player2_name.clone(),
                            player2_community_id: *player2_community_id,
                            player2_community_name: player2_community_name.clone(),
                            group_id,
                            group_name,
                        });
                    }
                }
            }
            None
        };

        let mut results = Vec::new();
        for match_entity in match_entities {
            let round_name = round_map
                .get(&match_entity.round_id)
                .cloned()
                .unwrap_or_else(|| "Unknown".to_string());

            let court_name = match_entity
                .court_id
                .and_then(|cid| court_map.get(&cid).cloned());

            let pair_a_details = match_entity
                .pair_a_id
                .and_then(|pair_id| build_pair_details(pair_id));
            let pair_b_details = match_entity
                .pair_b_id
                .and_then(|pair_id| build_pair_details(pair_id));

            results.push(MatchWithDetails {
                id: match_entity.id,
                tournament_id: match_entity.tournament_id,
                round_id: match_entity.round_id,
                round_name,
                pair_a_id: match_entity.pair_a_id,
                pair_b_id: match_entity.pair_b_id,
                pair_a_details,
                pair_b_details,
                winner_id: match_entity.winner_id,
                loser_id: match_entity.loser_id,
                winner_score: match_entity.winner_score,
                loser_score: match_entity.loser_score,
                next_match_id: match_entity.next_match_id,
                next_match_slot: match_entity
                    .next_match_slot
                    .and_then(|s| NextMatchSlot::from_str(&s).ok()),
                court_id: match_entity.court_id,
                court_name,
                points_to_win: match_entity.points_to_win,
                shuttles_used: match_entity.shuttles_used,
                scheduled_at: match_entity.scheduled_at.map(|dt| dt.to_utc()),
                started_at: match_entity.started_at.map(|dt| dt.to_utc()),
                completed_at: match_entity.completed_at.map(|dt| dt.to_utc()),
                status: MatchStatus::from_str(&match_entity.status).unwrap_or(MatchStatus::Pending),
                walkover_reason: match_entity.walkover_reason,
                created_at: match_entity.created_at.to_utc(),
                updated_at: match_entity.updated_at.to_utc(),
            });
        }

        Ok(results)
    }

    async fn count(&self, params: MatchListParams) -> Result<u64, AppError> {
        let mut query = match_entity::Entity::find();

        // Filter by tournament_id
        query = query.filter(match_entity::Column::TournamentId.eq(params.tournament_id));

        // Apply same filters as list
        if let Some(phase_id) = params.phase_id {
            query = query.filter(
                match_entity::Column::RoundId.in_subquery(
                    round::Entity::find()
                        .filter(round::Column::PhaseId.eq(phase_id))
                        .select_only()
                        .column(round::Column::Id)
                        .into_query(),
                ),
            );
        }

        if let Some(round_id) = params.round_id {
            query = query.filter(match_entity::Column::RoundId.eq(round_id));
        }

        if let Some(status) = params.status {
            query = query.filter(match_entity::Column::Status.eq(status.as_str()));
        }

        if let Some(court_id) = params.court_id {
            query = query.filter(match_entity::Column::CourtId.eq(court_id));
        }

        if let Some(pair_id) = params.pair_id {
            query = query.filter(
                match_entity::Column::PairAId
                    .eq(pair_id)
                    .or(match_entity::Column::PairBId.eq(pair_id)),
            );
        }

        if let Some(player_id) = params.player_id {
            query = query.filter(
                match_entity::Column::PlayerAId
                    .eq(player_id)
                    .or(match_entity::Column::PlayerA2Id.eq(player_id))
                    .or(match_entity::Column::PlayerBId.eq(player_id))
                    .or(match_entity::Column::PlayerB2Id.eq(player_id)),
            );
        }

        if let Some(community_id) = params.community_id {
            query = query.filter(
                match_entity::Column::CommunityAId
                    .eq(community_id)
                    .or(match_entity::Column::CommunityBId.eq(community_id)),
            );
        }

        if let Some(date) = params.date {
            let start_of_day = date.and_hms_opt(0, 0, 0).unwrap();
            let end_of_day = date.and_hms_opt(23, 59, 59).unwrap();
            query = query.filter(
                match_entity::Column::ScheduledAt
                    .gte(start_of_day)
                    .and(match_entity::Column::ScheduledAt.lte(end_of_day)),
            );
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Match, AppError> {
        let result = match_entity::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::MatchNotFound(id))?;

        Ok(Match {
            id: result.id,
            tournament_id: result.tournament_id,
            round_id: result.round_id,
            pair_a_id: result.pair_a_id,
            pair_b_id: result.pair_b_id,
            winner_id: result.winner_id,
            loser_id: result.loser_id,
            winner_score: result.winner_score,
            loser_score: result.loser_score,
            next_match_id: result.next_match_id,
            next_match_slot: result
                .next_match_slot
                .and_then(|s| NextMatchSlot::from_str(&s).ok()),
            court_id: result.court_id,
            points_to_win: result.points_to_win,
            shuttles_used: result.shuttles_used,
            scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
            started_at: result.started_at.map(|dt| dt.to_utc()),
            completed_at: result.completed_at.map(|dt| dt.to_utc()),
            status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
            walkover_reason: result.walkover_reason,
            player_a_id: result.player_a_id,
            player_a2_id: result.player_a2_id,
            player_b_id: result.player_b_id,
            player_b2_id: result.player_b2_id,
            community_a_id: result.community_a_id,
            community_b_id: result.community_b_id,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn find_by_id_with_details(&self, id: Uuid) -> Result<MatchWithDetails, AppError> {
        let match_entity = match_entity::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::MatchNotFound(id))?;

        // Collect all IDs for batch fetching
        let round_ids = vec![match_entity.round_id];
        let court_ids = match_entity.court_id.into_iter().collect::<Vec<_>>();
        let pair_ids: Vec<Uuid> = match_entity
            .pair_a_id
            .into_iter()
            .chain(match_entity.pair_b_id)
            .collect();

        // Batch fetch rounds
        let rounds: Vec<_> = round::Entity::find()
            .filter(round::Column::Id.is_in(round_ids.clone()))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        let round_map: std::collections::HashMap<Uuid, String> =
            rounds.into_iter().map(|r| (r.id, r.name)).collect();

        // Batch fetch courts
        let court_map: std::collections::HashMap<Uuid, String> = if !court_ids.is_empty() {
            use crate::infrastructure::database::entities::courts;
            let courts: Vec<_> = courts::Entity::find()
                .filter(courts::Column::Id.is_in(court_ids.clone()))
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;
            courts.into_iter().map(|c| (c.id, c.name)).collect()
        } else {
            std::collections::HashMap::new()
        };

        // Batch fetch pairs
        let pairs: Vec<_> = player_pairs::Entity::find()
            .filter(player_pairs::Column::Id.is_in(pair_ids.clone()))
            .filter(player_pairs::Column::DeletedAt.is_null())
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        let player_ids: Vec<Uuid> = pairs
            .iter()
            .map(|p| p.player1_id)
            .chain(pairs.iter().map(|p| p.player2_id))
            .collect();

        let pair_map: std::collections::HashMap<Uuid, (Uuid, Uuid)> = pairs
            .into_iter()
            .map(|p| (p.id, (p.player1_id, p.player2_id)))
            .collect();

        // Batch fetch players
        let players: Vec<_> = players::Entity::find()
            .filter(players::Column::Id.is_in(player_ids.clone()))
            .filter(players::Column::DeletedAt.is_null())
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        let community_ids: Vec<Uuid> = players.iter().map(|p| p.community_id).collect();

        let player_map: std::collections::HashMap<Uuid, (String, Uuid)> = players
            .into_iter()
            .map(|p| (p.id, (p.name, p.community_id)))
            .collect();

        // Batch fetch communities
        let communities: Vec<_> = communities::Entity::find()
            .filter(communities::Column::Id.is_in(community_ids.clone()))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        let community_map: std::collections::HashMap<Uuid, String> =
            communities.into_iter().map(|c| (c.id, c.name)).collect();

        // Batch fetch group memberships
        use crate::infrastructure::database::entities::{group_members, groups};
        let group_memberships: Vec<_> = group_members::Entity::find()
            .filter(group_members::Column::PairId.is_in(pair_ids.clone()))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        let group_ids: Vec<Uuid> = group_memberships.iter().map(|gm| gm.group_id).collect();

        let group_membership_map: std::collections::HashMap<Uuid, Uuid> = group_memberships
            .into_iter()
            .map(|gm| (gm.pair_id, gm.group_id))
            .collect();

        // Batch fetch groups
        let group_map: std::collections::HashMap<Uuid, String> = if !group_ids.is_empty() {
            let groups: Vec<_> = groups::Entity::find()
                .filter(groups::Column::Id.is_in(group_ids.clone()))
                .filter(groups::Column::DeletedAt.is_null())
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;
            groups.into_iter().map(|g| (g.id, g.name)).collect()
        } else {
            std::collections::HashMap::new()
        };

        // Helper function to build pair details from batch-fetched data
        let build_pair_details = |pair_id: Uuid| -> Option<PairDetails> {
            if let Some((player1_id, player2_id)) = pair_map.get(&pair_id) {
                if let (
                    Some((player1_name, player1_community_id)),
                    Some((player2_name, player2_community_id)),
                ) = (player_map.get(player1_id), player_map.get(player2_id))
                {
                    if let (Some(player1_community_name), Some(player2_community_name)) = (
                        community_map.get(player1_community_id),
                        community_map.get(player2_community_id),
                    ) {
                        let (group_id, group_name) =
                            if let Some(gid) = group_membership_map.get(&pair_id) {
                                if let Some(name) = group_map.get(gid) {
                                    (Some(*gid), Some(name.clone()))
                                } else {
                                    (None, None)
                                }
                            } else {
                                (None, None)
                            };

                        return Some(PairDetails {
                            player1_id: *player1_id,
                            player1_name: player1_name.clone(),
                            player1_community_id: *player1_community_id,
                            player1_community_name: player1_community_name.clone(),
                            player2_id: *player2_id,
                            player2_name: player2_name.clone(),
                            player2_community_id: *player2_community_id,
                            player2_community_name: player2_community_name.clone(),
                            group_id,
                            group_name,
                        });
                    }
                }
            }
            None
        };

        let round_name = round_map
            .get(&match_entity.round_id)
            .cloned()
            .unwrap_or_else(|| "Unknown".to_string());

        let court_name = match_entity
            .court_id
            .and_then(|cid| court_map.get(&cid).cloned());

        let pair_a_details = match_entity
            .pair_a_id
            .and_then(|pair_id| build_pair_details(pair_id));
        let pair_b_details = match_entity
            .pair_b_id
            .and_then(|pair_id| build_pair_details(pair_id));

        Ok(MatchWithDetails {
            id: match_entity.id,
            tournament_id: match_entity.tournament_id,
            round_id: match_entity.round_id,
            round_name,
            pair_a_id: match_entity.pair_a_id,
            pair_b_id: match_entity.pair_b_id,
            pair_a_details,
            pair_b_details,
            winner_id: match_entity.winner_id,
            loser_id: match_entity.loser_id,
            winner_score: match_entity.winner_score,
            loser_score: match_entity.loser_score,
            next_match_id: match_entity.next_match_id,
            next_match_slot: match_entity
                .next_match_slot
                .and_then(|s| NextMatchSlot::from_str(&s).ok()),
            court_id: match_entity.court_id,
            court_name,
            points_to_win: match_entity.points_to_win,
            shuttles_used: match_entity.shuttles_used,
            scheduled_at: match_entity.scheduled_at.map(|dt| dt.to_utc()),
            started_at: match_entity.started_at.map(|dt| dt.to_utc()),
            completed_at: match_entity.completed_at.map(|dt| dt.to_utc()),
            status: MatchStatus::from_str(&match_entity.status).unwrap_or(MatchStatus::Pending),
            walkover_reason: match_entity.walkover_reason,
            created_at: match_entity.created_at.to_utc(),
            updated_at: match_entity.updated_at.to_utc(),
        })
    }

    async fn create(
        &self,
        tournament_id: Uuid,
        params: CreateMatchParams,
    ) -> Result<Match, AppError> {
        let new_match = match_entity::ActiveModel {
            id: Set(Uuid::new_v4()),
            tournament_id: Set(tournament_id),
            round_id: Set(params.round_id),
            pair_a_id: Set(params.pair_a_id),
            pair_b_id: Set(params.pair_b_id),
            winner_id: Set(None),
            loser_id: Set(None),
            winner_score: Set(None),
            loser_score: Set(None),
            next_match_id: Set(params.next_match_id),
            next_match_slot: Set(params.next_match_slot.map(|s| s.as_str().to_string())),
            court_id: Set(params.court_id),
            points_to_win: Set(params.points_to_win),
            shuttles_used: Set(params.shuttles_used),
            scheduled_at: Set(params.scheduled_at.map(|dt| dt.into())),
            started_at: Set(None),
            completed_at: Set(None),
            status: Set("pending".to_string()),
            walkover_reason: Set(None),
            player_a_id: Set(None),
            player_a2_id: Set(None),
            player_b_id: Set(None),
            player_b2_id: Set(None),
            community_a_id: Set(None),
            community_b_id: Set(None),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
        };

        let result = new_match
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Update denormalized fields if pairs are provided
        if params.pair_a_id.is_some() || params.pair_b_id.is_some() {
            self.update_denormalized_fields(result.id).await?;
            // Re-fetch the match to get the updated denormalized fields
            let _result = match_entity::Entity::find_by_id(result.id)
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .ok_or(AppError::MatchNotFound(result.id))?;
        }

        Ok(Match {
            id: result.id,
            tournament_id: result.tournament_id,
            round_id: result.round_id,
            pair_a_id: result.pair_a_id,
            pair_b_id: result.pair_b_id,
            winner_id: result.winner_id,
            loser_id: result.loser_id,
            winner_score: result.winner_score,
            loser_score: result.loser_score,
            next_match_id: result.next_match_id,
            next_match_slot: result
                .next_match_slot
                .and_then(|s| NextMatchSlot::from_str(&s).ok()),
            court_id: result.court_id,
            points_to_win: result.points_to_win,
            shuttles_used: result.shuttles_used,
            scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
            started_at: result.started_at.map(|dt| dt.to_utc()),
            completed_at: result.completed_at.map(|dt| dt.to_utc()),
            status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
            walkover_reason: result.walkover_reason,
            player_a_id: result.player_a_id,
            player_a2_id: result.player_a2_id,
            player_b_id: result.player_b_id,
            player_b2_id: result.player_b2_id,
            community_a_id: result.community_a_id,
            community_b_id: result.community_b_id,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn update(&self, id: Uuid, params: UpdateMatchParams) -> Result<Match, AppError> {
        let match_entity = match_entity::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::MatchNotFound(id))?;

        let mut match_active: match_entity::ActiveModel = match_entity.into_active_model();

        if let Some(court_id) = params.court_id {
            match_active.court_id = Set(Some(court_id));
        }
        if let Some(scheduled_at) = params.scheduled_at {
            match_active.scheduled_at = Set(Some(scheduled_at.into()));
        }
        if let Some(points_to_win) = params.points_to_win {
            match_active.points_to_win = Set(Some(points_to_win));
        }
        if let Some(shuttles_used) = params.shuttles_used {
            match_active.shuttles_used = Set(Some(shuttles_used));
        }
        match_active.updated_at = Set(Utc::now().into());

        let result = match_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Match {
            id: result.id,
            tournament_id: result.tournament_id,
            round_id: result.round_id,
            pair_a_id: result.pair_a_id,
            pair_b_id: result.pair_b_id,
            winner_id: result.winner_id,
            loser_id: result.loser_id,
            winner_score: result.winner_score,
            loser_score: result.loser_score,
            next_match_id: result.next_match_id,
            next_match_slot: result
                .next_match_slot
                .and_then(|s| NextMatchSlot::from_str(&s).ok()),
            court_id: result.court_id,
            points_to_win: result.points_to_win,
            shuttles_used: result.shuttles_used,
            scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
            started_at: result.started_at.map(|dt| dt.to_utc()),
            completed_at: result.completed_at.map(|dt| dt.to_utc()),
            status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
            walkover_reason: result.walkover_reason,
            player_a_id: result.player_a_id,
            player_a2_id: result.player_a2_id,
            player_b_id: result.player_b_id,
            player_b2_id: result.player_b2_id,
            community_a_id: result.community_a_id,
            community_b_id: result.community_b_id,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn seed(&self, id: Uuid, params: SeedMatchParams) -> Result<Match, AppError> {
        let match_entity = match_entity::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::MatchNotFound(id))?;

        let mut match_active: match_entity::ActiveModel = match_entity.into_active_model();

        if let Some(pair_a_id) = params.pair_a_id {
            match_active.pair_a_id = Set(Some(pair_a_id));
        }
        if let Some(pair_b_id) = params.pair_b_id {
            match_active.pair_b_id = Set(Some(pair_b_id));
        }
        match_active.updated_at = Set(Utc::now().into());

        let result = match_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Update denormalized fields
        self.update_denormalized_fields(id).await?;

        // Check if both slots are now filled, transition to pending
        if result.pair_a_id.is_some() && result.pair_b_id.is_some() {
            let mut match_active: match_entity::ActiveModel = result.into_active_model();
            match_active.status = Set("pending".to_string());
            let result = match_active
                .update(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            return Ok(Match {
                id: result.id,
                tournament_id: result.tournament_id,
                round_id: result.round_id,
                pair_a_id: result.pair_a_id,
                pair_b_id: result.pair_b_id,
                winner_id: result.winner_id,
                loser_id: result.loser_id,
                winner_score: result.winner_score,
                loser_score: result.loser_score,
                next_match_id: result.next_match_id,
                next_match_slot: result
                    .next_match_slot
                    .and_then(|s| NextMatchSlot::from_str(&s).ok()),
                court_id: result.court_id,
                points_to_win: result.points_to_win,
                shuttles_used: result.shuttles_used,
                scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
                started_at: result.started_at.map(|dt| dt.to_utc()),
                completed_at: result.completed_at.map(|dt| dt.to_utc()),
                status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
                walkover_reason: result.walkover_reason,
                player_a_id: result.player_a_id,
                player_a2_id: result.player_a2_id,
                player_b_id: result.player_b_id,
                player_b2_id: result.player_b2_id,
                community_a_id: result.community_a_id,
                community_b_id: result.community_b_id,
                created_at: result.created_at.to_utc(),
                updated_at: result.updated_at.to_utc(),
            });
        }

        Ok(Match {
            id: result.id,
            tournament_id: result.tournament_id,
            round_id: result.round_id,
            pair_a_id: result.pair_a_id,
            pair_b_id: result.pair_b_id,
            winner_id: result.winner_id,
            loser_id: result.loser_id,
            winner_score: result.winner_score,
            loser_score: result.loser_score,
            next_match_id: result.next_match_id,
            next_match_slot: result
                .next_match_slot
                .and_then(|s| NextMatchSlot::from_str(&s).ok()),
            court_id: result.court_id,
            points_to_win: result.points_to_win,
            shuttles_used: result.shuttles_used,
            scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
            started_at: result.started_at.map(|dt| dt.to_utc()),
            completed_at: result.completed_at.map(|dt| dt.to_utc()),
            status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
            walkover_reason: result.walkover_reason,
            player_a_id: result.player_a_id,
            player_a2_id: result.player_a2_id,
            player_b_id: result.player_b_id,
            player_b2_id: result.player_b2_id,
            community_a_id: result.community_a_id,
            community_b_id: result.community_b_id,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn start(&self, id: Uuid) -> Result<Match, AppError> {
        let match_entity = match_entity::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::MatchNotFound(id))?;

        let mut match_active: match_entity::ActiveModel = match_entity.into_active_model();
        match_active.status = Set("ongoing".to_string());
        match_active.started_at = Set(Some(Utc::now().into()));
        match_active.updated_at = Set(Utc::now().into());

        let result = match_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(Match {
            id: result.id,
            tournament_id: result.tournament_id,
            round_id: result.round_id,
            pair_a_id: result.pair_a_id,
            pair_b_id: result.pair_b_id,
            winner_id: result.winner_id,
            loser_id: result.loser_id,
            winner_score: result.winner_score,
            loser_score: result.loser_score,
            next_match_id: result.next_match_id,
            next_match_slot: result
                .next_match_slot
                .and_then(|s| NextMatchSlot::from_str(&s).ok()),
            court_id: result.court_id,
            points_to_win: result.points_to_win,
            shuttles_used: result.shuttles_used,
            scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
            started_at: result.started_at.map(|dt| dt.to_utc()),
            completed_at: result.completed_at.map(|dt| dt.to_utc()),
            status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
            walkover_reason: result.walkover_reason,
            player_a_id: result.player_a_id,
            player_a2_id: result.player_a2_id,
            player_b_id: result.player_b_id,
            player_b2_id: result.player_b2_id,
            community_a_id: result.community_a_id,
            community_b_id: result.community_b_id,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn complete(&self, id: Uuid, params: CompleteMatchParams) -> Result<Match, AppError> {
        let match_entity = match_entity::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::MatchNotFound(id))?;

        // Validate that both pairs are set
        if match_entity.pair_a_id.is_none() || match_entity.pair_b_id.is_none() {
            return Err(AppError::BadRequest("Match not fully seeded".to_string()));
        }

        // Determine loser
        let loser_id = if match_entity.pair_a_id == Some(params.winner_id) {
            match_entity.pair_b_id
        } else if match_entity.pair_b_id == Some(params.winner_id) {
            match_entity.pair_a_id
        } else {
            return Err(AppError::BadRequest(
                "Winner must be one of the pairs in this match".to_string(),
            ));
        };

        let mut match_active: match_entity::ActiveModel = match_entity.into_active_model();
        match_active.winner_id = Set(Some(params.winner_id));
        match_active.loser_id = Set(loser_id);
        match_active.winner_score = Set(Some(params.winner_score));
        match_active.loser_score = Set(Some(params.loser_score));
        match_active.completed_at = Set(Some(Utc::now().into()));
        match_active.status = Set("completed".to_string());
        match_active.updated_at = Set(Utc::now().into());

        let result = match_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Advance winner to next match
        self.advance_winner(id, params.winner_id).await?;

        Ok(Match {
            id: result.id,
            tournament_id: result.tournament_id,
            round_id: result.round_id,
            pair_a_id: result.pair_a_id,
            pair_b_id: result.pair_b_id,
            winner_id: result.winner_id,
            loser_id: result.loser_id,
            winner_score: result.winner_score,
            loser_score: result.loser_score,
            next_match_id: result.next_match_id,
            next_match_slot: result
                .next_match_slot
                .and_then(|s| NextMatchSlot::from_str(&s).ok()),
            court_id: result.court_id,
            points_to_win: result.points_to_win,
            shuttles_used: result.shuttles_used,
            scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
            started_at: result.started_at.map(|dt| dt.to_utc()),
            completed_at: result.completed_at.map(|dt| dt.to_utc()),
            status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
            walkover_reason: result.walkover_reason,
            player_a_id: result.player_a_id,
            player_a2_id: result.player_a2_id,
            player_b_id: result.player_b_id,
            player_b2_id: result.player_b2_id,
            community_a_id: result.community_a_id,
            community_b_id: result.community_b_id,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn walkover(&self, id: Uuid, params: WalkoverMatchParams) -> Result<Match, AppError> {
        let match_entity = match_entity::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::MatchNotFound(id))?;

        // Validate that both pairs are set
        if match_entity.pair_a_id.is_none() || match_entity.pair_b_id.is_none() {
            return Err(AppError::BadRequest("Match not fully seeded".to_string()));
        }

        // Determine loser
        let loser_id = if match_entity.pair_a_id == Some(params.winner_id) {
            match_entity.pair_b_id
        } else if match_entity.pair_b_id == Some(params.winner_id) {
            match_entity.pair_a_id
        } else {
            return Err(AppError::BadRequest(
                "Winner must be one of the pairs in this match".to_string(),
            ));
        };

        let mut match_active: match_entity::ActiveModel = match_entity.into_active_model();
        match_active.winner_id = Set(Some(params.winner_id));
        match_active.loser_id = Set(loser_id);
        match_active.winner_score = Set(Some(params.winner_score));
        match_active.loser_score = Set(Some(params.loser_score));
        match_active.completed_at = Set(Some(Utc::now().into()));
        match_active.status = Set("walkover".to_string());
        match_active.walkover_reason = Set(Some(params.walkover_reason));
        match_active.updated_at = Set(Utc::now().into());

        let result = match_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Advance winner to next match
        self.advance_winner(id, params.winner_id).await?;

        Ok(Match {
            id: result.id,
            tournament_id: result.tournament_id,
            round_id: result.round_id,
            pair_a_id: result.pair_a_id,
            pair_b_id: result.pair_b_id,
            winner_id: result.winner_id,
            loser_id: result.loser_id,
            winner_score: result.winner_score,
            loser_score: result.loser_score,
            next_match_id: result.next_match_id,
            next_match_slot: result
                .next_match_slot
                .and_then(|s| NextMatchSlot::from_str(&s).ok()),
            court_id: result.court_id,
            points_to_win: result.points_to_win,
            shuttles_used: result.shuttles_used,
            scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
            started_at: result.started_at.map(|dt| dt.to_utc()),
            completed_at: result.completed_at.map(|dt| dt.to_utc()),
            status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
            walkover_reason: result.walkover_reason,
            player_a_id: result.player_a_id,
            player_a2_id: result.player_a2_id,
            player_b_id: result.player_b_id,
            player_b2_id: result.player_b2_id,
            community_a_id: result.community_a_id,
            community_b_id: result.community_b_id,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        })
    }

    async fn advance_winner(
        &self,
        match_id: Uuid,
        winner_id: Uuid,
    ) -> Result<Option<Match>, AppError> {
        let match_entity = match_entity::Entity::find_by_id(match_id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::MatchNotFound(match_id))?;

        // If no next match, this is the Final - write to prize_ranks instead
        let next_match_id = match match_entity.next_match_id {
            Some(id) => id,
            None => return Ok(None), // TODO: Write to prize_ranks
        };

        let next_match_slot = match_entity
            .next_match_slot
            .and_then(|s| NextMatchSlot::from_str(&s).ok())
            .ok_or_else(|| AppError::BadRequest("Invalid next_match_slot".to_string()))?;

        // Update the next match
        let next_match = match_entity::Entity::find_by_id(next_match_id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::MatchNotFound(next_match_id))?;

        let mut next_match_active: match_entity::ActiveModel = next_match.into_active_model();

        match next_match_slot {
            NextMatchSlot::PairA => next_match_active.pair_a_id = Set(Some(winner_id)),
            NextMatchSlot::PairB => next_match_active.pair_b_id = Set(Some(winner_id)),
        }

        next_match_active.updated_at = Set(Utc::now().into());

        let result = next_match_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Update denormalized fields for next match
        self.update_denormalized_fields(next_match_id).await?;

        // Check if both slots are now filled, transition to pending
        if result.pair_a_id.is_some() && result.pair_b_id.is_some() {
            let mut match_active: match_entity::ActiveModel = result.into_active_model();
            match_active.status = Set("pending".to_string());
            let result = match_active
                .update(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            return Ok(Some(Match {
                id: result.id,
                tournament_id: result.tournament_id,
                round_id: result.round_id,
                pair_a_id: result.pair_a_id,
                pair_b_id: result.pair_b_id,
                winner_id: result.winner_id,
                loser_id: result.loser_id,
                winner_score: result.winner_score,
                loser_score: result.loser_score,
                next_match_id: result.next_match_id,
                next_match_slot: result
                    .next_match_slot
                    .and_then(|s| NextMatchSlot::from_str(&s).ok()),
                court_id: result.court_id,
                points_to_win: result.points_to_win,
                shuttles_used: result.shuttles_used,
                scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
                started_at: result.started_at.map(|dt| dt.to_utc()),
                completed_at: result.completed_at.map(|dt| dt.to_utc()),
                status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
                walkover_reason: result.walkover_reason,
                player_a_id: result.player_a_id,
                player_a2_id: result.player_a2_id,
                player_b_id: result.player_b_id,
                player_b2_id: result.player_b2_id,
                community_a_id: result.community_a_id,
                community_b_id: result.community_b_id,
                created_at: result.created_at.to_utc(),
                updated_at: result.updated_at.to_utc(),
            }));
        }

        Ok(Some(Match {
            id: result.id,
            tournament_id: result.tournament_id,
            round_id: result.round_id,
            pair_a_id: result.pair_a_id,
            pair_b_id: result.pair_b_id,
            winner_id: result.winner_id,
            loser_id: result.loser_id,
            winner_score: result.winner_score,
            loser_score: result.loser_score,
            next_match_id: result.next_match_id,
            next_match_slot: result
                .next_match_slot
                .and_then(|s| NextMatchSlot::from_str(&s).ok()),
            court_id: result.court_id,
            points_to_win: result.points_to_win,
            shuttles_used: result.shuttles_used,
            scheduled_at: result.scheduled_at.map(|dt| dt.to_utc()),
            started_at: result.started_at.map(|dt| dt.to_utc()),
            completed_at: result.completed_at.map(|dt| dt.to_utc()),
            status: MatchStatus::from_str(&result.status).unwrap_or(MatchStatus::Pending),
            walkover_reason: result.walkover_reason,
            player_a_id: result.player_a_id,
            player_a2_id: result.player_a2_id,
            player_b_id: result.player_b_id,
            player_b2_id: result.player_b2_id,
            community_a_id: result.community_a_id,
            community_b_id: result.community_b_id,
            created_at: result.created_at.to_utc(),
            updated_at: result.updated_at.to_utc(),
        }))
    }

    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError> {
        check_tournament_access(self.db.as_ref(), user_id, tournament_id).await
    }

    async fn find_phase_by_round_id(&self, round_id: Uuid) -> Result<Uuid, AppError> {
        let round = round::Entity::find_by_id(round_id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::RoundNotFound(round_id))?;

        Ok(round.phase_id)
    }

    async fn find_phase_by_id(&self, phase_id: Uuid) -> Result<(Uuid, String, Uuid), AppError> {
        let phase = phase::Entity::find_by_id(phase_id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PhaseNotFound(phase_id))?;

        Ok((phase.id, phase.r#type, phase.tournament_id))
    }

    async fn find_phase_type_by_id(&self, phase_id: Uuid) -> Result<String, AppError> {
        let phase = phase::Entity::find_by_id(phase_id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PhaseNotFound(phase_id))?;

        Ok(phase.r#type)
    }

    async fn update_denormalized_fields(&self, match_id: Uuid) -> Result<(), AppError> {
        // Get the match to retrieve pair_a_id and pair_b_id
        let match_entity = match_entity::Entity::find_by_id(match_id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::MatchNotFound(match_id))?;

        let mut player_a_id = None;
        let mut player_a2_id = None;
        let mut player_b_id = None;
        let mut player_b2_id = None;
        let mut community_a_id = None;
        let mut community_b_id = None;

        // Process pair_a
        if let Some(pair_a_id) = match_entity.pair_a_id {
            if let Some(pair_a) = player_pairs::Entity::find_by_id(pair_a_id)
                .filter(player_pairs::Column::DeletedAt.is_null())
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
            {
                player_a_id = Some(pair_a.player1_id);
                player_a2_id = Some(pair_a.player2_id);

                // Get community_id for player1
                if let Some(player1) = players::Entity::find_by_id(pair_a.player1_id)
                    .filter(players::Column::DeletedAt.is_null())
                    .one(self.db.as_ref())
                    .await
                    .map_err(AppError::from_db_err)?
                {
                    community_a_id = Some(player1.community_id);
                }
            }
        }

        // Process pair_b
        if let Some(pair_b_id) = match_entity.pair_b_id {
            if let Some(pair_b) = player_pairs::Entity::find_by_id(pair_b_id)
                .filter(player_pairs::Column::DeletedAt.is_null())
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
            {
                player_b_id = Some(pair_b.player1_id);
                player_b2_id = Some(pair_b.player2_id);

                // Get community_id for player1
                if let Some(player1) = players::Entity::find_by_id(pair_b.player1_id)
                    .filter(players::Column::DeletedAt.is_null())
                    .one(self.db.as_ref())
                    .await
                    .map_err(AppError::from_db_err)?
                {
                    community_b_id = Some(player1.community_id);
                }
            }
        }

        // Update the match with denormalized fields
        let mut match_active: match_entity::ActiveModel = match_entity.into_active_model();
        match_active.player_a_id = Set(player_a_id);
        match_active.player_a2_id = Set(player_a2_id);
        match_active.player_b_id = Set(player_b_id);
        match_active.player_b2_id = Set(player_b2_id);
        match_active.community_a_id = Set(community_a_id);
        match_active.community_b_id = Set(community_b_id);
        match_active.updated_at = Set(Utc::now().into());

        match_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn generate_bracket(
        &self,
        phase_id: Uuid,
        rounds: Vec<(String, i16, i16)>, // (name, sequence, match_count)
        points_to_win: i16,
        second_place_slots: i16,
    ) -> Result<Vec<(Uuid, String, i16, Vec<(Uuid, Option<Uuid>, Option<String>)>)>, AppError> {
        use sea_orm::TransactionTrait;

        let txn = self.db.begin().await.map_err(AppError::from_db_err)?;

        // Sort rounds by sequence to ensure proper order (Final first, then backwards)
        let mut sorted_rounds = rounds.clone();
        sorted_rounds.sort_by(|a, b| b.1.cmp(&a.1)); // Sort by sequence descending

        // Create rounds and matches in a transaction
        let mut created_rounds = Vec::new();
        let _match_map: std::collections::HashMap<Uuid, (Uuid, Option<String>)> =
            std::collections::HashMap::new(); // match_id -> (next_match_id, next_match_slot)

        // First pass: create all rounds
        for (name, sequence, _match_count) in &sorted_rounds {
            let round = round::ActiveModel {
                id: Set(Uuid::new_v4()),
                phase_id: Set(phase_id),
                name: Set(name.clone()),
                sequence: Set(*sequence),
                created_at: Set(chrono::Utc::now().into()),
                updated_at: Set(chrono::Utc::now().into()),
                deleted_at: Set(None),
            };

            let round = round.insert(&txn).await.map_err(AppError::from_db_err)?;
            created_rounds.push((round.id, name.clone(), *sequence));
        }

        // Get the tournament_id from the phase BEFORE creating matches
        let phase_entity = phase::Entity::find_by_id(phase_id)
            .one(&txn)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PhaseNotFound(phase_id))?;

        let tournament_id = phase_entity.tournament_id;

        // Second pass: create matches and wire them up
        let mut result = Vec::new();
        let mut next_match_for_round: std::collections::HashMap<i16, Option<(Uuid, String)>> =
            std::collections::HashMap::new();

        // Build mapping of which round advances to which
        for i in 0..sorted_rounds.len() {
            let current_sequence = sorted_rounds[i].1;
            if i > 0 {
                // Current round advances to previous round (since we're sorted descending)
                let next_round_id = created_rounds[i - 1].0;
                next_match_for_round.insert(
                    current_sequence,
                    Some((next_round_id, "pair_a".to_string())),
                );
            } else {
                // Final has no next match
                next_match_for_round.insert(current_sequence, None);
            }
        }

        // Create matches for each round
        for (round_idx, (round_id, round_name, round_sequence)) in created_rounds.iter().enumerate()
        {
            let round_data = &sorted_rounds[round_idx];
            let match_count = round_data.2;
            let mut round_matches = Vec::new();

            for match_idx in 0..match_count {
                // Create matches without next_match_id first (to avoid FK constraint)
                // We'll wire them up in a second pass
                let next_match_slot = if round_idx < sorted_rounds.len() - 1 {
                    if match_idx % 2 == 0 {
                        Some("pair_a".to_string())
                    } else {
                        Some("pair_b".to_string())
                    }
                } else {
                    None
                };

                let match_active = match_entity::ActiveModel {
                    id: Set(Uuid::new_v4()),
                    tournament_id: Set(tournament_id), // Use correct tournament_id from phase
                    round_id: Set(*round_id),
                    pair_a_id: Set(None),
                    pair_b_id: Set(None),
                    winner_id: Set(None),
                    loser_id: Set(None),
                    winner_score: Set(None),
                    loser_score: Set(None),
                    next_match_id: Set(None), // Will be set in second pass
                    next_match_slot: Set(next_match_slot.clone()),
                    court_id: Set(None),
                    points_to_win: Set(Some(points_to_win)),
                    shuttles_used: Set(None),
                    scheduled_at: Set(None),
                    started_at: Set(None),
                    completed_at: Set(None),
                    status: Set("pending".to_string()),
                    walkover_reason: Set(None),
                    player_a_id: Set(None),
                    player_a2_id: Set(None),
                    player_b_id: Set(None),
                    player_b2_id: Set(None),
                    community_a_id: Set(None),
                    community_b_id: Set(None),
                    created_at: Set(chrono::Utc::now().into()),
                    updated_at: Set(chrono::Utc::now().into()),
                };

                let created_match = match_active
                    .insert(&txn)
                    .await
                    .map_err(AppError::from_db_err)?;
                round_matches.push((
                    created_match.id,
                    None, // next_match_id - will be set later
                    next_match_slot,
                ));
            }

            result.push((
                *round_id,
                round_name.clone(),
                *round_sequence,
                round_matches,
            ));
        }

        // Third pass: wire up the bracket properly
        // We need to connect matches from one round to the next
        // Since sorted_rounds is descending (Final, Semifinal, Quarterfinal),
        // we need to wire from later rounds to earlier rounds
        let mut bracket_wiring = Vec::new();

        // Wire matches: round_idx advances to round_idx - 1 (since we're sorted descending)
        for (round_idx, (_, _, _, round_matches)) in result.iter().enumerate() {
            if round_idx > 0 {
                // This round advances to the previous round (which is the next in sequence)
                let next_round = &result[round_idx - 1];

                for (match_idx, (match_id, _, _)) in round_matches.iter().enumerate() {
                    let target_match_idx = match_idx / 2;
                    let target_slot = if match_idx % 2 == 0 {
                        "pair_a"
                    } else {
                        "pair_b"
                    };

                    if target_match_idx < next_round.3.len() {
                        let target_match_id = next_round.3[target_match_idx].0;
                        bracket_wiring.push((
                            *match_id,
                            Some(target_match_id),
                            Some(target_slot.to_string()),
                        ));
                    }
                }
            }
        }

        // Apply all the wiring updates
        for (match_id, next_match_id, next_match_slot) in &bracket_wiring {
            match_entity::ActiveModel {
                id: Set(*match_id),
                next_match_id: Set(*next_match_id),
                next_match_slot: Set(next_match_slot.clone()),
                ..Default::default()
            }
            .update(&txn)
            .await
            .map_err(AppError::from_db_err)?;
        }

        // Update the result with the correct wiring information
        let mut updated_result = Vec::new();

        for (round_idx, (round_id, round_name, round_sequence, round_matches)) in
            result.into_iter().enumerate()
        {
            let mut updated_round_matches = round_matches;

            if round_idx > 0 {
                // This round advances to the previous round
                let mut round_updates = Vec::new();

                for (match_idx, (match_id, _, _)) in updated_round_matches.iter().enumerate() {
                    // Find the actual match ID from the bracket wiring
                    if let Some((_, target_match_id, target_slot_from_wiring)) =
                        bracket_wiring.iter().find(|(id, _, _)| *id == *match_id)
                    {
                        round_updates.push((
                            match_idx,
                            *match_id,
                            *target_match_id,
                            target_slot_from_wiring.clone(),
                        ));
                    }
                }

                // Apply all the updates
                for (match_idx, match_id, target_match_id, target_slot) in round_updates {
                    updated_round_matches[match_idx] = (match_id, target_match_id, target_slot);
                }
            }

            updated_result.push((round_id, round_name, round_sequence, updated_round_matches));
        }

        // Update the phase with second_place_slots
        let mut phase_active: phase::ActiveModel = phase_entity.into_active_model();
        phase_active.second_place_slots = Set(Some(second_place_slots));
        phase_active
            .update(&txn)
            .await
            .map_err(AppError::from_db_err)?;

        txn.commit().await.map_err(AppError::from_db_err)?;

        Ok(updated_result)
    }

    async fn find_head_to_head_match(
        &self,
        group_id: Uuid,
        pair_a_id: Uuid,
        pair_b_id: Uuid,
    ) -> Result<Option<Uuid>, AppError> {
        use crate::infrastructure::database::entities::group_members;

        // Find matches where both pairs played each other in the specified group
        // We need to check that both pairs are in the same group via group_members
        let match_entity = match_entity::Entity::find()
            .filter(
                match_entity::Column::PairAId
                    .eq(pair_a_id)
                    .and(match_entity::Column::PairBId.eq(pair_b_id))
                    .or(match_entity::Column::PairAId
                        .eq(pair_b_id)
                        .and(match_entity::Column::PairBId.eq(pair_a_id))),
            )
            .filter(
                match_entity::Column::Status
                    .eq("completed")
                    .or(match_entity::Column::Status.eq("walkover")),
            )
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        if let Some(match_result) = match_entity {
            // Verify that both pairs are in the specified group
            let pair_a_in_group = group_members::Entity::find()
                .filter(group_members::Column::PairId.eq(pair_a_id))
                .filter(group_members::Column::GroupId.eq(group_id))
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            let pair_b_in_group = group_members::Entity::find()
                .filter(group_members::Column::PairId.eq(pair_b_id))
                .filter(group_members::Column::GroupId.eq(group_id))
                .one(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?;

            if pair_a_in_group.is_some() && pair_b_in_group.is_some() {
                // Both pairs are in the group, return the winner
                return Ok(match_result.winner_id);
            }
        }

        Ok(None)
    }
}
