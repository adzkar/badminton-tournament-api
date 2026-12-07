# API Design: Bracket & Standings Module

Covers **Phases, Rounds, Matches, Group Standings, and Second-Place Rankings**.
Administrative routes are scoped under `/tournaments/{tournament_id}` unless a section explicitly says otherwise. Minimized viewer variants of match, standings, and second-place reads exist separately under `/public` and are inventoried in the [Endpoint Policy Matrix](../endpoint_policy_matrix.md).

---

## Global Conventions

**Auth:** All administrative endpoints in this document require `Authorization: Bearer <token>`; `/public` viewer variants are unauthenticated and minimized.

**Response envelopes** match the actual Rust response structs:

```json
// SuccessResponse<T> — single object or action result
{ "message": "Phase created successfully", "data": { ... } }

// SuccessResponse<ListResponse<T>> — paginated list
{
  "message": "Phases fetched successfully",
  "data": {
    "items": [ ... ],
    "total": 42,
    "page": 1,
    "limit": 20
  }
}

// ErrorResponse — all failure cases
{ "message": "Match not found", "error": { ... } }
```

Pagination query params for paginated list endpoints: `?page=1&page_size=20` (both optional, server provides defaults). Administrative match list/detail reads use the nested `MatchDto`; match create/update/lifecycle mutation responses use the flat `MatchListDto`. Standings and second-place ranking reads return arrays in `data` rather than paginated `items`. `POST /tournaments/{tournament_id}/brackets/generate` is an endpoint-specific exception that returns `GeneratedBracketDto` directly without the standard envelope.

**Key business rules baked into these endpoints:**

- Group standings (`wins`, `pf`, `pa`, `pd`, `position`) are never written by the frontend — eligible group-phase updates are computed and written server-side inside match completion/walkover transactions.
- Second-place rankings are generated or refreshed server-side only when an authorized administrator explicitly calls the generation endpoint after the relevant group-stage results are finalized.
- Matches cannot be deleted. Ever.
- Knockout bracket advancement (seeding the winner into the next match) is always done server-side. Group-to-knockout transition is manual via `/seed` after admin reviews standings.
- Knockout brackets must be fully pre-wired before any match is played. All match shells are created upfront (**Final first, then backwards**), with `next_match_id` forming a linked chain. Pairs are seeded in separately after group stage completes.
- New match shells use `pending` for both unseeded and fully seeded states; readiness is determined by whether both pair slots are filled. See [Match State Machine](../match_state_machine.md) for the authoritative lifecycle, validation, reset, correction, and decision-gate contract.

---

## Performance Considerations

The `GET /tournaments/{tournament_id}/matches` endpoint returns deeply nested data (phase → round → court → pairs → players → communities), which requires careful implementation to avoid performance issues.

### Eager Loading with Joins

**Design target:** eager loading should use SeaORM joins to avoid N+1 query behavior. The current implementation uses a custom aggregate query for list rows plus additional lookups while assembling nested details; treat the exact query plan as implementation-dependent rather than a documented single-query guarantee.

**Illustrative pattern, not a current API contract:**

```rust
// Illustrative single-query eager-loading pattern
Match::find()
    .find_also_related(Phase)
    .find_also_related(Round)
    .find_also_related(Court)
    // ... load all relations in one query
```

### Selective Loading with `?include=` Parameter

Selective loading through an `?include=` query parameter is a proposed optimization and is **not currently implemented**. Current list endpoints accept the filters documented below; unrecognized include parameters must not be treated as part of the API contract.

**Proposed shape, if implemented later:**

```
GET /tournaments/{tournament_id}/matches?include=phase,round,court,status,scheduled_at
GET /tournaments/{tournament_id}/matches?include=full  // All fields (default for bracket views)
```

If selective loading is implemented later, excluded fields should be returned as `null`, not omitted, to preserve response-shape stability.

**Illustrative response shape for that proposal:**

```json
{
  "id": "...",
  "phase": { "id": "...", "type": "group", "name": "Group Stage" },
  "round": { "id": "...", "name": "Round 1" },
  "court": { "id": "...", "name": "Gor Masgun - Lapang 1" },
  "pair_a": null, // Not requested
  "pair_b": null, // Not requested
  "status": "pending",
  "scheduled_at": "2026-03-15T09:00:00Z"
}
```

