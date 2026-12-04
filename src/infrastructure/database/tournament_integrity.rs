use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use uuid::Uuid;

use crate::error::AppError;
use crate::infrastructure::database::entities::{groups, phase, player_pairs, round};

/// Verify that a pair belongs to the same tournament as a group on the supplied connection.
///
/// This derived invariant cannot be expressed as a composite foreign key because neither
/// `group_members` nor `group_standing` carries a denormalized `tournament_id` column.
pub(crate) async fn ensure_group_pair_same_tournament(
    connection: &impl ConnectionTrait,
    group_id: Uuid,
    pair_id: Uuid,
) -> Result<(), AppError> {
    let group = groups::Entity::find_by_id(group_id)
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::GroupNotFound(group_id))?;
    let pair = player_pairs::Entity::find_by_id(pair_id)
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::PlayerPairNotFound(pair_id))?;

    if pair.tournament_id != group.tournament_id {
        return Err(AppError::BadRequest(
            "One or more pairs do not belong to this tournament".to_string(),
        ));
    }
    Ok(())
}

/// Verify that a round belongs to a tournament through its parent phase.
///
/// `round` has no `tournament_id`, so this check must run inside the writing transaction for
/// match creation rather than as a separate service-level read.
pub(crate) async fn ensure_round_in_tournament(
    connection: &impl ConnectionTrait,
    round_id: Uuid,
    tournament_id: Uuid,
) -> Result<(), AppError> {
    let round = round::Entity::find_by_id(round_id)
        .filter(round::Column::DeletedAt.is_null())
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::RoundNotFound(round_id))?;
    let phase = phase::Entity::find_by_id(round.phase_id)
        .filter(phase::Column::DeletedAt.is_null())
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::PhaseNotFound(round.phase_id))?;

    if phase.tournament_id != tournament_id {
        return Err(AppError::BadRequest(
            "Round does not belong to this tournament".to_string(),
        ));
    }
    Ok(())
}
