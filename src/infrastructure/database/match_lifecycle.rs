use chrono::Utc;
use sea_orm::{ActiveModelTrait, ActiveValue, DatabaseTransaction, EntityTrait, Set};
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;

use crate::domain::models::match_model::{MatchStatus, NextMatchSlot};
use crate::domain::repositories::group_standing_repository::MatchStandingResult;
use crate::domain::repositories::match_repository::{CompleteMatchParams, WalkoverMatchParams};
use crate::error::AppError;
use crate::infrastructure::database::entities::r#match as match_entity;
use crate::infrastructure::database::group_standing_tx::apply_group_match_result_in_txn;
use crate::infrastructure::database::match_concurrency::{
    lock_match_for_update, transition_match_status,
};
use crate::infrastructure::database::match_denormalized::refresh_denormalized_model;
use crate::infrastructure::database::match_third_place::{
    resolve_third_place_route, write_third_place_loser, ThirdPlaceResolution,
};

struct LifecycleResultInput {
    winner_id: Uuid,
    winner_score: i16,
    loser_score: i16,
    shuttles_used: ActiveValue<Option<i16>>,
    target_status: MatchStatus,
    walkover_reason: Option<String>,
    allowed_statuses: Vec<MatchStatus>,
}

/// Lifecycle writes ready to commit, plus a topology conflict that must be surfaced
/// only after those writes have committed.
pub(crate) struct LifecyclePersistenceOutcome {
    pub(crate) result: match_entity::Model,
    pub(crate) deferred_error: Option<AppError>,
}

fn lifecycle_conflict(match_id: Uuid, reason: impl Into<String>) -> AppError {
    AppError::MatchLifecycleConflict {
        match_id,
        reason: reason.into(),
    }
}

fn topology_error(match_id: Uuid, reason: impl Into<String>) -> AppError {
    AppError::MatchBracketTopologyInvalid {
        match_id,
        reason: reason.into(),
    }
}

pub(crate) fn slot_value(model: &match_entity::Model, slot: &NextMatchSlot) -> Option<Uuid> {
    match slot {
        NextMatchSlot::PairA => model.pair_a_id,
        NextMatchSlot::PairB => model.pair_b_id,
    }
}

fn sibling_slot(slot: &NextMatchSlot) -> NextMatchSlot {
    match slot {
        NextMatchSlot::PairA => NextMatchSlot::PairB,
        NextMatchSlot::PairB => NextMatchSlot::PairA,
    }
}

pub(crate) async fn lock_matches_in_order(
    txn: &DatabaseTransaction,
    mut match_ids: Vec<Uuid>,
) -> Result<HashMap<Uuid, match_entity::Model>, AppError> {
    match_ids.sort_unstable();
    match_ids.dedup();
    let mut locked = HashMap::with_capacity(match_ids.len());
    for match_id in match_ids {
        let model = lock_match_for_update(txn, match_id).await?;
        locked.insert(match_id, model);
    }
    Ok(locked)
}

pub(crate) fn same_static_wiring(
    unlocked_source: &match_entity::Model,
    locked_source: &match_entity::Model,
) -> bool {
    unlocked_source.tournament_id == locked_source.tournament_id
        && unlocked_source.round_id == locked_source.round_id
        && unlocked_source.next_match_id == locked_source.next_match_id
        && unlocked_source.next_match_slot == locked_source.next_match_slot
}

/// Complete a scored match and its bracket/standings effects, deferring only
/// malformed third-place route resolution until after commit.
pub(crate) async fn complete_match_in_txn(
    txn: &DatabaseTransaction,
    id: Uuid,
    params: &CompleteMatchParams,
    standing_effect: Option<MatchStandingResult>,
) -> Result<LifecyclePersistenceOutcome, AppError> {
    persist_result_in_txn(
        txn,
        id,
        LifecycleResultInput {
            winner_id: params.winner_id,
            winner_score: params.winner_score,
            loser_score: params.loser_score,
            shuttles_used: Set(params.shuttles_used),
            target_status: MatchStatus::Completed,
            walkover_reason: None,
            allowed_statuses: vec![MatchStatus::Ongoing],
        },
        standing_effect,
    )
    .await
}

