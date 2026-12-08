# Match State Machine

This document is the authoritative inventory of the match lifecycle as currently implemented.
It deliberately separates three kinds of behavior:

- **Enforced now** — a service or repository guard currently rejects the invalid transition or input.
- **Legacy/accidental** — behavior that exists today but is not a complete correctness policy.
- **Decision-required/blocked** — behavior whose final semantics depend on an explicit decision gate or a later workstream.

Completion and walkover are transactional lifecycle operations: when third-place topology is valid,
their source-row result, winner advancement, deterministic third-place routing, denormalized
participant snapshots, and eligible group-standing updates are written in one database transaction
using row locks and conditional status transitions. Malformed or ambiguous third-place route
resolution is an explicit deferred exception: the core result, advancement, snapshots, and standings
can commit without third-place routing before the topology conflict is returned. Winner-advancement
wiring failures are not part of that exception. Score correction is also transactional and uses the
full reversal workflow documented below. Start is a locked, conditional transition. Other lifecycle
operations — including seeding and reset — are not end-to-end transactional reversal workflows. Reset
is atomic for its limited effects; its limitations remain documented explicitly below.

## Status meanings

| Status | Current meaning |
| --- | --- |
| `pending` | Canonical state for a new match row. It covers both an unseeded bracket shell and a fully seeded match that is ready to start; readiness is determined by `pair_a_id` and `pair_b_id`, not by a separate state. |
| `created` | Legacy state. Older code could produce it when unseeding a pending match. New match creation, bracket generation, and unseeding now use/retain `pending`; no current write path intentionally creates `created`. Legacy rows may still exist and can return to `pending` when both slots are seeded. |
| `ongoing` | The match has been started. `started_at` is set. |
| `completed` | The match has a normal recorded result. It is terminal for ordinary mutations except `correct-score`. |
| `walkover` | The match has a recorded walkover result. It is terminal for ordinary mutations; whether correction is ever allowed is DG-17. |

Matches are never deleted. Correction and reversal workflows may update match rows and downstream
state, but they must not create or delete match rows.

## Transition inventory

