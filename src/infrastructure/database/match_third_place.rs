use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QuerySelect, Set,
};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use uuid::Uuid;

use crate::domain::models::match_model::{MatchStatus, NextMatchSlot};
use crate::error::AppError;
use crate::infrastructure::database::entities::{r#match as match_entity, round};
use crate::infrastructure::database::match_denormalized::refresh_denormalized_model;

/// Deterministic third-place routing facts derived from bracket topology.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ThirdPlaceRoute {
    pub final_match_id: Uuid,
    pub third_place_match_id: Uuid,
    pub third_place_round_id: Uuid,
    pub slot: NextMatchSlot,
}

/// Result of verifying whether a match is a semifinal with a third-place destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ThirdPlaceResolution {
    NotSemifinal,
    NotConfigured,
    Route(ThirdPlaceRoute),
}

fn topology_error(match_id: Uuid, reason: impl Into<String>) -> AppError {
    AppError::MatchBracketTopologyInvalid {
        match_id,
        reason: reason.into(),
    }
}

fn route_lifecycle_conflict(
    route: &ThirdPlaceRoute,
    match_id: Uuid,
    reason: impl Into<String>,
) -> AppError {
    let reason = reason.into();
    AppError::MatchLifecycleConflict {
        match_id,
        reason: format!(
            "{reason} (final_match_id={}, third_place_round_id={})",
            route.final_match_id, route.third_place_round_id
        ),
    }
}

fn ensure_third_place_match_not_progressed(
    route: &ThirdPlaceRoute,
    third_place_match: &match_entity::Model,
) -> Result<(), AppError> {
    if third_place_match.status != MatchStatus::Pending.as_str()
        && third_place_match.status != MatchStatus::Created.as_str()
    {
        return Err(route_lifecycle_conflict(
            route,
            third_place_match.id,
            format!(
                "third-place match has already progressed beyond pending (status={})",
                third_place_match.status
            ),
        ));
    }
    Ok(())
}

fn slot_value(model: &match_entity::Model, slot: &NextMatchSlot) -> Option<Uuid> {
    match slot {
        NextMatchSlot::PairA => model.pair_a_id,
        NextMatchSlot::PairB => model.pair_b_id,
    }
}

async fn activate_created_shell_if_both_slots_filled(
    connection: &impl ConnectionTrait,
    third_place_match: match_entity::Model,
) -> Result<match_entity::Model, AppError> {
    if third_place_match.status != MatchStatus::Created.as_str()
        || third_place_match.pair_a_id.is_none()
        || third_place_match.pair_b_id.is_none()
    {
        return Ok(third_place_match);
    }

    match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(third_place_match.id),
        status: Set(MatchStatus::Pending.as_str().to_string()),
        updated_at: Set(chrono::Utc::now().into()),
        ..Default::default()
    }
    .update(connection)
    .await
    .map_err(AppError::from_db_err)
}