/// Complete a walkover match and its bracket/standings effects, deferring only
/// malformed third-place route resolution until after commit.
pub(crate) async fn walkover_match_in_txn(
    txn: &DatabaseTransaction,
    id: Uuid,
    params: &WalkoverMatchParams,
    standing_effect: Option<MatchStandingResult>,
) -> Result<LifecyclePersistenceOutcome, AppError> {
    persist_result_in_txn(
        txn,
        id,
        LifecycleResultInput {
            winner_id: params.winner_id,
            winner_score: params.winner_score,
            loser_score: params.loser_score,
            // NotSet leaves the value on the locked row untouched when the request omits it.
            shuttles_used: params
                .shuttles_used
                .map_or(ActiveValue::NotSet, |value| Set(Some(value))),
            target_status: MatchStatus::Walkover,
            walkover_reason: Some(params.walkover_reason.clone()),
            allowed_statuses: vec![MatchStatus::Pending, MatchStatus::Ongoing],
        },
        standing_effect,
    )
    .await
}

async fn persist_result_in_txn(
    txn: &DatabaseTransaction,
    id: Uuid,
    input: LifecycleResultInput,
    standing_effect: Option<MatchStandingResult>,
) -> Result<LifecyclePersistenceOutcome, AppError> {
    let unlocked_source = match_entity::Entity::find_by_id(id)
        .one(txn)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::MatchNotFound(id))?;
    let (initial_third_place_resolution, mut deferred_topology_error) =
        match resolve_third_place_route(txn, &unlocked_source).await {
            Ok(resolution) => (Some(resolution), None),
            Err(error @ AppError::MatchBracketTopologyInvalid { .. }) => (None, Some(error)),
            Err(error) => return Err(error),
        };

    let mut lifecycle_match_ids = vec![id];
    if let Some(next_match_id) = unlocked_source.next_match_id {
        lifecycle_match_ids.push(next_match_id);
    }
    if let Some(ThirdPlaceResolution::Route(route)) = &initial_third_place_resolution {
        lifecycle_match_ids.push(route.third_place_match_id);
    }
    let locked_matches = lock_matches_in_order(txn, lifecycle_match_ids).await?;
    let source_match = locked_matches
        .get(&id)
        .expect("source match must be present in deterministic lock set");

    if !same_static_wiring(&unlocked_source, source_match) {
        return Err(topology_error(
            id,
            "match wiring changed while the lifecycle operation was in progress",
        ));
    }
    let locked_third_place_resolution = match resolve_third_place_route(txn, source_match).await {
        Ok(resolution) => Some(resolution),
        Err(error @ AppError::MatchBracketTopologyInvalid { .. }) => {
            if deferred_topology_error.is_none() {
                deferred_topology_error = Some(error);
            }
            None
        }
        Err(error) => return Err(error),
    };
    let third_place_resolution = match (
        initial_third_place_resolution,
        locked_third_place_resolution,
    ) {
        (Some(initial), Some(locked)) => {
            if locked != initial {
                return Err(topology_error(
                    id,
                    "match topology changed while the lifecycle operation was in progress",
                ));
            }
            Some(locked)
        }
        _ => None,
    };

    if source_match.pair_a_id.is_none() || source_match.pair_b_id.is_none() {
        return Err(AppError::BadRequest("Match not fully seeded".to_string()));
    }

    let loser_id = if source_match.pair_a_id == Some(input.winner_id) {
        source_match.pair_b_id
    } else if source_match.pair_b_id == Some(input.winner_id) {
        source_match.pair_a_id
    } else {
        return Err(AppError::BadRequest(
            "Winner must be one of the pairs in this match".to_string(),
        ));
    };

    let current_status =
        MatchStatus::from_str(&source_match.status).unwrap_or(MatchStatus::Pending);
    if !input.allowed_statuses.contains(&current_status) {
        return Err(lifecycle_conflict(
            id,
            format!(
                "cannot transition from {} to {}",
                current_status.as_str(),
                input.target_status.as_str()
            ),
        ));
    }
    let expected_statuses = [current_status.clone()];
    let transitioned =
        transition_match_status(txn, id, &expected_statuses, input.target_status.clone()).await?;
    if !transitioned {
        return Err(lifecycle_conflict(
            id,
            "concurrent lifecycle operation changed the match status",
        ));
    }

    let mut result_active = match_entity::ActiveModel {
        id: ActiveValue::Unchanged(id),
        winner_id: Set(Some(input.winner_id)),
        loser_id: Set(loser_id),
        winner_score: Set(Some(input.winner_score)),
        loser_score: Set(Some(input.loser_score)),
        shuttles_used: input.shuttles_used,
        completed_at: Set(Some(Utc::now().into())),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    };
    if let Some(reason) = input.walkover_reason {
        result_active.walkover_reason = Set(Some(reason));
    }
    result_active
        .update(txn)
        .await
        .map_err(AppError::from_db_err)?;

    let result = match_entity::Entity::find_by_id(id)
        .one(txn)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::MatchNotFound(id))?;

    advance_winner_guarded_in_txn(txn, &result, input.winner_id).await?;

    if let (Some(ThirdPlaceResolution::Route(route)), Some(loser_id)) =
        (third_place_resolution.as_ref(), loser_id)
    {
        write_third_place_loser(txn, route, loser_id).await?;
    }

    if let Some(effect) = standing_effect {
        if effect.winner_pair_id != input.winner_id
            || Some(effect.loser_pair_id) != loser_id
            || effect.winner_score != input.winner_score
            || effect.loser_score != input.loser_score
        {
            return Err(lifecycle_conflict(
                id,
                "match participants changed while the lifecycle operation was in progress",
            ));
        }
        apply_group_match_result_in_txn(txn, effect).await?;
    }

    Ok(LifecyclePersistenceOutcome {
        result,
        deferred_error: deferred_topology_error,
    })
}