| Current state | Trigger | Target state | Current behavior and classification |
| --- | --- | --- | --- |
| — | manual create / bracket generation | `pending` | **Enforced now.** Shells and seeded matches enter `pending`; pair slots may be null. Creation validates tournament ownership of round, pairs, court, and next match. |
| `created` or `pending` | seed | usually `pending` | **Enforced now.** Pair references must belong to the match tournament. When both slots are filled the repository writes `pending`, which also repairs legacy `created` rows. Seeding one slot does not make the match startable. |
| `ongoing` | seed | `pending` if both slots filled | **Legacy/accidental.** The service does not currently reject re-seeding an ongoing match, so pair composition can be changed mid-match. This is not a validated final policy. |
| `completed` / `walkover` | seed | — | **Enforced now.** Rejected as terminal-state mutation. |
| `created` or `pending` | unseed one slot | same state | **Enforced now.** The selected slot is cleared. `pending` remains `pending` even when the match becomes partially or fully unseeded; legacy `created` rows remain `created`. |
| `ongoing` / `completed` / `walkover` | unseed one slot | — | **Enforced now.** Rejected. |
| `pending` | start | `ongoing` | **Enforced now.** Both pair slots must be filled. Sets `started_at`. Start locks the row, applies the conditional status transition, and writes `started_at` in one transaction, re-checking both slots under the lock. A losing or non-`pending` start is rejected without writing. |
| `ongoing` | complete | `completed` | **Enforced now.** Both pair slots must be filled, winner must be one of those pairs and belong to the tournament, and scores must pass the conservative invariant below. When third-place topology is valid, the source result, winner advancement, deterministic semifinal-loser routing, participant snapshots, and eligible group-standing updates commit or roll back together. Downstream writes treat a wired slot already containing the advancing winner as an idempotent no-op; other occupied slots and non-`pending` downstream matches reject. Malformed or ambiguous third-place route resolution follows the deferred exception documented below. |
| `pending` or `ongoing` | walkover | `walkover` | **Currently enforced, provisional under DG-16.** Both pair slots must be filled, winner must be one of those pairs and belong to the tournament, and a non-blank `walkover_reason` is required. It uses the same transactional advancement/routing/standings contract as completion, including the deferred route-resolution exception. Whether walkover from `pending` remains legal is unresolved. An optional non-negative `shuttles_used` is stored; when omitted, the stored value is kept (ADR-0011). |
| `completed` | correct-score | `completed` | **Enforced now.** Scores must pass the conservative invariant below. Correction reverses dependent downstream state, deterministic third-place placement, group standings, and generated second-place ranking decisions in one transaction before reapplying the corrected result. See the correction policy for exact invariants and observability. |
| `walkover` | correct-score | — | **Enforced now.** Rejected. Whether walkover correction should be allowed, and whether status remains `walkover`, is DG-17. |
| `created` / `ongoing` / `completed` / `walkover` | reset | `pending` | **Legacy/accidental and decision-required.** Reset clears result fields and timestamps on this row and removes a verified semifinal loser only from its deterministic third-place slot; both writes (including the third-place participant snapshot) commit or roll back in one transaction. When a third-place route exists, reset resolves it before locking and locks the source and third-place rows in ascending match-UUID order; the `pending` rejection and loser state are re-checked under those locks. It does not reverse winner advancement, downstream match progression, standings, rankings, or prize effects. Resetting a completed or walkover match can therefore corrupt downstream state. Correction, not reset, is the supported full-reversal workflow. |
| `pending` | reset | — | **Enforced now.** Rejected because there is no active result to reset. |
| `created` / `pending` / `ongoing` | update scheduling/config | unchanged | **Enforced now as currently implemented.** Court ownership is validated. Completed and walkover matches are rejected. Updating an ongoing match is currently allowed and should be treated as legacy behavior until lifecycle mutation policy is finalized. |
| `completed` / `walkover` | update scheduling/config | — | **Enforced now.** Rejected as terminal-state mutation. |
| any state | clear schedule | unchanged | **Currently implemented.** Clears `court_id` and `scheduled_at` without a status guard. Terminal-state scheduling semantics have not been tightened in WS-03.1. |
| downstream shell | winner advancement | unchanged `pending` | **Enforced now for completion/walkover.** The winner is written into the wired slot of a `pending` downstream match when that slot is empty. A wired slot already containing the advancing winner is an idempotent no-op success. A different occupant in the wired slot, winner duplication in the sibling slot when the wired slot is empty, and non-`pending` downstream matches reject the whole lifecycle transaction. Legacy `created` downstream rows are not automatically activated by normal completion. |

## Timestamp and result-field behavior

| Operation | `started_at` | `completed_at` | Result fields |
| --- | --- | --- | --- |
| create / bracket generation | `NULL` | `NULL` | winner, loser, scores, and walkover reason are `NULL` |
| seed / unseed | unchanged | unchanged | unchanged |
| start | set to current time | unchanged | unchanged |
| complete | unchanged | set to current time | winner, loser, and scores written; walkover reason remains `NULL` |
| walkover from `pending` | remains `NULL` | set to current time | winner, loser, symbolic scores, and reason written |
| walkover from `ongoing` | unchanged | set to current time | winner, loser, symbolic scores, and reason written |
| correct-score | unchanged | unchanged | winner, loser, scores, and optionally shuttles rewritten |
| reset | cleared to `NULL` | cleared to `NULL` | winner, loser, scores, and walkover reason cleared on this row only |

## Conservative score validation

The following minimum invariant is enforced at the service boundary for completion and correction,
and for the server-generated result values passed through the walkover service path:

- neither score may be negative;
- `winner_score` must be greater than `loser_score` (ties and inverted results are rejected).