/// Resolve third-place routing from bracket topology rather than display names.
///
/// The conservative schema-less semifinal invariant is:
///
/// - the source match advances directly to a terminal championship match;
/// - both matches are in non-deleted rounds in the same phase;
/// - the championship round contains exactly that one terminal match;
/// - the source round contains exactly two matches, both feeding that championship
///   match through complementary `pair_a`/`pair_b` slots;
/// - no additional match in the phase feeds the championship match.
///
/// When those facts hold, the source's championship slot is also its loser's
/// deterministic third-place slot. The third-place round is the unique non-deleted
/// round later than the championship round containing exactly one terminal match
/// with no winner-driven incoming edge. If no such unique round exists, the bracket
/// is treated as not having a third-place match configured; DG-05 still owns a
/// schema-backed way to distinguish that from a missing/corrupt configured round.
pub(crate) async fn resolve_third_place_route(
    connection: &impl ConnectionTrait,
    source_match: &match_entity::Model,
) -> Result<ThirdPlaceResolution, AppError> {
    let Some(final_match_id) = source_match.next_match_id else {
        return Ok(ThirdPlaceResolution::NotSemifinal);
    };
    let Some(source_slot_value) = source_match.next_match_slot.as_deref() else {
        return Err(topology_error(
            source_match.id,
            "match has a next match but no next-match slot",
        ));
    };
    let source_slot = NextMatchSlot::from_str(source_slot_value).map_err(|_| {
        topology_error(
            source_match.id,
            format!("invalid next-match slot '{source_slot_value}'"),
        )
    })?;

    let final_match = match_entity::Entity::find_by_id(final_match_id)
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::MatchNotFound(final_match_id))?;
    if final_match.next_match_id.is_some() {
        return Ok(ThirdPlaceResolution::NotSemifinal);
    }
    if final_match.tournament_id != source_match.tournament_id {
        return Err(topology_error(
            source_match.id,
            "match wiring crosses tournament boundaries",
        ));
    }

    let source_round = round::Entity::find_by_id(source_match.round_id)
        .filter(round::Column::DeletedAt.is_null())
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?;
    let final_round = round::Entity::find_by_id(final_match.round_id)
        .filter(round::Column::DeletedAt.is_null())
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?;
    let (source_round, final_round) = match (source_round, final_round) {
        (Some(source_round), Some(final_round)) => (source_round, final_round),
        _ => return Ok(ThirdPlaceResolution::NotSemifinal),
    };
    if source_round.phase_id != final_round.phase_id {
        return Err(topology_error(
            source_match.id,
            "match wiring crosses phase boundaries",
        ));
    }

    let rounds = round::Entity::find()
        .filter(round::Column::PhaseId.eq(source_round.phase_id))
        .filter(round::Column::DeletedAt.is_null())
        .all(connection)
        .await
        .map_err(AppError::from_db_err)?;
    let round_ids = rounds.iter().map(|round| round.id).collect::<Vec<_>>();
    let phase_matches = match_entity::Entity::find()
        .filter(match_entity::Column::RoundId.is_in(round_ids))
        .all(connection)
        .await
        .map_err(AppError::from_db_err)?;

    let incoming_targets = phase_matches
        .iter()
        .filter_map(|match_| match_.next_match_id)
        .collect::<HashSet<_>>();
    let mut matches_by_round: HashMap<Uuid, Vec<match_entity::Model>> = HashMap::new();
    for match_ in phase_matches.iter() {
        matches_by_round
            .entry(match_.round_id)
            .or_default()
            .push(match_.clone());
    }

    let final_round_matches = matches_by_round
        .get(&final_round.id)
        .cloned()
        .unwrap_or_default();
    if final_round_matches.len() != 1 || final_round_matches[0].id != final_match.id {
        return Ok(ThirdPlaceResolution::NotSemifinal);
    }

    let semifinal_matches = matches_by_round
        .get(&source_round.id)
        .cloned()
        .unwrap_or_default();
    if semifinal_matches.len() != 2
        || !semifinal_matches
            .iter()
            .any(|match_| match_.id == source_match.id)
    {
        return Ok(ThirdPlaceResolution::NotSemifinal);
    }

    let mut saw_pair_a = false;
    let mut saw_pair_b = false;
    for semifinal in &semifinal_matches {
        if semifinal.next_match_id != Some(final_match_id) {
            return Ok(ThirdPlaceResolution::NotSemifinal);
        }
        let Some(slot_value) = semifinal.next_match_slot.as_deref() else {
            return Ok(ThirdPlaceResolution::NotSemifinal);
        };
        let Ok(slot) = NextMatchSlot::from_str(slot_value) else {
            return Ok(ThirdPlaceResolution::NotSemifinal);
        };
        match slot {
            NextMatchSlot::PairA => {
                if saw_pair_a {
                    return Ok(ThirdPlaceResolution::NotSemifinal);
                }
                saw_pair_a = true;
            }
            NextMatchSlot::PairB => {
                if saw_pair_b {
                    return Ok(ThirdPlaceResolution::NotSemifinal);
                }
                saw_pair_b = true;
            }
        }
    }
    if !saw_pair_a || !saw_pair_b {
        return Ok(ThirdPlaceResolution::NotSemifinal);
    }

    let semifinal_ids = semifinal_matches
        .iter()
        .map(|match_| match_.id)
        .collect::<HashSet<_>>();
    let final_feeders = phase_matches
        .iter()
        .filter(|match_| match_.next_match_id == Some(final_match_id))
        .collect::<Vec<_>>();
    if final_feeders.len() != 2
        || final_feeders
            .iter()
            .any(|match_| !semifinal_ids.contains(&match_.id))
    {
        return Err(topology_error(
            source_match.id,
            "championship final has ambiguous feeder topology",
        ));
    }

    let mut candidates = Vec::new();
    for candidate_round in rounds.iter().filter(|candidate| {
        candidate.id != source_round.id
            && candidate.id != final_round.id
            && candidate.sequence > final_round.sequence
    }) {
        let round_matches = matches_by_round
            .get(&candidate_round.id)
            .cloned()
            .unwrap_or_default();
        if round_matches.len() != 1 {
            continue;
        }
        let candidate_match = &round_matches[0];
        if candidate_match.next_match_id.is_some() || incoming_targets.contains(&candidate_match.id)
        {
            continue;
        }
        candidates.push((candidate_round.clone(), candidate_match.clone()));
    }

    match candidates.len() {
        0 => Ok(ThirdPlaceResolution::NotConfigured),
        1 => {
            let (third_place_round, third_place_match) = candidates.remove(0);
            Ok(ThirdPlaceResolution::Route(ThirdPlaceRoute {
                final_match_id,
                third_place_match_id: third_place_match.id,
                third_place_round_id: third_place_round.id,
                slot: source_slot,
            }))
        }
        _ => Err(topology_error(
            source_match.id,
            "multiple topology-derived third-place matches exist",
        )),
    }
}