/// Advance a winner into a pending downstream slot without overwriting an occupant.
pub(crate) async fn advance_winner_guarded_in_txn(
    txn: &DatabaseTransaction,
    source_match: &match_entity::Model,
    winner_id: Uuid,
) -> Result<Option<match_entity::Model>, AppError> {
    let Some(next_match_id) = source_match.next_match_id else {
        return Ok(None);
    };
    let Some(slot_value_raw) = source_match.next_match_slot.as_deref() else {
        return Err(topology_error(
            source_match.id,
            "match has a next match but no next-match slot",
        ));
    };
    let target_slot = NextMatchSlot::from_str(slot_value_raw).map_err(|_| {
        topology_error(
            source_match.id,
            format!("invalid next-match slot '{slot_value_raw}'"),
        )
    })?;

    let next_match = lock_match_for_update(txn, next_match_id).await?;
    if next_match.tournament_id != source_match.tournament_id {
        return Err(topology_error(
            source_match.id,
            "match wiring crosses tournament boundaries",
        ));
    }
    if next_match.status != MatchStatus::Pending.as_str() {
        return Err(lifecycle_conflict(
            next_match.id,
            "downstream match is no longer pending",
        ));
    }

    let target_occupant = slot_value(&next_match, &target_slot);
    if target_occupant == Some(winner_id) {
        return Ok(Some(next_match));
    }
    if target_occupant.is_some() {
        return Err(lifecycle_conflict(
            next_match.id,
            "downstream slot is already occupied",
        ));
    }
    if slot_value(&next_match, &sibling_slot(&target_slot)) == Some(winner_id) {
        return Err(lifecycle_conflict(
            next_match.id,
            "winner is already present in the sibling downstream slot",
        ));
    }

    let mut active = match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(next_match.id),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    };
    match target_slot {
        NextMatchSlot::PairA => active.pair_a_id = Set(Some(winner_id)),
        NextMatchSlot::PairB => active.pair_b_id = Set(Some(winner_id)),
    }
    let advanced = active.update(txn).await.map_err(AppError::from_db_err)?;
    let updated = refresh_denormalized_model(txn, advanced).await?;
    Ok(Some(updated))
}
