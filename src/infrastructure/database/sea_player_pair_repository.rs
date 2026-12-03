use async_trait::async_trait;
use chrono::Utc;
use sea_orm::sea_query::{Expr, Query, SimpleExpr};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, EntityTrait, IntoActiveModel,
    Order, PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::player_pair_dto::PlayerPairStatus;
use crate::domain::models::player_pair::{PlayerPairWithPlayers, PlayerRegistrationInfo};
use crate::domain::repositories::player_pair_repository::{
    PlayerPairListParams, PlayerPairRepository,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::{
    communities, player_pairs, player_registration, players, tournament_admins,
};
use crate::infrastructure::database::search_filters::ilike_contains;
use crate::infrastructure::database::tournament_access::check_tournament_access;
use std::collections::HashMap;

pub struct SeaPlayerPairRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaPlayerPairRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }

    fn build_registration_info(
        player_id: Uuid,
        tournament_id: Uuid,
        registrations_map: &HashMap<(Uuid, Uuid), player_registration::Model>,
    ) -> PlayerRegistrationInfo {
        registrations_map
            .get(&(player_id, tournament_id))
            .map(|reg| PlayerRegistrationInfo {
                registered: true,
                registered_at: Some(reg.registered_at.to_utc()),
            })
            .unwrap_or(PlayerRegistrationInfo {
                registered: false,
                registered_at: None,
            })
    }

    fn to_domain_with_players(
        player_pair: player_pairs::Model,
        player1: players::Model,
        player2: players::Model,
        player1_community: communities::Model,
        player2_community: communities::Model,
        registrations_map: &HashMap<(Uuid, Uuid), player_registration::Model>,
    ) -> PlayerPairWithPlayers {
        PlayerPairWithPlayers {
            id: player_pair.id,
            tournament_id: player_pair.tournament_id,
            player1_id: player_pair.player1_id,
            player1_name: player1.name,
            player1_community_id: player1.community_id,
            player1_community_name: player1_community.name,
            player1_registration: Self::build_registration_info(
                player_pair.player1_id,
                player_pair.tournament_id,
                registrations_map,
            ),
            player2_id: player_pair.player2_id,
            player2_name: player2.name,
            player2_community_id: player2.community_id,
            player2_community_name: player2_community.name,
            player2_registration: Self::build_registration_info(
                player_pair.player2_id,
                player_pair.tournament_id,
                registrations_map,
            ),
            status: match player_pair.status.as_str() {
                "active" => PlayerPairStatus::Active,
                "disqualified" => PlayerPairStatus::Disqualified,
                _ => PlayerPairStatus::Active, // Default fallback
            },
            notes: player_pair.notes,
            created_at: player_pair.created_at.to_utc(),
            updated_at: player_pair.updated_at.to_utc(),
            deleted_at: player_pair.deleted_at.map(|dt| dt.to_utc()),
        }
    }
}

fn assigned_tournaments_filter(user_id: Uuid) -> SimpleExpr {
    let assigned_tournaments = Query::select()
        .column(tournament_admins::Column::TournamentId)
        .from(tournament_admins::Entity)
        .and_where(tournament_admins::Column::UserId.eq(user_id))
        .take();

    Expr::col((player_pairs::Entity, player_pairs::Column::TournamentId))
        .in_subquery(assigned_tournaments)
}

fn player_name_search_filter(search: &str) -> SimpleExpr {
    let matching_players = Query::select()
        .column(players::Column::Id)
        .from(players::Entity)
        .and_where(ilike_contains(
            (players::Entity, players::Column::Name),
            search,
        ))
        .take();

    Condition::any()
        .add(
            Expr::col((player_pairs::Entity, player_pairs::Column::Player1Id))
                .in_subquery(matching_players.clone()),
        )
        .add(
            Expr::col((player_pairs::Entity, player_pairs::Column::Player2Id))
                .in_subquery(matching_players),
        )
        .into()
}

fn community_membership_filter(community_id: Uuid) -> SimpleExpr {
    let community_players = Query::select()
        .column(players::Column::Id)
        .from(players::Entity)
        .and_where(players::Column::CommunityId.eq(community_id))
        .take();

    Condition::any()
        .add(
            Expr::col((player_pairs::Entity, player_pairs::Column::Player1Id))
                .in_subquery(community_players.clone()),
        )
        .add(
            Expr::col((player_pairs::Entity, player_pairs::Column::Player2Id))
                .in_subquery(community_players),
        )
        .into()
}