/// Write a semifinal loser into the deterministic third-place slot without overwriting
/// another participant or mutating a match that has already progressed. Legacy `created`
/// shells are accepted and become `pending` once both slots are filled.
pub(crate) async fn write_third_place_loser(
    connection: &impl ConnectionTrait,
    route: &ThirdPlaceRoute,
    loser_id: Uuid,
) -> Result<match_entity::Model, AppError> {
    let third_place_match = match_entity::Entity::find_by_id(route.third_place_match_id)
        .lock_exclusive()
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::MatchNotFound(route.third_place_match_id))?;

    ensure_third_place_match_not_progressed(route, &third_place_match)?;

    let target_slot = slot_value(&third_place_match, &route.slot);
    if target_slot == Some(loser_id) {
        let refreshed = refresh_denormalized_model(connection, third_place_match).await?;
        return activate_created_shell_if_both_slots_filled(connection, refreshed).await;
    }
    if target_slot.is_some() {
        return Err(route_lifecycle_conflict(
            route,
            third_place_match.id,
            "deterministic third-place slot is already occupied",
        ));
    }

    let sibling_slot = match route.slot {
        NextMatchSlot::PairA => NextMatchSlot::PairB,
        NextMatchSlot::PairB => NextMatchSlot::PairA,
    };
    if slot_value(&third_place_match, &sibling_slot) == Some(loser_id) {
        return Err(route_lifecycle_conflict(
            route,
            third_place_match.id,
            "loser is already present in the sibling third-place slot",
        ));
    }

    let mut active = match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(third_place_match.id),
        updated_at: Set(chrono::Utc::now().into()),
        ..Default::default()
    };
    match route.slot {
        NextMatchSlot::PairA => active.pair_a_id = Set(Some(loser_id)),
        NextMatchSlot::PairB => active.pair_b_id = Set(Some(loser_id)),
    }

    let result = active
        .update(connection)
        .await
        .map_err(AppError::from_db_err)?;
    let refreshed = refresh_denormalized_model(connection, result).await?;
    activate_created_shell_if_both_slots_filled(connection, refreshed).await
}

/// Clear the deterministic third-place slot for a reversed semifinal loser.
///
/// The operation is deliberately conservative: it is a no-op when the slot is
/// already empty, and it rejects rather than removing an unrelated occupant or
/// rewriting a third-place match that has already progressed. Besides the
/// reversed loser, either participant from the source semifinal is accepted so
/// correction and reset retries can repair a participant stranded by a prior
/// partial failure. Legacy `created` shells remain clearable so reversal does
/// not strand a routed occupant.
pub(crate) async fn clear_third_place_loser(
    connection: &impl ConnectionTrait,
    route: &ThirdPlaceRoute,
    loser_id: Uuid,
    source_match: &match_entity::Model,
) -> Result<match_entity::Model, AppError> {
    let third_place_match = match_entity::Entity::find_by_id(route.third_place_match_id)
        .lock_exclusive()
        .one(connection)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::MatchNotFound(route.third_place_match_id))?;

    ensure_third_place_match_not_progressed(route, &third_place_match)?;

    match slot_value(&third_place_match, &route.slot) {
        None => return refresh_denormalized_model(connection, third_place_match).await,
        Some(occupant) => {
            let source_participants = [source_match.pair_a_id, source_match.pair_b_id];
            let reversible_occupant =
                occupant == loser_id || source_participants.contains(&Some(occupant));
            if !reversible_occupant {
                return Err(route_lifecycle_conflict(
                    route,
                    third_place_match.id,
                    "deterministic third-place slot contains an unexpected occupant",
                ));
            }
        }
    }

    let mut active = match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(third_place_match.id),
        updated_at: Set(chrono::Utc::now().into()),
        ..Default::default()
    };
    match route.slot {
        NextMatchSlot::PairA => active.pair_a_id = Set(None),
        NextMatchSlot::PairB => active.pair_b_id = Set(None),
    }

    let result = active
        .update(connection)
        .await
        .map_err(AppError::from_db_err)?;
    refresh_denormalized_model(connection, result).await
}
