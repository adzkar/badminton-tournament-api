use chrono::{DateTime, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, Set,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use uuid::Uuid;

use crate::domain::models::match_model::{MatchStatus, NextMatchSlot};
use crate::domain::repositories::match_repository::{CorrectScoreContext, CorrectScoreParams};
use crate::error::AppError;
use crate::infrastructure::database::entities::{r#match as match_entity, second_place_ranking};
use crate::infrastructure::database::group_standing_tx::recompute_group_standings_in_txn;
use crate::infrastructure::database::match_denormalized::refresh_denormalized_model;
use crate::infrastructure::database::match_lifecycle::{
    advance_winner_guarded_in_txn, lock_matches_in_order, slot_value,
};
use crate::infrastructure::database::match_third_place::{
    resolve_third_place_route, write_third_place_loser, ThirdPlaceResolution, ThirdPlaceRoute,
};

static CORRECTION_ATTEMPTS: AtomicU64 = AtomicU64::new(0);
static CORRECTION_SUCCESSES: AtomicU64 = AtomicU64::new(0);
static CORRECTION_REJECTIONS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DependencyKind {
    Winner,
    Loser,
}

#[derive(Clone)]
struct DependencyEdge {
    feeder_match_id: Uuid,
    target_match_id: Uuid,
    slot: NextMatchSlot,
    kind: DependencyKind,
    third_place_route: Option<ThirdPlaceRoute>,
}

struct DependencyGraph {
    depths: HashMap<Uuid, usize>,
    edges: Vec<DependencyEdge>,
}

pub(crate) struct CorrectionOutcome {
    corrected_match: match_entity::Model,
    affected_match_ids: Vec<Uuid>,
    reset_actions: Vec<String>,
    reset_match_count: usize,
    terminal_reset_count: usize,
    invalidated_second_place_count: usize,
    old_winner_id: Uuid,
    old_loser_id: Uuid,
    old_winner_score: Option<i16>,
    old_loser_score: Option<i16>,
    old_shuttles_used: Option<i16>,
    old_status: String,
    old_started_at: Option<sea_orm::prelude::DateTimeWithTimeZone>,
    old_completed_at: Option<sea_orm::prelude::DateTimeWithTimeZone>,
}

impl CorrectionOutcome {
    pub(crate) fn corrected_match(&self) -> &match_entity::Model {
        &self.corrected_match
    }

    pub(crate) fn manual_prize_review_required(&self) -> bool {
        manual_prize_review_required(
            self.terminal_reset_count,
            self.corrected_match.next_match_id,
        )
    }
}

pub(crate) struct CorrectionAudit {
    match_id: Uuid,
    params: CorrectScoreParams,
    context: CorrectScoreContext,
    occurred_at: DateTime<Utc>,
    attempts: u64,
}

impl CorrectionAudit {
    pub(crate) fn new(
        match_id: Uuid,
        params: &CorrectScoreParams,
        context: CorrectScoreContext,
    ) -> Self {
        Self {
            match_id,
            params: params.clone(),
            context,
            occurred_at: Utc::now(),
            attempts: CORRECTION_ATTEMPTS.fetch_add(1, Ordering::Relaxed) + 1,
        }
    }

    pub(crate) fn log_success(&self, outcome: &CorrectionOutcome) {
        let successes = CORRECTION_SUCCESSES.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::info!(
            target: "match_correction",
            event = "match_score_correction",
            match_id = %self.match_id,
            actor = ?self.context.corrected_by,
            occurred_at = %self.occurred_at,
            invariant_rejection = false,
            old_winner_id = %outcome.old_winner_id,
            old_loser_id = %outcome.old_loser_id,
            old_winner_score = ?outcome.old_winner_score,
            old_loser_score = ?outcome.old_loser_score,
            old_shuttles_used = ?outcome.old_shuttles_used,
            old_status = %outcome.old_status,
            old_started_at = ?outcome.old_started_at,
            old_completed_at = ?outcome.old_completed_at,
            new_winner_id = %self.params.winner_id,
            new_winner_score = self.params.winner_score,
            new_loser_score = self.params.loser_score,
            new_shuttles_used = ?outcome.corrected_match.shuttles_used,
            affected_match_ids = ?outcome.affected_match_ids,
            reset_actions = ?outcome.reset_actions,
            reset_match_count = outcome.reset_match_count,
            terminal_reset_count = outcome.terminal_reset_count,
            manual_prize_review_required = outcome.manual_prize_review_required(),
            invalidated_second_place_count = outcome.invalidated_second_place_count,
            correction_attempts = self.attempts,
            correction_successes = successes,
        );
    }

    pub(crate) fn log_correction_rejection(&self, error: &AppError) {
        self.log_rejection(error, true, "correction");
    }

    pub(crate) fn log_commit_failure(&self, error: &AppError) {
        self.log_rejection(error, false, "commit");
    }

    fn log_rejection(
        &self,
        error: &AppError,
        invariant_rejection: bool,
        failure_stage: &'static str,
    ) {
        let rejections = CORRECTION_REJECTIONS.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::warn!(
            target: "match_correction",
            event = "match_score_correction_rejected",
            match_id = %self.match_id,
            actor = ?self.context.corrected_by,
            occurred_at = %self.occurred_at,
            invariant_rejection = invariant_rejection,
            failure_stage = failure_stage,
            new_winner_id = %self.params.winner_id,
            new_winner_score = self.params.winner_score,
            new_loser_score = self.params.loser_score,
            rejection_reason = %error,
            correction_attempts = self.attempts,
            correction_rejections = rejections,
        );
    }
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

fn has_result_state(match_: &match_entity::Model) -> bool {
    !matches!(match_.status.as_str(), "pending" | "created")
        || match_.winner_id.is_some()
        || match_.loser_id.is_some()
        || match_.winner_score.is_some()
        || match_.loser_score.is_some()
        || match_.started_at.is_some()
        || match_.completed_at.is_some()
        || match_.walkover_reason.is_some()
}

fn manual_prize_review_required(
    terminal_reset_count: usize,
    corrected_next_match_id: Option<Uuid>,
) -> bool {
    terminal_reset_count > 0 || corrected_next_match_id.is_none()
}

async fn load_match(
    txn: &DatabaseTransaction,
    match_id: Uuid,
) -> Result<match_entity::Model, AppError> {
    match_entity::Entity::find_by_id(match_id)
        .one(txn)
        .await
        .map_err(AppError::from_db_err)?
        .ok_or(AppError::MatchNotFound(match_id))
}

fn parse_next_slot(match_: &match_entity::Model) -> Result<NextMatchSlot, AppError> {
    let Some(slot_value) = match_.next_match_slot.as_deref() else {
        return Err(topology_error(
            match_.id,
            "match has a next match but no next-match slot",
        ));
    };
    NextMatchSlot::from_str(slot_value)
        .map_err(|_| topology_error(match_.id, format!("invalid next-match slot '{slot_value}'")))
}

/// Build the transitive downstream graph from winner wiring and topology-derived third-place edges.
async fn build_dependency_graph(
    txn: &DatabaseTransaction,
    source_match: &match_entity::Model,
) -> Result<DependencyGraph, AppError> {
    let mut nodes = HashMap::new();
    let mut depths = HashMap::new();
    let mut queue = VecDeque::new();
    let mut edges = Vec::new();
    nodes.insert(source_match.id, source_match.clone());
    depths.insert(source_match.id, 0usize);
    queue.push_back(source_match.id);

    while let Some(feeder_id) = queue.pop_front() {
        let feeder = nodes
            .get(&feeder_id)
            .expect("queued dependency graph node must be present")
            .clone();
        let feeder_depth = depths[&feeder_id];
        let mut discovered = Vec::new();

        if let Some(next_match_id) = feeder.next_match_id {
            discovered.push((
                next_match_id,
                parse_next_slot(&feeder)?,
                DependencyKind::Winner,
                None,
            ));
        }
        if let ThirdPlaceResolution::Route(route) = resolve_third_place_route(txn, &feeder).await? {
            discovered.push((
                route.third_place_match_id,
                route.slot.clone(),
                DependencyKind::Loser,
                Some(route),
            ));
        }

        for (target_match_id, slot, kind, third_place_route) in discovered {
            if depths.contains_key(&target_match_id) {
                return Err(topology_error(
                    source_match.id,
                    "downstream dependency graph contains a cycle or converging feeder effects",
                ));
            }
            let target = load_match(txn, target_match_id).await?;
            if target.tournament_id != source_match.tournament_id {
                return Err(topology_error(
                    source_match.id,
                    "downstream dependency graph crosses tournament boundaries",
                ));
            }
            nodes.insert(target_match_id, target);
            depths.insert(target_match_id, feeder_depth + 1);
            queue.push_back(target_match_id);
            edges.push(DependencyEdge {
                feeder_match_id: feeder_id,
                target_match_id,
                slot,
                kind,
                third_place_route,
            });
        }
    }

    Ok(DependencyGraph { depths, edges })
}

async fn validate_locked_graph(
    txn: &DatabaseTransaction,
    graph: &DependencyGraph,
    locked_matches: &HashMap<Uuid, match_entity::Model>,
    source_match_id: Uuid,
) -> Result<(), AppError> {
    for edge in &graph.edges {
        let feeder = locked_matches
            .get(&edge.feeder_match_id)
            .expect("locked graph feeder must exist");
        match edge.kind {
            DependencyKind::Winner => {
                if feeder.next_match_id != Some(edge.target_match_id)
                    || feeder.next_match_slot.as_deref() != Some(edge.slot.as_str())
                {
                    return Err(lifecycle_conflict(
                        source_match_id,
                        "downstream bracket wiring changed while correction locks were acquired",
                    ));
                }
            }
            DependencyKind::Loser => {
                let resolution = resolve_third_place_route(txn, feeder).await?;
                let still_valid = match (&resolution, &edge.third_place_route) {
                    (ThirdPlaceResolution::Route(current), Some(original)) => {
                        current.third_place_match_id == edge.target_match_id
                            && current.slot.as_str() == edge.slot.as_str()
                            && current.final_match_id == original.final_match_id
                            && current.third_place_round_id == original.third_place_round_id
                    }
                    _ => false,
                };
                if !still_valid {
                    return Err(lifecycle_conflict(
                        source_match_id,
                        "third-place topology changed while correction locks were acquired",
                    ));
                }
            }
        }
    }
    Ok(())
}

fn dependency_participant(feeder: &match_entity::Model, kind: DependencyKind) -> Option<Uuid> {
    match kind {
        DependencyKind::Winner => feeder.winner_id,
        DependencyKind::Loser => feeder.loser_id,
    }
}

fn inconsistent_dependency_error(
    target: &match_entity::Model,
    edge: &DependencyEdge,
    expected: Option<Uuid>,
    occupant: Option<Uuid>,
) -> AppError {
    lifecycle_conflict(
        target.id,
        format!(
            "cannot safely reverse {} slot {}: feeder effect is {:?}, slot occupant is {:?}",
            edge.kind.as_str(),
            edge.slot.as_str(),
            expected,
            occupant
        ),
    )
}

impl DependencyKind {
    fn as_str(&self) -> &'static str {
        match self {
            DependencyKind::Winner => "winner",
            DependencyKind::Loser => "loser",
        }
    }
}

fn plan_dependency_resets(
    graph: &DependencyGraph,
    locked_matches: &HashMap<Uuid, match_entity::Model>,
) -> Result<Vec<DependencyEdge>, AppError> {
    let mut ordered_edges = graph.edges.clone();
    ordered_edges.sort_by(|left, right| {
        graph.depths[&right.target_match_id]
            .cmp(&graph.depths[&left.target_match_id])
            .then_with(|| left.target_match_id.cmp(&right.target_match_id))
    });

    let mut target_ids = HashSet::new();
    let mut resets = Vec::new();
    for edge in ordered_edges {
        if !target_ids.insert(edge.target_match_id) {
            return Err(topology_error(
                edge.target_match_id,
                "multiple reversed feeder effects target the same downstream match",
            ));
        }
        let feeder = locked_matches
            .get(&edge.feeder_match_id)
            .expect("locked dependency feeder must exist");
        let target = locked_matches
            .get(&edge.target_match_id)
            .expect("locked dependency target must exist");
        let expected = dependency_participant(feeder, edge.kind);
        let occupant = slot_value(target, &edge.slot);

        match (expected, occupant) {
            (Some(expected_id), Some(occupant_id)) if expected_id == occupant_id => {
                resets.push(edge);
            }
            (Some(_), None) if !has_result_state(target) => {
                // A prior partial/legacy write may already have removed the participant. Treat the
                // reversal step as idempotent, but still normalize and refresh this dependent match.
                resets.push(edge);
            }
            (None, None) if !has_result_state(target) => {}
            _ => {
                return Err(inconsistent_dependency_error(
                    target, &edge, expected, occupant,
                ))
            }
        }
    }
    Ok(resets)
}

async fn reset_dependent_match_in_txn(
    txn: &DatabaseTransaction,
    edge: &DependencyEdge,
) -> Result<(), AppError> {
    let mut active = match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(edge.target_match_id),
        winner_id: Set(None),
        loser_id: Set(None),
        winner_score: Set(None),
        loser_score: Set(None),
        started_at: Set(None),
        completed_at: Set(None),
        status: Set(MatchStatus::Pending.as_str().to_string()),
        walkover_reason: Set(None),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    };
    match &edge.slot {
        NextMatchSlot::PairA => active.pair_a_id = Set(None),
        NextMatchSlot::PairB => active.pair_b_id = Set(None),
    }
    let reset = active.update(txn).await.map_err(AppError::from_db_err)?;
    refresh_denormalized_model(txn, reset).await?;
    Ok(())
}

async fn invalidate_second_place_rankings_in_txn(
    txn: &DatabaseTransaction,
    tournament_id: Uuid,
) -> Result<usize, AppError> {
    let rankings = second_place_ranking::Entity::find()
        .filter(second_place_ranking::Column::TournamentId.eq(tournament_id))
        .order_by_asc(second_place_ranking::Column::Id)
        .lock_exclusive()
        .all(txn)
        .await
        .map_err(AppError::from_db_err)?;

    let mut invalidated = 0usize;
    for ranking in rankings {
        if ranking.rank.is_none() && ranking.advancement.is_none() {
            continue;
        }
        second_place_ranking::ActiveModel {
            id: sea_orm::ActiveValue::Unchanged(ranking.id),
            rank: Set(None),
            advancement: Set(None),
            updated_at: Set(Utc::now().into()),
            ..Default::default()
        }
        .update(txn)
        .await
        .map_err(AppError::from_db_err)?;
        invalidated += 1;
    }
    Ok(invalidated)
}

async fn correct_score_inner(
    txn: &DatabaseTransaction,
    id: Uuid,
    params: &CorrectScoreParams,
    context: CorrectScoreContext,
) -> Result<CorrectionOutcome, AppError> {
    let unlocked_source = load_match(txn, id).await?;
    let graph = build_dependency_graph(txn, &unlocked_source).await?;
    let match_ids = graph.depths.keys().copied().collect::<Vec<_>>();
    let locked_matches = lock_matches_in_order(txn, match_ids).await?;
    validate_locked_graph(txn, &graph, &locked_matches, id).await?;

    let source = locked_matches
        .get(&id)
        .expect("source match must be present in correction lock set");
    if source.status != MatchStatus::Completed.as_str() {
        return Err(lifecycle_conflict(
            id,
            format!(
                "cannot correct a match in status {}; only completed matches are reversible",
                source.status
            ),
        ));
    }
    if source.pair_a_id.is_none() || source.pair_b_id.is_none() {
        return Err(lifecycle_conflict(
            id,
            "cannot correct a match without both participant slots",
        ));
    }
    let new_loser_id = if source.pair_a_id == Some(params.winner_id) {
        source.pair_b_id
    } else if source.pair_b_id == Some(params.winner_id) {
        source.pair_a_id
    } else {
        return Err(AppError::BadRequest(
            "Winner must be one of the pairs in this match".to_string(),
        ));
    };
    let Some(new_loser_id) = new_loser_id else {
        return Err(lifecycle_conflict(
            id,
            "cannot correct a match without a loser participant",
        ));
    };
    let (Some(old_winner_id), Some(old_loser_id)) = (source.winner_id, source.loser_id) else {
        return Err(lifecycle_conflict(
            id,
            "completed match is missing its recorded winner or loser",
        ));
    };

    let resets = plan_dependency_resets(&graph, &locked_matches)?;
    let mut affected_match_ids = graph
        .depths
        .keys()
        .copied()
        .filter(|match_id| *match_id != id)
        .collect::<Vec<_>>();
    affected_match_ids.sort_unstable();
    let terminal_reset_count = resets
        .iter()
        .filter(|edge| {
            locked_matches
                .get(&edge.target_match_id)
                .is_some_and(|target| target.next_match_id.is_none())
        })
        .count();
    let reset_actions = resets
        .iter()
        .map(|edge| {
            format!(
                "reset {} slot {} from {} {}",
                edge.target_match_id,
                edge.slot.as_str(),
                edge.kind.as_str(),
                edge.feeder_match_id
            )
        })
        .collect::<Vec<_>>();

    // Validation is complete. Reverse leaves first so progressed downstream state is removed before
    // the feeder participants that caused it are replaced.
    for edge in &resets {
        reset_dependent_match_in_txn(txn, edge).await?;
    }

    let mut corrected_active = match_entity::ActiveModel {
        id: sea_orm::ActiveValue::Unchanged(id),
        winner_id: Set(Some(params.winner_id)),
        loser_id: Set(Some(new_loser_id)),
        winner_score: Set(Some(params.winner_score)),
        loser_score: Set(Some(params.loser_score)),
        updated_at: Set(Utc::now().into()),
        ..Default::default()
    };
    if let Some(shuttles_used) = params.shuttles_used {
        corrected_active.shuttles_used = Set(Some(shuttles_used));
    }
    corrected_active
        .update(txn)
        .await
        .map_err(AppError::from_db_err)?;
    let corrected_match = load_match(txn, id).await?;

    advance_winner_guarded_in_txn(txn, &corrected_match, params.winner_id).await?;
    if let Some(edge) = graph
        .edges
        .iter()
        .find(|edge| edge.feeder_match_id == id && edge.kind == DependencyKind::Loser)
    {
        let route = edge
            .third_place_route
            .as_ref()
            .expect("loser dependency edge must carry third-place route metadata");
        write_third_place_loser(txn, route, new_loser_id).await?;
    }

    let mut invalidated_second_place_count = 0usize;
    if let Some(group_id) = context.standing_group_id {
        recompute_group_standings_in_txn(txn, group_id).await?;
        invalidated_second_place_count =
            invalidate_second_place_rankings_in_txn(txn, source.tournament_id).await?;
    }

    Ok(CorrectionOutcome {
        corrected_match,
        affected_match_ids,
        reset_actions,
        reset_match_count: resets.len(),
        terminal_reset_count,
        invalidated_second_place_count,
        old_winner_id,
        old_loser_id,
        old_winner_score: source.winner_score,
        old_loser_score: source.loser_score,
        old_shuttles_used: source.shuttles_used,
        old_status: source.status.clone(),
        old_started_at: source.started_at,
        old_completed_at: source.completed_at,
    })
}

/// Correct a completed match through full transactional reversal and reapplication.
pub(crate) async fn correct_score_in_txn(
    txn: &DatabaseTransaction,
    id: Uuid,
    params: &CorrectScoreParams,
    context: CorrectScoreContext,
) -> Result<CorrectionOutcome, AppError> {
    correct_score_inner(txn, id, params, context).await
}

#[cfg(test)]
mod tests {
    use super::{
        manual_prize_review_required, CorrectionAudit, CORRECTION_REJECTIONS, CORRECTION_SUCCESSES,
    };
    use crate::domain::repositories::match_repository::{CorrectScoreContext, CorrectScoreParams};
    use crate::error::AppError;
    use std::sync::atomic::Ordering;
    use uuid::Uuid;

    #[test]
    fn manual_prize_review_covers_terminal_corrections_and_terminal_resets() {
        let downstream_match_id = Uuid::new_v4();

        assert!(manual_prize_review_required(0, None));
        assert!(manual_prize_review_required(1, Some(downstream_match_id)));
        assert!(!manual_prize_review_required(0, Some(downstream_match_id)));
    }

    #[test]
    fn commit_failure_is_rejected_without_a_success() {
        let params = CorrectScoreParams {
            winner_id: Uuid::new_v4(),
            winner_score: 21,
            loser_score: 18,
            shuttles_used: Some(1),
        };
        let audit = CorrectionAudit::new(
            Uuid::new_v4(),
            &params,
            CorrectScoreContext {
                standing_group_id: None,
                corrected_by: None,
            },
        );
        let successes_before = CORRECTION_SUCCESSES.load(Ordering::Relaxed);
        let rejections_before = CORRECTION_REJECTIONS.load(Ordering::Relaxed);

        audit.log_commit_failure(&AppError::Database);

        assert_eq!(
            CORRECTION_SUCCESSES.load(Ordering::Relaxed),
            successes_before
        );
        assert_eq!(
            CORRECTION_REJECTIONS.load(Ordering::Relaxed),
            rejections_before + 1,
        );
    }
}