This is intentionally not the final badminton scoring policy. DG-04 still owns target score, deuce,
cap, and the meaning of `points_to_win = NULL`. In particular, the schema documentation says `NULL`
means “decided at match time”, while the walkover handler currently falls back to 21. That conflict
is unresolved and must not be treated as a final contract.

Walkover scores are symbolic rather than evidence of normal gameplay. The implemented API computes
them server-side as `winner_score = points_to_win` (or the current fallback of 21 when null) and
`loser_score = 0`; clients cannot supply walkover scores. Final walkover scoring remains tied to
DG-04.

Completion, walkover, and correction reject a negative `shuttles_used`, and the database enforces the
same through `ck_match_numeric_values`. Shuttle cost is derived from it per [ADR-0011](adr/0011-keep-prize-placement-manual-and-derive-prize-money.md).

WS-02 enforces the unconditional numeric floor through `ck_match_numeric_values`: `winner_score` and
`loser_score` are nonnegative when present, `shuttles_used` is nonnegative when present, and
`points_to_win` is positive when present. Status-value and winner/loser score-ordering `CHECK`
constraints remain explicitly deferred until DG-04/DG-15 resolve the exact contract; no migration is
added in WS-03.1.

## Transactional completion and walkover side effects

Completion and walkover share one transactional orchestration path:

1. Static winner wiring and third-place topology are resolved, then the source, downstream, and
   third-place rows that may be written are locked in ascending match-UUID order. The locked source
   wiring and topology resolution are rechecked before any write; a mismatch between two valid
   resolutions rejects the operation rather than applying side effects from stale topology. A
   malformed or ambiguous resolution is not guessed and instead follows the deferred-topology
   exception below. This deterministic ordering serializes sibling feeders and duplicate lifecycle
   attempts without overwriting one another.
2. The source status is changed with the WS-02 conditional status-transition primitive. A lost or
   invalid transition is a typed lifecycle conflict rather than a silent overwrite.
3. Winner advancement requires the downstream match to remain `pending`. If the wired slot
   already contains the advancing winner, advancement is an idempotent no-op; otherwise the wired
   slot must be empty. A different occupant or winner duplication in the sibling slot rejects.
   The sibling slot is never overwritten. Third-place routing uses the conservative
   topology-derived slot contract documented below.
4. Group standings are updated only when the match's round belongs to an active `group` phase and
   both participants share a group. If the round or phase is missing or soft-deleted, completion
   and walkover still succeed but no standings update is applied. The standing deltas and position
   recalculation run inside the same transaction. Membership, integrity, and position errors
   propagate; they are not swallowed. A match merely involving two group members in a knockout or
   playoff phase does not update group standings.
5. Occupancy, lifecycle, standings, winner-advancement wiring, integrity, and valid-to-valid
   topology drift failures roll back the source result and all bracket/standings side effects
   together. Malformed or ambiguous third-place route resolution is the one deferred exception: the
   source result, winner advancement, snapshots, and eligible standings commit without third-place
   routing, then the topology conflict is returned so the caller knows repair is required.

`correct-score` uses the full correction-reversal contract documented below. Standalone `reset` does
not; it remains a limited legacy operation.

## Group-standing position ordering

Visible standings are ordered by wins descending, point differential descending, then points for
descending. Head-to-head is consulted only for an exact two-way tie, and only when both pairs are
members of the tied group. That lookup considers every completed or walkover match between the two
pairs in the same tournament whose round belongs to an active `group` phase; knockout and playoff
matches are never evidence. If all such matches have the same recorded winner, that winner ranks
ahead of the other tied pair. Missing, incomplete, or mixed head-to-head evidence does not select a
winner.

When head-to-head cannot select a winner, or when more than two pairs are tied, the ordering falls
back to ascending `pair_id` and is marked with `tiebreak_method = "arbitrary"`. This is deterministic
even when several group-stage matches exist; repeated unanimous evidence is used, while contradictory
evidence is treated conservatively rather than depending on database row ordering.

## Reference ownership and bracket-wiring validation

