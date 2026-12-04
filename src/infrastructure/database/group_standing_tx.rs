use sea_orm::{ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter};
use std::collections::HashSet;
use uuid::Uuid;

use crate::domain::models::group_standing::TiebreakMethod;
use crate::domain::repositories::group_standing_repository::{
    MatchStandingResult, StandingPositionUpdate,
};
use crate::error::AppError;
use crate::infrastructure::database::entities::{
    group_members, group_standing, groups, phase, player_pairs, r#match as match_entity, round,
};
use crate::infrastructure::database::sea_group_standing_repository::SeaGroupStandingRepository;

/// Apply one group-stage result and recalculate positions inside a caller-owned transaction.
pub(crate) async fn apply_group_match_result_in_txn(
    connection: &impl ConnectionTrait,
    result: MatchStandingResult,
) -> Result<(), AppError> {
    let group_id = result.group_id;
    SeaGroupStandingRepository::lock_group_for_update(connection, group_id).await?;
    let member_pair_ids = group_members::Entity::find()
        .filter(group_members::Column::GroupId.eq(group_id))
        .filter(
            group_members::Column::PairId.is_in(vec![result.winner_pair_id, result.loser_pair_id]),
        )
        .all(connection)
        .await
        .map_err(AppError::from_db_err)?
        .into_iter()
        .map(|member| member.pair_id)
        .collect::<HashSet<_>>();
    if !member_pair_ids.contains(&result.winner_pair_id)
        || !member_pair_ids.contains(&result.loser_pair_id)
    {
        return Err(AppError::BadRequest(
            "match participants are not members of the same standings group".to_string(),
        ));
    }
    SeaGroupStandingRepository::apply_match_result_inner(connection, result, false).await?;
    calculate_positions_in_txn(connection, group_id).await
}

/// Recalculate visible standings positions inside a caller-owned transaction.
///
/// Head-to-head is used only for an exactly two-way tie when all available
/// group-stage matches between the pairs agree on the same winner. Mixed or
/// repeated head-to-head evidence remains conservative and falls back to the
/// documented arbitrary ordering; the broader deterministic head-to-head
/// contract is owned by #25.
pub(crate) async fn calculate_positions_in_txn(
    connection: &impl ConnectionTrait,
    group_id: Uuid,
) -> Result<(), AppError> {
    let all_standings = group_standing::Entity::find()
        .filter(group_standing::Column::GroupId.eq(group_id))
        .all(connection)
        .await
        .map_err(AppError::from_db_err)?;
    let pair_ids = all_standings
        .iter()
        .map(|standing| standing.pair_id)
        .collect::<Vec<_>>();
    let active_pair_ids = if pair_ids.is_empty() {
        HashSet::new()
    } else {
        player_pairs::Entity::find()
            .filter(player_pairs::Column::Id.is_in(pair_ids))
            .filter(player_pairs::Column::DeletedAt.is_null())
            .all(connection)
            .await
            .map_err(AppError::from_db_err)?
            .into_iter()
            .map(|pair| pair.id)
            .collect::<HashSet<_>>()
    };

    let mut standings = Vec::new();
    let mut position_updates = Vec::new();
    for standing in all_standings {
        if active_pair_ids.contains(&standing.pair_id) {
            standings.push(standing);
        } else if standing.position.is_some() || standing.tiebreak_method.is_some() {
            position_updates.push(StandingPositionUpdate {
                pair_id: standing.pair_id,
                position: None,
                tiebreak_method: None,
            });
        }
    }

    if !standings.is_empty() {
        standings.sort_by(|left, right| {
            right
                .wins
                .cmp(&left.wins)
                .then_with(|| right.pd.cmp(&left.pd))
                .then_with(|| right.pf.cmp(&left.pf))
        });

        let group = groups::Entity::find_by_id(group_id)
            .one(connection)
            .await
            .map_err(AppError::from_db_err)?
            .ok_or(AppError::GroupNotFound(group_id))?;
        let mut position = 1i16;
        let mut index = 0usize;
        while index < standings.len() {
            let current = &standings[index];
            let mut end = index + 1;
            while end < standings.len() {
                let next = &standings[end];
                if next.wins == current.wins && next.pd == current.pd && next.pf == current.pf {
                    end += 1;
                } else {
                    break;
                }
            }

            let mut tied_group = standings[index..end].to_vec();
            let tiebreak_method = if tied_group.len() == 2 {
                if let Some(winner_pair_id) = head_to_head_winner_in_txn(
                    connection,
                    group.tournament_id,
                    &tied_group[0].pair_id,
                    &tied_group[1].pair_id,
                )
                .await?
                {
                    tied_group.sort_by(|left, right| {
                        if left.pair_id == winner_pair_id {
                            std::cmp::Ordering::Less
                        } else if right.pair_id == winner_pair_id {
                            std::cmp::Ordering::Greater
                        } else {
                            std::cmp::Ordering::Equal
                        }
                    });
                    None
                } else {
                    Some(TiebreakMethod::Arbitrary)
                }
            } else if tied_group.len() > 1 {
                Some(TiebreakMethod::Arbitrary)
            } else {
                None
            };

            if tiebreak_method == Some(TiebreakMethod::Arbitrary) {
                tied_group.sort_by_key(|standing| standing.pair_id);
            }
            for standing in tied_group {
                position_updates.push(StandingPositionUpdate {
                    pair_id: standing.pair_id,
                    position: Some(position),
                    tiebreak_method: tiebreak_method.clone(),
                });
                position += 1;
            }
            index = end;
        }
    }

    for update in position_updates {
        SeaGroupStandingRepository::apply_position_update(connection, group_id, update).await?;
    }
    Ok(())
}