#[async_trait]
impl PlayerPairRepository for SeaPlayerPairRepository {
    async fn list_with_players(
        &self,
        params: PlayerPairListParams,
    ) -> Result<Vec<PlayerPairWithPlayers>, AppError> {
        let page = params.page.max(1);
        let page_size = params.page_size.clamp(1, 100);

        // Use custom query with JOINs for better performance when searching
        let mut query = player_pairs::Entity::find();

        // Apply tournament filter
        if let Some(tournament_id) = params.tournament_id {
            query = query.filter(player_pairs::Column::TournamentId.eq(tournament_id));
        }

        // Apply contextual filtering for non-superadmin users
        if !params.is_superadmin {
            if let Some(user_id) = params.user_id {
                // Filter to only show player pairs from tournaments where user is admin
                query = query.filter(assigned_tournaments_filter(user_id));
            }
            // unauthenticated callers (user_id = None) are allowed public read access
        }

        // Apply soft delete filter
        if !params.include_deleted {
            query = query.filter(player_pairs::Column::DeletedAt.is_null());
        }

        // Apply search filter (case-insensitive on player1 or player2 name)
        if let Some(search) = &params.search {
            query = query.filter(player_name_search_filter(search));
        }

        // Apply community_id filter (pairs where either player belongs to the community)
        if let Some(community_id) = params.community_id {
            query = query.filter(community_membership_filter(community_id));
        }

        let results = query
            .order_by(player_pairs::Column::CreatedAt, Order::Desc)
            .paginate(self.db.as_ref(), page_size)
            .fetch_page(page - 1)
            .await
            .map_err(AppError::from_db_err)?;

        // Collect player IDs and fetch in batch (2 queries instead of 2N)
        let player_ids: Vec<Uuid> = results
            .iter()
            .flat_map(|pp| vec![pp.player1_id, pp.player2_id])
            .collect();

        let players_map = players::Entity::find()
            .filter(players::Column::Id.is_in(player_ids))
            .filter(players::Column::DeletedAt.is_null())
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|p| (p.id, p))
            .collect::<std::collections::HashMap<_, _>>();

        // Collect community IDs and fetch in batch
        let community_ids: Vec<Uuid> = players_map
            .values()
            .map(|p| p.community_id)
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();