Current application-level ownership validation requires the following references to belong to the
same tournament as the match:

- the non-deleted round and its non-deleted parent phase, on create;
- `pair_a_id` and `pair_b_id` on create and seed;
- `court_id` on create and update;
- `next_match_id` on create;
- `winner_id` on complete, walkover, and correct-score.

Manual bracket wiring is also validated at creation time:

- `next_match_slot` must parse as `pair_a` or `pair_b`;
- `next_match_id` and `next_match_slot` must either both be present or both be null;
- group-phase matches must not have next-match wiring;
- in a knockout or playoff phase, the highest active round sequence is treated as the final round;
- matches in that final round must not have next-match wiring;
- matches in lower-sequence knockout/playoff rounds must have both wiring fields.

The highest-sequence rule is the conservative implementation convention used by bracket generation.
If multiple rounds share the maximum sequence, all of them are treated as final by manual-create
validation. Generated third-place rounds currently receive `max_sequence + 1`, so sequence-only
inference becomes especially ambiguous after a third-place match exists; manual additions in such a
phase should be avoided in favor of regenerated/verified bracket structure.

## Conservative third-place routing identity

Third-place routing does not use the user-editable round display name as semantic identity. Pending
DG-05's final schema decision, the implementation uses the following conservative topology-derived
invariant instead:

1. A semifinal is verified only when its match advances directly to a terminal championship match,
   both matches are in non-deleted rounds in the same phase, the championship round contains exactly
   that one terminal match, and the source round contains exactly two matches feeding that
   championship match through complementary `pair_a` and `pair_b` slots. Any additional feeder into
   the championship match makes the topology invalid and the operation fails rather than guessing.
2. A third-place match is the unique match satisfying all of these facts in the same phase: its
   non-deleted round is neither the semifinal nor championship round, its round sequence is later
   than the championship round's sequence, the round contains exactly one match, that match has no
   winner advancement wiring, and no other match in the phase advances a winner into it. Multiple
   candidates are ambiguous and fail loudly. If there is no candidate, the bracket is treated as
   not having a third-place match configured.
3. The semifinal's championship slot determines the loser's third-place slot: the semifinal feeding
   championship `pair_a` routes its loser to third-place `pair_a`, and the semifinal feeding
   championship `pair_b` routes its loser to third-place `pair_b`. Routing refuses to overwrite an
   occupied deterministic slot and never moves a loser into the sibling slot merely because it is
   empty. Legacy `created` third-place shells remain routable and become `pending` once both slots
   are filled, matching seed and winner-advancement repair behavior; `ongoing`, `completed`, and
   `walkover` third-place matches are already progressed and are refused.
4. Correction removes the prior loser from that same deterministic slot after the corrected source
   row and winner advancement have been applied, then re-routes the corrected loser there. Reset
   removes the prior loser before the source row is cleared, in the same transaction and with the
   source and third-place rows locked in ascending match-UUID order. Both preserve the sibling
   semifinal loser's slot. Because a deferred correction can fail after a loser-changing rewrite
   while the prior loser remains seated, correction and reset accept either source-semifinal
   participant — not only the row's current loser — as reversible in that slot. This keeps
   third-place state repairable through a lifecycle retry once the topology is corrected. Legacy
   `created` shells remain clearable so reversal does not strand a routed occupant; progressed
   third-place matches are refused rather than reversed. If the slot contains an unrelated
   occupant, the operation fails rather than treating unrelated bracket state as reversible.

Completion and walkover attempt topology resolution before mutating the source row so the
transaction can lock the correct rows. When resolution succeeds, the source result, winner
advancement, third-place routing, participant snapshots, and eligible standings commit or roll back
together; occupancy and lifecycle failures still reject the whole transaction. If resolution finds
malformed or ambiguous topology, the operation does not guess a third-place route, but it also does
not block recording an otherwise valid lifecycle result. In that deferred-topology case the source
result, winner advancement, snapshots, and eligible standings commit without third-place routing,
and the topology conflict is then returned. Clients must interpret that conflict as “result and
advancement recorded; third-place routing failed” rather than “nothing changed.” Once the topology
is corrected, the correction/reset repair behavior above can recover the stranded loser.