async fn head_to_head_winner_in_txn(
    connection: &impl ConnectionTrait,
    tournament_id: Uuid,
    pair_a_id: &Uuid,
    pair_b_id: &Uuid,
) -> Result<Option<Uuid>, AppError> {
    let group_phases = phase::Entity::find()
        .filter(phase::Column::TournamentId.eq(tournament_id))
        .filter(phase::Column::Type.eq("group"))
        .filter(phase::Column::DeletedAt.is_null())
        .all(connection)
        .await
        .map_err(AppError::from_db_err)?;
    let phase_ids = group_phases
        .iter()
        .map(|phase| phase.id)
        .collect::<Vec<_>>();
    if phase_ids.is_empty() {
        return Ok(None);
    }

    let rounds = round::Entity::find()
        .filter(round::Column::PhaseId.is_in(phase_ids))
        .filter(round::Column::DeletedAt.is_null())
        .all(connection)
        .await
        .map_err(AppError::from_db_err)?;
    let round_ids = rounds.iter().map(|round| round.id).collect::<HashSet<_>>();
    if round_ids.is_empty() {
        return Ok(None);
    }

    let pair_condition = Condition::any()
        .add(
            Condition::all()
                .add(match_entity::Column::PairAId.eq(*pair_a_id))
                .add(match_entity::Column::PairBId.eq(*pair_b_id)),
        )
        .add(
            Condition::all()
                .add(match_entity::Column::PairAId.eq(*pair_b_id))
                .add(match_entity::Column::PairBId.eq(*pair_a_id)),
        );
    let matches = match_entity::Entity::find()
        .filter(match_entity::Column::TournamentId.eq(tournament_id))
        .filter(match_entity::Column::Status.is_in(vec!["completed", "walkover"]))
        .filter(pair_condition)
        .all(connection)
        .await
        .map_err(AppError::from_db_err)?;

    let winners = matches
        .iter()
        .filter(|match_| round_ids.contains(&match_.round_id))
        .filter_map(|match_| match_.winner_id)
        .collect::<HashSet<_>>();
    if winners.len() == 1 {
        Ok(winners.iter().next().copied())
    } else {
        Ok(None)
    }
}