### Database Indexes

The following index list is a historical design inventory, not a verified description of the current schema. In particular, `matches` has no direct `phase_id` column; phase filtering currently goes through `round_id`. Audit actual migrations before relying on any index listed here.

**On `matches` table:**

- `(phase_id, status, scheduled_at)` — For filtering by phase and status
- `(court_id, scheduled_at)` — For scheduling conflict detection
- `(pair_a_id)` — For filtering matches involving a specific pair
- `(pair_b_id)` — For filtering matches involving a specific pair
- `(player_a_id, player_b_id)` — Denormalized indexes (see below)

**On `pairs` table:**

- `(player1_id)` — For finding pairs by player
- `(player2_id)` — For finding pairs by player

**On `players` table:**

- `(community_id)` — For filtering matches by community

### Denormalized Indexes for Common Filters

To avoid joining through pairs/players for the most common filters, the `matches` table includes denormalized columns:

| Column           | Type | Purpose                                   |
| ---------------- | ---- | ----------------------------------------- |
| `player_a_id`    | UUID | Direct reference to pair_a's player1_id   |
| `player_a2_id`   | UUID | Direct reference to pair_a's player2_id   |
| `player_b_id`    | UUID | Direct reference to pair_b's player1_id   |
| `player_b2_id`   | UUID | Direct reference to pair_b's player2_id   |
| `community_a_id` | UUID | Direct reference to pair_a's community_id |
| `community_b_id` | UUID | Direct reference to pair_b's community_id |

These columns are materialized assignment snapshots, not live derived values; see [ADR-0010](../adr/0010-materialize-match-participant-snapshots-at-assignment-writes.md). They are populated or cleared when participant slots are written:

- when a match is created with initial pairs;
- when a match is seeded, reseeded, or unseeded;
- when winner advancement or third-place routing fills a slot, or correction/reset reversal clears and reapplies one.

They are not recomputed on reads and are not automatically recomputed if a pair's composition or related player/community rows change independently. Starting or completing a match does not refresh them because participant slots do not change. Later pair or player soft-deletion does not erase an occupied slot's snapshot; clearing the participant slot clears that slot's snapshot columns. Mutation responses for participant writes use the post-refresh row.

**Indexes on denormalized columns:**

- `(player_a_id), (player_a2_id), (player_b_id), (player_b2_id)` — For `player_id` filter
- `(community_a_id), (community_b_id)` — For `community_id` filter

This allows filtering by `player_id` or `community_id` without joining through `pairs` → `players`, reducing query complexity from 5+ joins to 1-2 joins.

---

## 1. Matches

### `GET /tournaments/{tournament_id}/matches`

List matches with rich filtering. Primary endpoint for both schedule views and bracket views.

**Query params:**

| Param          | Type         | Description                                                                                                   |
| -------------- | ------------ | ------------------------------------------------------------------------------------------------------------- |
| `phase_id`     | UUID         | Filter by phase                                                                                               |
| `round_id`     | UUID         | Filter by round                                                                                               |
| `status`       | string       | `created`, `pending`, `ongoing`, `completed`, `walkover`                                                                 |
| `court_id`     | UUID         | Filter by court                                                                                               |
| `pair_id`      | UUID         | All matches involving this pair (either slot)                                                                 |
| `player_id`    | UUID         | All matches involving this player (either slot)                                                               |
| `community_id` | UUID         | All matches involving this community (either slot)                                                            |
| `date`         | `YYYY-MM-DD` | Filter by scheduled date                                                                                      |

**Response `200`:**