Correction builds and validates the same topology as part of its dependency graph before reversal
writes begin, so malformed or ambiguous topology aborts correction before any write; occupancy or
lifecycle conflicts roll back the whole transaction.

This is deliberately not a complete semantic round-identity mechanism. In particular, without a
schema-backed round role it is impossible to distinguish a bracket intentionally generated without a
third-place match from a bracket whose configured third-place round was never created or was later
soft-deleted. DG-05 therefore remains decision-required for the final semantic-column/topology
contract. The conservative behavior above only guarantees that display names alone are never
trusted, non-semifinal losers are never routed, duplicate candidates fail loudly, and soft-deleted
rounds are excluded from routing decisions.

Bracket generation itself assumes adjacent round sizes are compatible with binary pairing.
Malformed `match_count` combinations are not currently validated and can produce incomplete or
overwritten wiring; explicit validation or formal bye semantics remain a bracket-generation policy
gap rather than a lifecycle transition rule.

Round-to-phase ownership remains transaction-local application validation because it is a derived
relationship. WS-02 now also enforces direct pair, winner/loser, court, and next-match tournament scope
with composite foreign keys. The service checks remain defense in depth and provide stable client-facing
errors; denormalized player/community snapshot consistency remains application-owned under the DG-07
hybrid matrix.

## Correction policy: full reversal workflow

`correct-score` accepts only `completed` matches. Correction of `walkover` matches remains rejected
under DG-17. The implemented workflow is transactional full reversal and reapplication, not blind
overwrite:

1. Capture the source result and build the transitive downstream dependency graph. Winner-advancement
   edges follow `next_match_id`/`next_match_slot`; third-place loser edges are resolved from the
   conservative topology contract above for the source and for every downstream semifinal.
2. Lock the source and every affected downstream match in ascending match-UUID order before writing.
   This is the same lock ordering used by completion/walkover, so concurrent lifecycle operations
   serialize rather than interleaving. Group rows are locked only after match rows.
3. Validate the locked graph before making any write. Reversal is rejected when the bracket topology
   cycles or converges ambiguously, when wiring changed while locks were being acquired, or when a
   downstream slot occupant cannot be proved to be the feeder match's recorded participant effect.
   A missing participant in an otherwise unprogressed downstream match is treated as already
   reversed and is repaired by reapplication; a progressed match whose occupant is missing or
   different is not guessed about and rejects the correction.
4. Reset dependent downstream matches from leaves toward the source. Each reset returns the match to
   `pending`, clears `winner_id`, `loser_id`, scores, `started_at`, `completed_at`, and
   `walkover_reason`, and clears only the participant slot wired from the reversed feeder. The
   sibling feeder slot is preserved. Court, schedule, scoring configuration, and `shuttles_used` are
   preserved; shuttle cost is derived from the stored counts (ADR-0011). Denormalized player/community snapshots are refreshed after every participant change
   and follow the ADR-0010 materialized assignment-snapshot contract.
5. Rewrite the source result in place, re-advance the corrected winner into its direct downstream
   slot, and re-route the corrected semifinal loser into its deterministic third-place slot. No match
   rows are created or deleted.
6. For an eligible group-stage match, recompute the affected group's standings exactly inside the
   same transaction from completed/walkover group-stage matches whose participant slots are both
   current members of that group rather than subtracting and re-adding incremental deltas. Unrelated
   corrupt legacy rows in other groups are ignored; inconsistent rows that do belong to the affected
   group still reject correction. Positions and conservative two-way head-to-head ordering are then
   recalculated. This makes repeated correction idempotent and avoids drift/clamping errors.
7. If second-place rankings were already generated for the tournament, correction explicitly
   invalidates their derived `rank` and `advancement` decisions in the same transaction while
   preserving the rows. Administrators must regenerate and review rankings after correction; silent
   automatic promotion is not performed.
