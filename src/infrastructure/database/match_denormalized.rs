use chrono::Utc;
use sea_orm::{ActiveModelTrait, ConnectionTrait, EntityTrait, Set};
use uuid::Uuid;

use crate::error::AppError;
use crate::infrastructure::database::entities::{player_pairs, players, r#match as match_entity};

/// Refresh snapshots from an already-loaded match row and return the persisted result.
///
/// The caller must pass the current row after any participant-slot write. Snapshot rows
/// intentionally remain readable after later player or pair soft-deletes; removing a
/// participant slot is the operation that clears its snapshot columns.
pub(crate) async fn refresh_denormalized_model(
    connection: &impl ConnectionTrait,
    match_entity_model: match_entity::Model,
) -> Result<match_entity::Model, AppError> {
    let mut player_a_id = None;
    let mut player_a2_id = None;
    let mut player_b_id = None;
    let mut player_b2_id = None;
    let mut community_a_id = None;
    let mut community_b_id = None;

    if let Some(pair_a_id) = match_entity_model.pair_a_id {
        if let Some(pair_a) = player_pairs::Entity::find_by_id(pair_a_id)
            .one(connection)
            .await
            .map_err(AppError::from_db_err)?
        {
            player_a_id = Some(pair_a.player1_id);
            player_a2_id = Some(pair_a.player2_id);
            if let Some(player1) = players::Entity::find_by_id(pair_a.player1_id)
                .one(connection)
                .await
                .map_err(AppError::from_db_err)?
            {
                community_a_id = Some(player1.community_id);
            }
        }
    }

    if let Some(pair_b_id) = match_entity_model.pair_b_id {
        if let Some(pair_b) = player_pairs::Entity::find_by_id(pair_b_id)
            .one(connection)
            .await
            .map_err(AppError::from_db_err)?
        {
            player_b_id = Some(pair_b.player1_id);
            player_b2_id = Some(pair_b.player2_id);
            if let Some(player1) = players::Entity::find_by_id(pair_b.player1_id)
                .one(connection)
                .await
                .map_err(AppError::from_db_err)?
            {
                community_b_id = Some(player1.community_id);
            }
        }
    }

    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(match_entity_model.id),
        player_a_id: Set(player_a_id),
        player_a2_id: Set(player_a2_id),
        player_b_id: Set(player_b_id),
        player_b2_id: Set(player_b2_id),
        community_a_id: Set(community_a_id),
        community_b_id: Set(community_b_id),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    }
    .update(connection)
    .await
    .map_err(AppError::from_db_err)
}

/// Load a match by ID, refresh its assignment snapshots, and return the persisted result.
pub(crate) async fn refresh_denormalized_fields(
    connection: &impl ConnectionTrait,
    match_id: Uuid,
) -> Result<match_entity::Model, AppError> {
    let match_entity_model = match_entity::Entity::find_by_id(match_id)
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::MatchNotFound(match_id))?;
    refresh_denormalized_model(connection, match_entity_model).await
}