```json
{
  "message": "Matches retrieved successfully",
  "data": {
    "items": [
      {
        "id": "...",
        "tournament_id": "...",
        "round_id": { "id": "...", "name": "Round 1" },
        "pair_a": {
          "id": "...",
          "player_1": {
            "id": "...",
            "name": "Ahmad Fauzi",
            "community": { "id": "...", "name": "Community A" }
          },
          "player_2": {
            "id": "...",
            "name": "Rudi Hartono",
            "community": { "id": "...", "name": "Community B" }
          },
          "group": { "id": "...", "name": "A" }
        },
        "pair_b": {
          "id": "...",
          "player_1": {
            "id": "...",
            "name": "Slamet Riyadi",
            "community": { "id": "...", "name": "Community C" }
          },
          "player_2": {
            "id": "...",
            "name": "Dani Pratama",
            "community": { "id": "...", "name": "Community D" }
          },
          "group": { "id": "...", "name": "A" }
        },
        "winner_id": "...",
        "loser_id": "...",
        "winner_score": 21,
        "loser_score": 15,
        "next_match_id": "...",
        "next_match_slot": "pair_a",
        "court": { "id": "...", "name": "Gor Masgun - Lapang 1" },
        "points_to_win": 21,
        "shuttles_used": 3,
        "scheduled_at": "2026-03-15T09:00:00Z",
        "started_at": "2026-03-15T09:05:00Z",
        "completed_at": "2026-03-15T09:42:00Z",
        "status": "completed",
        "walkover_reason": null,
        "created_at": "2026-03-15T08:00:00Z",
        "updated_at": "2026-03-15T09:42:00Z"
      }
    ],
    "total": 24,
    "page": 1,
    "limit": 20
  }
}
```

> `pair_a` and `pair_b` are `null` when the bracket slot is not yet seeded.
> `winner_id`, `loser_id`, `winner_score`, `loser_score`, `completed_at` are `null` until the match is resolved.

---

### `GET /tournaments/{tournament_id}/matches/{id}`

Fetch a single match by ID. Same shape as the list item above.

**Response `200`.**

---

### `POST /tournaments/{tournament_id}/matches`

Create a match shell (used during bracket generation). Requires admin access.

**For standard bracket setup, use `POST /tournaments/{tournament_id}/brackets/generate` instead — it handles ordering and wiring atomically. Use this endpoint only for adding individual matches to an existing bracket (e.g., a third-place playoff).**

If creating manually, the order matters: Always create from the Final backwards — the Final first (getting its UUID), then the Semifinals referencing that UUID, then Quarterfinals, and so on. This is required because `next_match_id` is a forward reference and the target match must already exist.

**Request:**

```json
{
  "round_id": "...",
  "next_match_id": "uuid-of-the-match-this-winner-advances-to",
  "next_match_slot": "pair_a",
  "pair_a_id": null,
  "pair_b_id": null,
  "court_id": null,
  "points_to_win": 21,
  "scheduled_at": null,
  "shuttles_used": null
}
```

**`next_match_id` and `next_match_slot` rules:**

| Phase / round | `next_match_id` | `next_match_slot` |
| --- | --- | --- |
| `group` | **always `null`** — group advancement is via standings, not bracket wiring | **always `null`** |
| `knockout` / `playoff` non-final round | **required** — UUID of the next match in the bracket | **required** — `"pair_a"` or `"pair_b"` |
| `knockout` / `playoff` final round | **always `null`** | **always `null`** |