8. Prize-rank placement is manual (ADR-0011). Correction does not mutate prize-rank rows. When
   the corrected match itself has no downstream winner match (for example the final or third-place
   match) or a terminal downstream match is reset, the response returns
   `manual_prize_review_required: true` and the audit log records it. Any match without a downstream
   winner match, including group-stage matches, sets the flag. Payout locking is delivered by #32.
9. Recompute or reapply all effects in one database transaction. Any validation, topology,
   standings, ranking, or database error rolls back the entire correction.

Nested/repeated corrections are supported because every run derives reversal state from the current
locked rows rather than relying on a correction history table. Progressed downstream matches are not
by themselves a rejection reason; inconsistency that prevents proving ownership of a participant
effect is.

### Correction audit and observability

Every correction emits structured logs containing the actor, timestamp, source match id, old result
fields (winner, loser, scores, shuttles, status, and result timestamps), new result fields, affected
downstream match ids, per-match reset actions, second-place invalidation count, and any manual
prize-review warning. Successful correction events are emitted only after the database transaction
commit succeeds. Rejections emit a structured event with the specific reason: correction-stage
failures use `failure_stage=correction` and `invariant_rejection=true`, while commit failures use
`failure_stage=commit` and `invariant_rejection=false` so a failed commit is never recorded as a
success. The process also keeps monotonic correction-attempt, correction-success, and
correction-rejection counters for log-based metrics. DG-19 remains open for whether these events
must also be persisted in a database-backed audit table; no such table is added here.

The standalone `reset` endpoint is not this workflow. It remains the limited legacy operation
documented in the transition inventory and must not be treated as a safe terminal-state reversal.

## Decision gates and cross-workstream gaps

| Gate / owner | Current interim behavior |
| --- | --- |
| DG-04 exact scoring and `points_to_win = NULL` | The database enforces nonnegative numeric floors and the service enforces strict winner/loser ordering. No target-score, deuce, cap, or null-default policy is invented here. |
| DG-07 database-level cross-tournament integrity | WS-02 implements the hybrid matrix: composite foreign keys for directly expressible match references and transaction-local validation for round/phase ownership. Service validation remains as defense in depth and for client-facing errors. |
| DG-15 exact status/score database checks | WS-02 enforces nonnegative score/shuttle values and positive `points_to_win`; exact status values and winner/loser score-ordering database checks remain gate-pending. No status migration is added in WS-03.1. |
| DG-16 walkover from `pending` | Current allowance is retained and is provisional. A pending walkover can have `completed_at` without `started_at`. |
| DG-17 correction of walkover matches | Current rejection is retained. |
| #22 transactional lifecycle operations | Completion and walkover now use row locks, conditional status transitions, guarded downstream writes, and in-transaction standings updates as documented above. Start is now a locked, conditional transition (#86), and standalone reset writes its row and third-place unroute atomically after locking those rows in ascending match-UUID order (#85). Reset policy is unchanged and it is still not a reversal workflow. |
| #23 stable third-place routing | Conservative topology-derived routing is implemented as documented above. DG-05 remains open because round identity is still inferred rather than schema-backed, and a missing configured third-place round cannot be distinguished from a bracket intentionally generated without one. |
| #24 full correction reversal | Implemented for `correct-score` as documented above. DG-17 keeps walkover-source correction rejected, DG-19 keeps audit persistence log-only for now, and prize money automation belongs to #32. |
| #26 prize-rank and shuttle behavior | Decided in [ADR-0011](adr/0011-keep-prize-placement-manual-and-derive-prize-money.md): manual placement, walkover `shuttles_used` capture, derived shuttle cost, and the prize-review signal. Prize gross and deduction are system-calculated ([ADR-0012](adr/0012-bound-prize-ranks-by-rank-configuration-and-recompute-prize-money-on-read.md)); mark as paid, payout locking, and void remain with #32. |