        let communities_map = communities::Entity::find()
            .filter(communities::Column::Id.is_in(community_ids))
            .filter(communities::Column::DeletedAt.is_null())
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|c| (c.id, c))
            .collect::<std::collections::HashMap<_, _>>();

        // Fetch registrations in batch for all (player_id, tournament_id) pairs
        let registration_keys: Vec<(Uuid, Uuid)> = results
            .iter()
            .flat_map(|pp| {
                vec![
                    (pp.player1_id, pp.tournament_id),
                    (pp.player2_id, pp.tournament_id),
                ]
            })
            .collect();

        let registrations_map = if !registration_keys.is_empty() {
            let player_ids: Vec<Uuid> = registration_keys.iter().map(|(p, _)| *p).collect();
            let tournament_ids: Vec<Uuid> = registration_keys.iter().map(|(_, t)| *t).collect();

            player_registration::Entity::find()
                .filter(player_registration::Column::PlayerId.is_in(player_ids))
                .filter(player_registration::Column::TournamentId.is_in(tournament_ids))
                .all(self.db.as_ref())
                .await
                .map_err(AppError::from_db_err)?
                .into_iter()
                .map(|r| ((r.player_id, r.tournament_id), r))
                .collect::<HashMap<_, _>>()
        } else {
            HashMap::new()
        };

        let mut player_pairs_with_players = Vec::new();
        for player_pair in results {
            if let (Some(player1), Some(player2)) = (
                players_map.get(&player_pair.player1_id),
                players_map.get(&player_pair.player2_id),
            ) {
                if let (Some(player1_community), Some(player2_community)) = (
                    communities_map.get(&player1.community_id),
                    communities_map.get(&player2.community_id),
                ) {
                    player_pairs_with_players.push(Self::to_domain_with_players(
                        player_pair,
                        player1.clone(),
                        player2.clone(),
                        player1_community.clone(),
                        player2_community.clone(),
                        &registrations_map,
                    ));
                }
            }
        }

        Ok(player_pairs_with_players)
    }

    async fn count(
        &self,
        search: Option<&str>,
        tournament_id: Option<Uuid>,
        user_id: Option<Uuid>,
        is_superadmin: bool,
        community_id: Option<Uuid>,
    ) -> Result<u64, AppError> {
        let mut query = player_pairs::Entity::find();

        // Apply tournament filter
        if let Some(tournament_id) = tournament_id {
            query = query.filter(player_pairs::Column::TournamentId.eq(tournament_id));
        }

        // Apply contextual filtering for non-superadmin users
        if !is_superadmin {
            if let Some(user_id) = user_id {
                // Filter to only show player pairs from tournaments where user is admin
                query = query.filter(assigned_tournaments_filter(user_id));
            }
            // unauthenticated callers (user_id = None) are allowed public read access
        }

        // Apply soft delete filter (consistent with list default behavior)
        query = query.filter(player_pairs::Column::DeletedAt.is_null());

        // Apply search filter (case-insensitive on player1 or player2 name)
        if let Some(search) = search {
            query = query.filter(player_name_search_filter(search));
        }

        // Apply community_id filter (pairs where either player belongs to the community)
        if let Some(community_id) = community_id {
            query = query.filter(community_membership_filter(community_id));
        }

        let count = query
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;
        Ok(count)
    }

    async fn find_by_id_with_players(&self, id: Uuid) -> Result<PlayerPairWithPlayers, AppError> {
        let player_pair = player_pairs::Entity::find_by_id(id)
            .filter(player_pairs::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerPairNotFound(id))?;

        let player1 = players::Entity::find_by_id(player_pair.player1_id)
            .filter(players::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerNotFound(
                player_pair.player1_id,
            ))?;

        let player2 = players::Entity::find_by_id(player_pair.player2_id)
            .filter(players::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerNotFound(
                player_pair.player2_id,
            ))?;

        let player1_community = communities::Entity::find_by_id(player1.community_id)
            .filter(communities::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CommunityNotFound(
                player1.community_id,
            ))?;

        let player2_community = communities::Entity::find_by_id(player2.community_id)
            .filter(communities::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CommunityNotFound(
                player2.community_id,
            ))?;

        // Fetch registrations for both players in a single query
        let registration_keys = [
            (player_pair.player1_id, player_pair.tournament_id),
            (player_pair.player2_id, player_pair.tournament_id),
        ];
        let player_ids: Vec<Uuid> = registration_keys.iter().map(|(p, _)| *p).collect();
        let tournament_ids: Vec<Uuid> = registration_keys.iter().map(|(_, t)| *t).collect();

        let registrations_map = player_registration::Entity::find()
            .filter(player_registration::Column::PlayerId.is_in(player_ids))
            .filter(player_registration::Column::TournamentId.is_in(tournament_ids))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|r| ((r.player_id, r.tournament_id), r))
            .collect::<HashMap<_, _>>();

        Ok(Self::to_domain_with_players(
            player_pair,
            player1,
            player2,
            player1_community,
            player2_community,
            &registrations_map,
        ))
    }

    async fn find_by_id_with_players_with_access(
        &self,
        id: Uuid,
        user_id: Option<Uuid>,
        is_superadmin: bool,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        let mut query =
            player_pairs::Entity::find_by_id(id).filter(player_pairs::Column::DeletedAt.is_null());

        // Apply contextual filtering for non-superadmin users
        if !is_superadmin {
            if let Some(user_id) = user_id {
                // Filter to only show player pairs from tournaments where user is admin
                query = query.filter(assigned_tournaments_filter(user_id));
            } else {
                // Non-superadmin without user_id sees no player pairs
                return Err(AppError::Forbidden);
            }
        }

        let player_pair = query
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerPairNotFound(id))?;

        let player1 = players::Entity::find_by_id(player_pair.player1_id)
            .filter(players::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerNotFound(
                player_pair.player1_id,
            ))?;

        let player2 = players::Entity::find_by_id(player_pair.player2_id)
            .filter(players::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerNotFound(
                player_pair.player2_id,
            ))?;

        let player1_community = communities::Entity::find_by_id(player1.community_id)
            .filter(communities::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CommunityNotFound(
                player1.community_id,
            ))?;

        let player2_community = communities::Entity::find_by_id(player2.community_id)
            .filter(communities::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CommunityNotFound(
                player2.community_id,
            ))?;

        // Fetch registrations for both players in a single query
        let registration_keys = [
            (player_pair.player1_id, player_pair.tournament_id),
            (player_pair.player2_id, player_pair.tournament_id),
        ];
        let player_ids: Vec<Uuid> = registration_keys.iter().map(|(p, _)| *p).collect();
        let tournament_ids: Vec<Uuid> = registration_keys.iter().map(|(_, t)| *t).collect();

        let registrations_map = player_registration::Entity::find()
            .filter(player_registration::Column::PlayerId.is_in(player_ids))
            .filter(player_registration::Column::TournamentId.is_in(tournament_ids))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|r| ((r.player_id, r.tournament_id), r))
            .collect::<HashMap<_, _>>();

        Ok(Self::to_domain_with_players(
            player_pair,
            player1,
            player2,
            player1_community,
            player2_community,
            &registrations_map,
        ))
    }

    async fn find_by_id_with_players_including_deleted(
        &self,
        id: Uuid,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        let player_pair = player_pairs::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerPairNotFound(id))?;

        let player1 = players::Entity::find_by_id(player_pair.player1_id)
            .filter(players::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerNotFound(
                player_pair.player1_id,
            ))?;

        let player2 = players::Entity::find_by_id(player_pair.player2_id)
            .filter(players::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::PlayerNotFound(
                player_pair.player2_id,
            ))?;

        let player1_community = communities::Entity::find_by_id(player1.community_id)
            .filter(communities::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CommunityNotFound(
                player1.community_id,
            ))?;

        let player2_community = communities::Entity::find_by_id(player2.community_id)
            .filter(communities::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(crate::error::AppError::CommunityNotFound(
                player2.community_id,
            ))?;

        // Fetch registrations for both players in a single query
        let registration_keys = [
            (player_pair.player1_id, player_pair.tournament_id),
            (player_pair.player2_id, player_pair.tournament_id),
        ];
        let player_ids: Vec<Uuid> = registration_keys.iter().map(|(p, _)| *p).collect();
        let tournament_ids: Vec<Uuid> = registration_keys.iter().map(|(_, t)| *t).collect();

        let registrations_map = player_registration::Entity::find()
            .filter(player_registration::Column::PlayerId.is_in(player_ids))
            .filter(player_registration::Column::TournamentId.is_in(tournament_ids))
            .all(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|r| ((r.player_id, r.tournament_id), r))
            .collect::<HashMap<_, _>>();

        Ok(Self::to_domain_with_players(
            player_pair,
            player1,
            player2,
            player1_community,
            player2_community,
            &registrations_map,
        ))
    }

    async fn create(
        &self,
        tournament_id: Uuid,
        player1_id: Uuid,
        player2_id: Uuid,
        status: PlayerPairStatus,
        notes: Option<String>,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        // Validate constraint: player1_id <> player2_id
        if player1_id == player2_id {
            return Err(AppError::PlayerPairEmptyRequiredField(
                "player1_id and player2_id must be different",
            ));
        }

        let status_str = match status {
            PlayerPairStatus::Active => "active",
            PlayerPairStatus::Disqualified => "disqualified",
        };

        if status_str.trim().is_empty() {
            return Err(AppError::PlayerPairEmptyRequiredField("status"));
        }

        let id = Uuid::new_v4();
        let new_player_pair = player_pairs::ActiveModel {
            id: Set(id),
            tournament_id: Set(tournament_id),
            player1_id: Set(player1_id),
            player2_id: Set(player2_id),
            status: Set(status_str.to_string()),
            notes: Set(notes),
            created_at: Set(Utc::now().into()),
            updated_at: Set(Utc::now().into()),
            deleted_at: Set(None),
        };

        new_player_pair
            .insert(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Fetch with players for the response
        self.find_by_id_with_players(id).await
    }

    async fn update(
        &self,
        id: Uuid,
        player1_id: Option<Uuid>,
        player2_id: Option<Uuid>,
        status: Option<PlayerPairStatus>,
        notes: Option<String>,
    ) -> Result<PlayerPairWithPlayers, AppError> {
        // Find the player pair first to check if it exists and is not deleted
        let player_pair = player_pairs::Entity::find_by_id(id)
            .filter(player_pairs::Column::DeletedAt.is_null())
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PlayerPairNotFound(id))?;

        let mut player_pair_active: player_pairs::ActiveModel = player_pair.into_active_model();

        if let Some(player1_id) = player1_id {
            // Validate constraint: player1_id <> player2_id
            let current_player2_id = player_pair_active.player2_id.clone();
            if let Set(current_p2) = current_player2_id {
                if player1_id == current_p2 {
                    return Err(AppError::PlayerPairEmptyRequiredField(
                        "player1_id and player2_id must be different",
                    ));
                }
            }
            player_pair_active.player1_id = Set(player1_id);
        }

        if let Some(player2_id) = player2_id {
            // Validate constraint: player1_id <> player2_id
            let current_player1_id = player_pair_active.player1_id.clone();
            if let Set(current_p1) = current_player1_id {
                if player2_id == current_p1 {
                    return Err(AppError::PlayerPairEmptyRequiredField(
                        "player1_id and player2_id must be different",
                    ));
                }
            }
            player_pair_active.player2_id = Set(player2_id);
        }

        if let Some(status) = status {
            let status_str = match status {
                PlayerPairStatus::Active => "active",
                PlayerPairStatus::Disqualified => "disqualified",
            };
            player_pair_active.status = Set(status_str.to_string());
        }

        if let Some(notes) = notes {
            player_pair_active.notes = Set(Some(notes));
        }

        player_pair_active.updated_at = Set(Utc::now().into());

        player_pair_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Fetch with players for the response
        self.find_by_id_with_players(id).await
    }

    async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        // Check if player pair exists and is not already deleted
        let player_pair = player_pairs::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PlayerPairNotFound(id))?;

        if player_pair.deleted_at.is_some() {
            return Err(AppError::PlayerPairAlreadyDeleted(id));
        }

        let mut player_pair_active: player_pairs::ActiveModel = player_pair.into_active_model();
        player_pair_active.deleted_at = Set(Some(Utc::now().into()));
        player_pair_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(())
    }

    async fn restore(&self, id: Uuid) -> Result<PlayerPairWithPlayers, AppError> {
        // Check if player pair exists and is deleted
        let player_pair = player_pairs::Entity::find_by_id(id)
            .one(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::PlayerPairNotFound(id))?;

        if player_pair.deleted_at.is_none() {
            return Err(AppError::PlayerPairNotFound(id));
        }

        let mut player_pair_active: player_pairs::ActiveModel = player_pair.into_active_model();
        player_pair_active.deleted_at = Set(None);
        player_pair_active.updated_at = Set(Utc::now().into());

        player_pair_active
            .update(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        // Fetch with players for the response
        self.find_by_id_with_players(id).await
    }

    async fn check_tournament_access(
        &self,
        user_id: Uuid,
        tournament_id: Uuid,
    ) -> Result<bool, AppError> {
        check_tournament_access(self.db.as_ref(), user_id, tournament_id).await
    }

    async fn check_pairs_belong_to_tournament(
        &self,
        pair_ids: &[Uuid],
        tournament_id: Uuid,
    ) -> Result<bool, AppError> {
        if pair_ids.is_empty() {
            return Ok(true);
        }

        // Check if all pairs belong to the tournament
        let count = player_pairs::Entity::find()
            .filter(player_pairs::Column::Id.is_in(pair_ids.iter().copied()))
            .filter(player_pairs::Column::TournamentId.eq(tournament_id))
            .filter(player_pairs::Column::DeletedAt.is_null())
            .count(self.db.as_ref())
            .await
            .map_err(AppError::from_db_err)?;

        Ok(count as usize == pair_ids.len())
    }
}

