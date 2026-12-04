# Match State Machine

This document is the authoritative inventory of the match lifecycle as currently implemented.
It deliberately separates three kinds of behavior:

- **Enforced now** — a service or repository guard currently rejects the invalid transition or input.
- **Legacy/accidental** — behavior that exists today but is not a complete correctness policy.
- **Decision-required/blocked** — behavior whose final semantics depend on an explicit decision gate or a later workstream.

Nothing in this document claims that lifecycle operations are atomic or concurrency-safe. Except for
bracket generation, they are currently service-checked read-then-write operations. WS-02 has landed
conditional-update and row-locking primitives, but these lifecycle operations do not consume them end
to end yet; transactional orchestration remains owned by WS-03.2 (#22), not by this document's
implementation slice.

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
| `pending` | start | `ongoing` | **Enforced now.** Both pair slots must be filled. Sets `started_at`. The status update is not yet conditional/locked; the WS-02 primitives exist but are not consumed by this path yet, and end-to-end atomic enforcement is #22 work. |
| `ongoing` | complete | `completed` | **Enforced now.** Both pair slots must be filled, winner must be one of those pairs and belong to the tournament, and scores must pass the conservative invariant below. Sets `completed_at` and triggers current advancement/standings side effects. Atomicity and overwrite protection are #22 work. |
| `pending` or `ongoing` | walkover | `walkover` | **Currently enforced, provisional under DG-16.** Both pair slots must be filled, winner must be one of those pairs and belong to the tournament, and a non-blank `walkover_reason` is required. Whether walkover from `pending` remains legal is unresolved. |
| `completed` | correct-score | `completed` | **Enforced now as a limited operation.** Scores must pass the conservative invariant below. The row is rewritten in place, but the current implementation is not the full downstream reversal workflow. See the correction section before relying on it. |
| `walkover` | correct-score | — | **Enforced now.** Rejected. Whether walkover correction should be allowed, and whether status remains `walkover`, is DG-17. |
| `created` / `ongoing` / `completed` / `walkover` | reset | `pending` | **Legacy/accidental and decision-required.** Reset clears result fields and timestamps on this row only. It does not reverse bracket advancement, third-place routing, standings, rankings, or prize effects. Resetting `completed` or `walkover` can therefore corrupt downstream state. This behavior is deliberately documented rather than changed in WS-03.1 because safe terminal-state reversal belongs to #24. |
| `pending` | reset | — | **Enforced now.** Rejected because there is no active result to reset. |
| `created` / `pending` / `ongoing` | update scheduling/config | unchanged | **Enforced now as currently implemented.** Court ownership is validated. Completed and walkover matches are rejected. Updating an ongoing match is currently allowed and should be treated as legacy behavior until lifecycle mutation policy is finalized. |
| `completed` / `walkover` | update scheduling/config | — | **Enforced now.** Rejected as terminal-state mutation. |
| any state | clear schedule | unchanged | **Currently implemented.** Clears `court_id` and `scheduled_at` without a status guard. Terminal-state scheduling semantics have not been tightened in WS-03.1. |
| downstream shell | winner advancement | `pending` when both slots filled | **Legacy/accidental partial behavior.** Completion and walkover write the winner into the wired slot. Current code does not protect occupied slots or non-pending downstream matches; those guards are #22 work. |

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
phase should be avoided in favor of regenerated/verified bracket structure. This is not a stable
semantic round identity mechanism and does not solve third-place routing; stable semifinal identity
is WS-03.3 (#23).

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
then blindly re-advances the corrected winner and re-routes the corrected loser. It does not
recursively reset downstream matches, does not reliably remove a previous winner from downstream
slots, does not recompute all affected standings or rankings, does not handle prize effects, and
swallows some standings errors. Repeat correction is therefore not guaranteed to be safe.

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
| #22 transactional lifecycle operations | WS-02 compare-and-swap and row-locking primitives are available, but status transitions are not yet conditional/locked end to end or atomic with side effects. |
| #23 stable third-place routing | Current routing is display-name and first-empty-slot based; it is not corrected in WS-03.1. |
| #24 full correction reversal | Current correction is limited blind overwrite plus partial standings reversal; the required workflow is documented above as future contract only. |
| #26 prize-rank and shuttle behavior | Final-match prize-rank automation and walkover shuttle semantics are unresolved and unchanged. |