For manual creation, the service treats the highest active round `sequence` in the phase as the final round. The two wiring fields must be provided together, invalid slot values are rejected, and the referenced next match must belong to the same tournament. This sequence-only inference is conservative but not a stable semantic round identity. Runtime third-place routing now uses the topology-derived rules in [Match State Machine](../match_state_machine.md#conservative-third-place-routing-identity), but generated third-place rounds currently use `max_sequence + 1`; manual additions in phases containing third-place side branches remain ambiguous and should be avoided until DG-05 is resolved.

Pair slots may be supplied at creation time, but bracket shells are normally created unseeded and filled later via `/seed` or winner advancement.

**Response `200`:** Returns the created match as a flat `MatchListDto` in the standard success envelope.

---

### `PATCH /tournaments/{tournament_id}/matches/{id}`

Update scheduling or court assignment. For pre-match logistics only.

**Request (any combination of):**

```json
{
  "court_id": "...",
  "scheduled_at": "2026-03-15T09:00:00Z",
  "points_to_win": 21,
  "shuttles_used": 3
}
```

The current implementation validates court ownership and lifecycle state, but does **not** implement court/time conflict detection.

**Response `200`:** Returns the flat `MatchListDto` for the updated match.

---

### `POST /tournaments/{tournament_id}/matches/{id}/seed`

Manually assign pair(s) into a knockout match's bracket slots. Used after group stage completes to seed the first knockout round. The intended use is knockout/playoff seeding, but the current service does not enforce a phase-type restriction.

**Request:**

```json
{
  "pair_a_id": "...",
  "pair_b_id": "..."
}
```

Either field can be omitted if only one slot is being filled at a time. New matches are already `pending` whether seeded or not; for legacy `created` rows, filling both slots writes `pending`. Start readiness still requires both slots to be filled.

From this point on, bracket slots are filled automatically by the server on each `complete` or `walkover` call — no further `seed` calls are needed during the knockout phase.

**Response `200`:** Returns the flat `MatchListDto` for the updated match.

---

### `POST /tournaments/{tournament_id}/matches/{id}/start`

Mark the match as `ongoing`. Sets `started_at` server-side.

No request body.

**Response `200`:** Returns the flat `MatchListDto` for the updated match with `status: "ongoing"`.

---

### `POST /tournaments/{tournament_id}/matches/{id}/complete`

Mark the match as `completed` and trigger bracket advancement.

**Request:**

```json
{
  "winner_id": "...",
  "winner_score": 21,
  "loser_score": 15,
  "shuttles_used": 3
}
```

`shuttles_used` is optional and non-negative. Unlike walkover and correct-score, omitting it on completion clears any previously stored count.

**Constraints:** The match must be `ongoing`, both `pair_a_id` and `pair_b_id` must be non-null, and the winner must be one of those pairs. The service rejects unseeded matches with `Match not fully seeded`. Scores must be nonnegative and `winner_score` must be greater than `loser_score`; stricter badminton scoring rules remain decision-gated under DG-04. The server derives `loser_id` as the non-winning pair.

**Server-side effects:**

- Sets `winner_id`, `loser_id`, `winner_score`, `loser_score`, `completed_at`, `status = "completed"` on this match.
- The source result, downstream bracket write, third-place routing, denormalized participant snapshots, and eligible standings updates are written in one database transaction when third-place topology resolves to one valid route (or no route). Occupancy, lifecycle, standings, winner-advancement wiring, and integrity failures roll back those effects together. Malformed or ambiguous third-place route resolution is the explicit deferred exception described below: the result, advancement, snapshots, and standings can commit without third-place routing, after which the topology conflict is returned.
- **When the match round belongs to an active `group` phase and both pairs are members of the same group:**
  - Incrementally updates `group_standings` for both pairs in that transaction:
    - Winner: `matches_played +1`, `wins +1`, `pf += winner_score`, `pa += loser_score`, `pd = pf - pa`
    - Loser: `matches_played +1`, `losses +1`, `pf += loser_score`, `pa += winner_score`, `pd = pf - pa`
  - Recalculates positions in the same transaction using wins → pd → pf. Head-to-head is applied only for an exactly two-way tie when the available group-stage evidence agrees on the winner; otherwise tied rows use deterministic `pair_id` ordering and are flagged with `tiebreak_method: "arbitrary"`. Multi-way head-to-head sophistication remains outside this conservative contract.
  - Standings membership, integrity, and position errors propagate rather than being swallowed.
  - ⚠️ **Note**: `second_place_rankings` are no longer automatically computed when all groups are done. Admins must manually trigger generation via `POST /tournaments/{tournament_id}/second-place-rankings/generate` after reviewing standings. The generation logic reads the knockout phase's `second_place_slots` column to determine how many runner-ups advance directly to knockout.
  - ⚠️ No bracket wiring happens — group advancement is handled manually via `/seed` after the admin reviews standings.
- A knockout/playoff match involving two pairs that happen to be group members does **not** update group standings; eligibility comes from the match round's phase type, not pair membership alone. If the match's round or phase is missing or soft-deleted, completion and walkover still succeed but no standings update is applied.
- **If winner-advancement wiring exists:**
  - Writes `winner_id` into the `next_match_id` slot (`pair_a_id` or `pair_b_id`) of the next match only when that downstream match is still `pending` and the wired slot is empty. Occupied slots, sibling duplication, or a non-`pending` downstream match reject the whole completion transaction.
  - Generated downstream shells are already `pending`; legacy `created` rows are not automatically activated by normal completion.
- **If this is a verified semifinal with a configured third-place match:** routes the loser into the deterministic third-place slot matching the semifinal's championship-feeding slot (`pair_a` → `pair_a`, `pair_b` → `pair_b`). Matches that do not satisfy the semifinal topology invariant — including quarterfinals, finals, and non-semifinal playoff matches — are not routed, regardless of their round or phase label. Routing uses bracket topology rather than round display names, ignores soft-deleted rounds, accepts legacy `created` third-place shells and activates them once both slots are filled, refuses to overwrite an occupied deterministic slot or mutate a progressed third-place match, and never silently guesses among duplicate topology candidates. Malformed or ambiguous third-place route resolution does not block recording the source result and winner advancement; the topology conflict is returned after those core effects commit, leaving third-place routing for a later correction. See [Match State Machine](../match_state_machine.md#conservative-third-place-routing-identity).
- **If this is the Final** (`next_match_id = null`): no downstream match is updated and its loser is not routed to third place. Prize ranks are not written automatically; placement is manual ([ADR-0011](../adr/0011-keep-prize-placement-manual-and-derive-prize-money.md)).

**Response `200`:** Returns the completed match.

---

### `POST /tournaments/{tournament_id}/matches/{id}/walkover`

Mark the match as `walkover`. Follows same bracket progression as `complete`.

**Request:**

```json
{
  "winner_id": "...",
  "walkover_reason": "Pair B did not show up at scheduled time",
  "shuttles_used": 1
}
```

**Constraints:** The match must currently be `pending` or `ongoing`, both `pair_a_id` and `pair_b_id` must be non-null, and the winner must be one of those pairs. The service rejects unseeded matches with `Match not fully seeded`. The server derives `loser_id` as the non-winning pair. Walkover from `pending` is currently allowed but remains provisional under DG-16.

`walkover_reason` is **required** and must not be blank. `shuttles_used` is optional and non-negative; when omitted, the stored value is kept.

**Server-side effects:** Uses the same atomic bracket, third-place, and phase-aware standings transaction as `/complete`, including its deferred exception for malformed or ambiguous third-place route resolution. The only differences are:

- `status = "walkover"`
- `walkover_reason` is persisted
- `loser_id` is derived server-side as the non-winning pair
- Scores are auto-calculated: `winner_score = points_to_win` from match config (currently falling back to 21 when null), `loser_score = 0`; final null semantics remain DG-04

**Response `200`:** Returns the flat `MatchListDto` for the updated match with `status: "walkover"`.

---

### `DELETE /tournaments/{tournament_id}/matches/{id}/seed/{slot}`

Clear one bracket slot, where `:slot` is `a` or `b`. Ongoing, completed, and walkover matches are rejected. Clearing a slot no longer changes a new match away from `pending`; `pending` covers both unseeded shells and ready matches. Legacy `created` rows remain `created` until both slots are filled again.

**Response `200`:** Returns the flat `MatchListDto` for the updated match.

---

### `POST /tournaments/{tournament_id}/matches/{id}/correct-score`

Rewrite the recorded result of a `completed` match. Walkover matches are currently rejected because their correction semantics are unresolved under DG-17.

**Request:**

```json
{
  "winner_id": "...",
  "winner_score": 21,
  "loser_score": 18,
  "shuttles_used": 2
}
```

Scores use the same conservative invariant as completion: nonnegative and `winner_score > loser_score`. `shuttles_used` is optional and non-negative; when omitted, the stored value is kept. Correction uses the transactional full-reversal workflow documented in [Match State Machine](../match_state_machine.md#correction-policy-full-reversal-workflow): dependent downstream matches are recursively reset while sibling feeder slots are preserved, third-place participants are re-routed deterministically, group standings are recomputed exactly, and previously generated second-place ranking decisions are invalidated for manual regeneration. Any validation or topology failure rolls back the entire correction.

Prize-rank rows are not mutated ([ADR-0011](../adr/0011-keep-prize-placement-manual-and-derive-prize-money.md)); correcting a match with no downstream winner match, or resetting terminal downstream matches, sets `manual_prize_review_required`.

**Response `200`:** Returns the flat `MatchListDto` fields plus `manual_prize_review_required`.

---

### `POST /tournaments/{tournament_id}/matches/{id}/reset`

Clear result fields and result timestamps on this match row and set status to `pending`. Pending matches are rejected.

> **Current limitation:** reset removes a semifinal loser only from that semifinal's deterministic third-place slot while preserving the sibling slot. It does **not** reverse winner advancement, downstream match progression, standings, rankings, or prize effects. Resetting a completed or walkover match can therefore leave downstream state inconsistent. `correct-score` is the supported full-reversal workflow; standalone reset remains a limited legacy operation.

**Response `200`:** Returns the flat `MatchListDto` for the updated match.

---

### `POST /tournaments/{tournament_id}/matches/{id}/clear-schedule`

Clear `court_id` and `scheduled_at` without changing lifecycle status.

**Response `200`:** Returns the flat `MatchListDto` for the updated match.

---

## 2. Group Standings

> **Read-only from the frontend's perspective.**
> Standings are always written server-side as a side effect of completing a group match.
> There is no POST, PUT, or DELETE on this resource.

### `GET /tournaments/{tournament_id}/groups/{group_id}/standings`

Returns standings for all pairs in a group, sorted by rank (wins → pd → pf).

**Response `200`:**

```json
{
  "message": "Group standings retrieved successfully",
  "data": [
    {
      "id": "...",
      "group_id": "...",
      "pair_id": "...",
      "matches_played": 3,
      "wins": 3,
      "losses": 0,
      "pf": 6,
      "pa": 2,
      "pd": 4,
      "position": 1,
      "tiebreak_method": null,
      "updated_at": "2026-03-15T09:42:00Z"
    },
    {
      "id": "...",
      "group_id": "...",
      "pair_id": "...",
      "matches_played": 3,
      "wins": 2,
      "losses": 1,
      "pf": 5,
      "pa": 3,
      "pd": 2,
      "position": 2,
      "tiebreak_method": null,
      "updated_at": "2026-03-15T09:42:00Z"
    }
  ]
}
```

> `position` is `null` until all group matches are complete. `tiebreak_method` is `null` unless positions were assigned arbitrarily.

---

### `POST /tournaments/{tournament_id}/brackets/generate`

Generate an entire knockout bracket atomically. Creates all rounds and match shells in the correct order, wires all `next_match_id` chains, and either commits the entire bracket or rolls back completely on any failure. This is the recommended path for standard bracket setup.

**Request:**

```json
{
  "phase_id": "...",
  "rounds": [
    { "name": "Round of 16", "sequence": 1, "match_count": 8, "points_to_win": 21 },
    { "name": "Quarterfinal", "sequence": 2, "match_count": 4, "points_to_win": 21 },
    { "name": "Semifinal", "sequence": 3, "match_count": 2, "points_to_win": 21 },
    { "name": "Final", "sequence": 4, "match_count": 1, "points_to_win": 21 }
  ],
  "second_place_slots": 2,
  "include_third_place_match": false
}
```

**`second_place_slots` (required):** Number of runner-ups from the group stage that advance directly to the knockout phase. During second-place ranking generation, ranks up to this count become `direct_knockout`; when the tournament has an active playoff phase, all lower-ranked runner-ups become `playoff`-eligible, otherwise they become `eliminated` (see [ADR-0009](../adr/0009-use-playoff-phase-existence-for-runner-up-advancement.md)).

**Response `200`:** Returns the generated bracket object directly (not a `SuccessResponse` envelope). Rounds are returned in descending sequence order (Final first):

```json
{
  "phase_id": "...",
  "rounds_created": 4,
  "matches_created": 15,
  "rounds": [
    {
      "id": "...",
      "name": "Final",
      "sequence": 4,
      "matches": [
        { "id": "...", "next_match_id": null, "next_match_slot": null }
      ]
    }
  ]
}
```

---

### `GET /tournaments/{tournament_id}/groups/standings`

Returns standings for **all groups** in the tournament in one call.
Useful for rendering a full group stage overview page.

**Response `200`:**

```json
{
  "message": "All group standings retrieved successfully",
  "data": [
    {
      "group_id": "...",
      "group_name": "A",
      "standings": [
        {
          "id": "...",
          "group_id": "...",
          "pair_id": "...",
          "matches_played": 3,
          "wins": 3,
          "losses": 0,
          "pf": 6,
          "pa": 2,
          "pd": 4,
          "position": 1,
          "tiebreak_method": null,
          "updated_at": "2026-03-15T09:42:00Z"
        }
      ]
    },
    {
      "group_id": "...",
      "group_name": "B",
      "standings": []
    }
  ]
}
```

---

## 3. Second-Place Rankings

> **Read-only from the frontend's perspective.**
> Rankings and advancement decisions are written server-side after all group standings are finalized.

### `GET /tournaments/{tournament_id}/second-place-rankings`

Returns all runner-ups ranked against each other across groups.

**Response `200`:**

```json
{
  "message": "Second place rankings retrieved successfully",
  "data": [
    {
      "id": "...",
      "tournament_id": "...",
      "pair_id": "...",
      "group_id": "...",
      "group_name": "A",
      "rank": 1,
      "advancement": "direct_knockout",
      "player1": {
        "id": "...",
        "name": "Ahmad Fauzi",
        "community": "Community A"
      },
      "player2": {
        "id": "...",
        "name": "Rudi Hartono",
        "community": "Community B"
      },
      "updated_at": "2026-03-15T09:42:00Z"
    }
  ]
}
```

> `rank` and `advancement` are `null` until computed.
> `advancement` is one of: `direct_knockout`, `playoff`, `eliminated`. `playoff` means playoff-pathway eligibility only; it does not mean the pair has already been seeded into a concrete playoff match slot.

### `POST /tournaments/{tournament_id}/second-place-rankings/generate`

Generate or refresh second-place rankings from finalized group standings. No request body. The response is HTTP 200 with the regenerated ranking array in the standard success envelope.

Runner-ups are ordered by wins, point differential, points for, then `pair_id` as the final deterministic tie-breaker. Advancement follows ADR-0009: direct slots first, then every remaining runner-up is playoff-eligible when at least one active playoff phase exists, or eliminated when no active playoff phase exists.

---

## Route Summary

| Method   | Path                                                                            | Description                             |
| -------- | ------------------------------------------------------------------------------- | --------------------------------------- |
| `GET`    | `/tournaments/{tournament_id}/matches`                                          | List matches (filterable)               |
| `GET`    | `/tournaments/{tournament_id}/matches/{id}`                                     | Get single match                        |
| `POST`   | `/tournaments/{tournament_id}/matches`                                          | Create match shell (edge cases only)    |
| `POST`   | `/tournaments/{tournament_id}/brackets/generate`                                | Generate knockout bracket atomically    |
| `PATCH`  | `/tournaments/{tournament_id}/matches/{id}`                                     | Update scheduling / court               |
| `POST`   | `/tournaments/{tournament_id}/matches/{id}/seed`                                | Seed pair(s) into bracket slots         |
| `DELETE` | `/tournaments/{tournament_id}/matches/{id}/seed/{slot}`                         | Unseed one bracket slot (`a` or `b`)    |
| `POST`   | `/tournaments/{tournament_id}/matches/{id}/start`                               | Start match                             |
| `POST`   | `/tournaments/{tournament_id}/matches/{id}/complete`                            | Complete match + advance bracket        |
| `POST`   | `/tournaments/{tournament_id}/matches/{id}/walkover`                            | Walkover match + advance bracket        |
| `POST`   | `/tournaments/{tournament_id}/matches/{id}/correct-score`                       | Correct a completed match result        |
| `POST`   | `/tournaments/{tournament_id}/matches/{id}/reset`                               | Reset row-local result fields           |
| `POST`   | `/tournaments/{tournament_id}/matches/{id}/clear-schedule`                      | Clear court and schedule                |
| `GET`    | `/tournaments/{tournament_id}/groups/{group_id}/standings`                      | Standings for one group                 |
| `GET`    | `/tournaments/{tournament_id}/groups/standings`                                 | Standings for all groups                |
| `GET`    | `/tournaments/{tournament_id}/second-place-rankings`                            | All runner-up rankings                  |
| `POST`   | `/tournaments/{tournament_id}/second-place-rankings/generate`                   | Generate or refresh runner-up rankings  |