#[cfg(test)]
mod tests {
    use sea_orm::sea_query::{PostgresQueryBuilder, Values};

    use super::*;

    fn build_filtered_query(filter: SimpleExpr) -> (String, Values) {
        let query = Query::select()
            .column(player_pairs::Column::Id)
            .from(player_pairs::Entity)
            .and_where(filter)
            .to_owned();
        query.build(PostgresQueryBuilder)
    }

    #[test]
    fn tournament_admin_filter_binds_user_id() {
        let user_id = Uuid::new_v4();
        let (sql, values) = build_filtered_query(assigned_tournaments_filter(user_id));

        assert!(sql.contains("IN (SELECT"), "unexpected SQL: {sql}");
        assert!(
            !sql.contains(&user_id.to_string()),
            "user id embedded in SQL: {sql}"
        );
        let bound_user_id: Uuid = values
            .0
            .into_iter()
            .next()
            .expect("user id should be bound")
            .unwrap();
        assert_eq!(bound_user_id, user_id);
    }

    #[test]
    fn player_pair_search_binds_malicious_input() {
        let payload = "' OR '1'='1";
        let (sql, values) = build_filtered_query(player_name_search_filter(payload));

        assert!(sql.contains("ILIKE"), "unexpected SQL: {sql}");
        assert!(
            !sql.contains("'1'"),
            "search payload embedded in SQL: {sql}"
        );
        assert!(!values.0.is_empty(), "search pattern should be bound");

        for value in values.0 {
            let bound_pattern: String = value.unwrap();
            assert_eq!(bound_pattern, format!("%{payload}%"));
        }
    }

    #[test]
    fn player_pair_search_escapes_wildcards_before_binding() {
        let (sql, values) = build_filtered_query(player_name_search_filter(r"%_\"));

        assert!(
            !sql.contains(r"%\_"),
            "wildcard pattern embedded in SQL: {sql}"
        );
        for value in values.0 {
            let bound_pattern: String = value.unwrap();
            assert_eq!(bound_pattern, r"%\%\_\\%");
        }
    }
}
