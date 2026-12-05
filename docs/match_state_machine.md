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
wiring failures are not part of that exception. Other lifecycle operations —
including start, seeding, correction, and reset — are not yet end-to-end transactional reversal
workflows. In particular, correction/reset limitations remain owned by WS-03.4 (#24).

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
| `pending` | start | `ongoing` | **Enforced now.** Both pair slots must be filled. Sets `started_at`. The status update is not yet conditional/locked; start was outside the transactional completion/walkover slice and remains a separate lifecycle-hardening gap. |
| `ongoing` | complete | `completed` | **Enforced now.** Both pair slots must be filled, winner must be one of those pairs and belong to the tournament, and scores must pass the conservative invariant below. When third-place topology is valid, the source result, winner advancement, deterministic semifinal-loser routing, participant snapshots, and eligible group-standing updates commit or roll back together. Downstream writes refuse occupied slots and non-`pending` downstream matches. Malformed or ambiguous third-place route resolution follows the deferred exception documented below. |
| `pending` or `ongoing` | walkover | `walkover` | **Currently enforced, provisional under DG-16.** Both pair slots must be filled, winner must be one of those pairs and belong to the tournament, and a non-blank `walkover_reason` is required. It uses the same transactional advancement/routing/standings contract as completion, including the deferred route-resolution exception. Whether walkover from `pending` remains legal is unresolved. |
| `completed` | correct-score | `completed` | **Enforced now as a limited operation.** Scores must pass the conservative invariant below. The row is rewritten in place, but the current implementation is not the full downstream reversal workflow. See the correction section before relying on it. |
| `walkover` | correct-score | — | **Enforced now.** Rejected. Whether walkover correction should be allowed, and whether status remains `walkover`, is DG-17. |
| `created` / `ongoing` / `completed` / `walkover` | reset | `pending` | **Legacy/accidental and decision-required.** Reset clears result fields and timestamps on this row and removes a verified semifinal loser only from its deterministic third-place slot. It does not reverse bracket advancement, standings, rankings, or prize effects. Resetting `completed` or `walkover` can therefore corrupt downstream state. This behavior is deliberately documented rather than changed in WS-03.1 because safe terminal-state reversal belongs to #24. |
| `pending` | reset | — | **Enforced now.** Rejected because there is no active result to reset. |
| `created` / `pending` / `ongoing` | update scheduling/config | unchanged | **Enforced now as currently implemented.** Court ownership is validated. Completed and walkover matches are rejected. Updating an ongoing match is currently allowed and should be treated as legacy behavior until lifecycle mutation policy is finalized. |
| `completed` / `walkover` | update scheduling/config | — | **Enforced now.** Rejected as terminal-state mutation. |
| any state | clear schedule | unchanged | **Currently implemented.** Clears `court_id` and `scheduled_at` without a status guard. Terminal-state scheduling semantics have not been tightened in WS-03.1. |
| downstream shell | winner advancement | unchanged `pending` | **Enforced now for completion/walkover.** The winner is written only into the wired empty slot of a `pending` downstream match. Occupied slots, sibling-slot duplication, and non-`pending` downstream matches reject the whole lifecycle transaction. Legacy `created` downstream rows are not automatically activated by normal completion. |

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
DG-04 and DG-18.

Shuttle-count financial interpretation is outside WS-03.1. The database already enforces nonnegative
`shuttles_used` through `ck_match_numeric_values`; walkover shuttle capture and financial semantics are
tracked in WS-03.6 (#26).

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
3. Winner advancement requires the downstream match to remain `pending` and the wired slot to be
   empty. The sibling slot is never overwritten. Third-place routing uses the conservative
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

`correct-score` and `reset` do not yet use this full reversal contract; their remaining behavior is
covered below and owned by #24.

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
   removes the prior loser before the source row is cleared. Both preserve the sibling semifinal
   loser's slot. Because a deferred correction can fail after a loser-changing rewrite while the
   prior loser remains seated, correction and reset accept either source-semifinal participant —
   not only the row's current loser — as reversible in that slot. This keeps third-place state
   repairable through a lifecycle retry once the topology is corrected. Legacy `created` shells
   remain clearable so reversal does not strand a routed occupant; progressed third-place matches
   are refused rather than reversed. If the slot contains an unrelated occupant, the operation
   fails rather than treating unrelated bracket state as reversible.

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

`correct-score` remains outside the transactional completion/walkover slice. Its topology resolution
is still deferred until after the corrected source row and winner advancement have been applied, so
those conflicts can likewise surface after partial correction writes until #24 implements full
correction reversal.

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

## Correction policy: current behavior versus required reversal workflow

### Current implemented behavior

`correct-score` currently accepts only `completed` matches, validates the conservative score
invariant, rewrites the match row in place, reverses and reapplies some group-standing increments,
then blindly re-advances the corrected winner. Third-place routing is attempted only after those
correction and advancement writes; it removes and re-routes the prior semifinal loser through the
deterministic slot contract above, but correction still does not recursively reset downstream
matches, does not reliably remove a previous winner from downstream slots, does not recompute all
affected standings or rankings, does not handle prize effects, and swallows some standings errors.
Repeat correction is therefore not guaranteed to be safe.

No match rows are created or deleted by correction.

### Required full-reversal contract owned by #24

The following is the target contract, **not implemented behavior**:

1. Lock the corrected match and all affected downstream matches in deterministic order.
2. Build the downstream dependency graph from bracket wiring and third-place routing.
3. Reverse the prior result's bracket, third-place, standings, second-place-ranking, and prize-rank
   effects before applying the corrected result.
4. Reset only dependent downstream state while preserving unaffected sibling feeder slots.
5. Reapply the corrected result transactionally, or reject before making any visible partial change.
6. Preserve the identity and existence of every match row throughout the workflow.

A correction must be rejected rather than partially applied when complete reversal is impossible
under the final #24 policy. The invariant is “all downstream effects are reversed and reapplied, or
nothing changes.” Exact rejection cases — including progressed downstream matches, nested
corrections, and financially irreversible prize effects — are decision/implementation details owned
by #24 and must not be inferred from the current blind-overwrite code.

## Decision gates and cross-workstream gaps

| Gate / owner | Current interim behavior |
| --- | --- |
| DG-04 exact scoring and `points_to_win = NULL` | The database enforces nonnegative numeric floors and the service enforces strict winner/loser ordering. No target-score, deuce, cap, or null-default policy is invented here. |
| DG-07 database-level cross-tournament integrity | WS-02 implements the hybrid matrix: composite foreign keys for directly expressible match references and transaction-local validation for round/phase ownership. Service validation remains as defense in depth and for client-facing errors. |
| DG-15 exact status/score database checks | WS-02 enforces nonnegative score/shuttle values and positive `points_to_win`; exact status values and winner/loser score-ordering database checks remain gate-pending. No status migration is added in WS-03.1. |
| DG-16 walkover from `pending` | Current allowance is retained and is provisional. A pending walkover can have `completed_at` without `started_at`. |
| DG-17 correction of walkover matches | Current rejection is retained. |
| #22 transactional lifecycle operations | Completion and walkover now use row locks, conditional status transitions, guarded downstream writes, and in-transaction standings updates as documented above. Start and correction/reset remain outside that transactional slice. |
| #23 stable third-place routing | Conservative topology-derived routing is implemented as documented above. DG-05 remains open because round identity is still inferred rather than schema-backed, and a missing configured third-place round cannot be distinguished from a bracket intentionally generated without one. |
| #24 full correction reversal | Current correction is limited blind overwrite plus partial standings reversal; the required workflow is documented above as future contract only. |
| #26 prize-rank and shuttle behavior | Final-match prize-rank automation and walkover shuttle semantics are unresolved and unchanged. |
