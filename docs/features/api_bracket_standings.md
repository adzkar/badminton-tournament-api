# API Design: Bracket & Standings Module

Covers **Phases, Rounds, Matches, Group Standings, and Second-Place Rankings**.
All routes are scoped under `/api/v1/tournaments/:tournament_id`.

---

## Global Conventions

**Auth:** All endpoints require `Authorization: Bearer <token>`.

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

Pagination query params for list endpoints: `?page=1&limit=20` (both optional, server provides defaults).

**Key business rules baked into these endpoints:**

- Group standings (`wins`, `pf`, `pa`, `pd`, `position`) are never written by the frontend — they are always computed and written server-side after a group match completes.
- Second-place rankings are computed server-side after all group standings are finalized.
- Matches cannot be deleted. Ever.
- Knockout bracket advancement (seeding the winner into the next match) is always done server-side. Group-to-knockout transition is manual via `/seed` after admin reviews standings.
- Knockout brackets must be fully pre-wired before any match is played. All match shells are created upfront (**Final first, then backwards**), with `next_match_id` forming a linked chain. Pairs are seeded in separately after group stage completes.
- When both pair slots of a knockout match become filled via bracket advancement, the server automatically transitions that match's `status` to `pending` (ready to schedule).

---

## Performance Considerations

The `GET /matches` endpoint returns deeply nested data (phase → round → court → pairs → players → communities), which requires careful implementation to avoid performance issues.

### Eager Loading with Joins

**Critical:** The service layer MUST use SeaORM's `join_left` with `select_always` to load all relations in a single query. Without eager loading, each GET /matches request could trigger 200+ N+1 queries instead of 1.

**Implementation requirement:**

```rust
// Correct: Single query with eager loading
Match::find()
    .find_also_related(Phase)
    .find_also_related(Round)
    .find_also_related(Court)
    // ... load all relations in one query
```

### Selective Loading with `?include=` Parameter

Frontends can request only the data they need using the `?include=` query parameter. This reduces payload size and join complexity for views that don't need full nesting.

**Query params:**

```
GET /matches?include=phase,round,court,status,scheduled_at
GET /matches?include=full  // All fields (default for bracket views)
```

**Important:** Excluded fields are returned as `null`, not omitted. This ensures consistent response structure for frontend type safety.

**Example response with selective loading:**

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

The following indexes are required for acceptable query performance:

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

These columns are populated:

- When a match is created (if pairs are known)
- When a match is seeded via `/seed`
- Updated automatically if a pair's composition changes (rare)

**Indexes on denormalized columns:**

- `(player_a_id), (player_a2_id), (player_b_id), (player_b2_id)` — For `player_id` filter
- `(community_a_id), (community_b_id)` — For `community_id` filter

This allows filtering by `player_id` or `community_id` without joining through `pairs` → `players`, reducing query complexity from 5+ joins to 1-2 joins.

---

## 1. Matches

### `GET /matches`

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
| `include`      | string       | Comma-separated fields to include (excluded fields return `null`). Use `full` for all fields. Default: `full` |

**Response `200`:**

```json
{
  "message": "Matches fetched successfully",
  "data": {
    "items": [
      {
        "id": "...",
        "phase": { "id": "...", "type": "group", "name": "Group Stage" },
        "round": { "id": "...", "name": "Round 1", "sequence": 1 },
        "status": "completed",
        "court": { "id": "...", "name": "Gor Masgun - Lapang 1" },
        "pair_a": {
          "id": "...",
          "player1": {
            "id": "...",
            "name": "Ahmad Fauzi",
            "community": {
              "id": "...",
              "name": "Community A"
            }
          },
          "player2": {
            "id": "...",
            "name": "Rudi Hartono",
            "community": {
              "id": "...",
              "name": "Community B"
            }
          }
        },
        "pair_b": {
          "id": "...",
          "player1": {
            "id": "...",
            "name": "Slamet Riyadi",
            "community": {
              "id": "...",
              "name": "Community C"
            }
          },
          "player2": {
            "id": "...",
            "name": "Dani Pratama",
            "community": {
              "id": "...",
              "name": "Community D"
            }
          }
        },
        "winner_id": "...",
        "loser_id": "...",
        "winner_score": 21,
        "loser_score": 15,
        "points_to_win": 21,
        "walkover_reason": null,
        "next_match_id": "...",
        "scheduled_at": "2026-03-15T09:00:00Z",
        "started_at": "2026-03-15T09:05:00Z",
        "completed_at": "2026-03-15T09:42:00Z",
        "shuttles_used": 3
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

### `GET /matches/:match_id`

Fetch a single match by ID. Same shape as the list item above.

**Response `200`.**

---

### `POST /matches`

Create a match shell (used during bracket generation). Requires admin access.

**For standard bracket setup, use `POST /brackets/generate` instead — it handles ordering and wiring atomically. Use this endpoint only for adding individual matches to an existing bracket (e.g., a third-place playoff).**

If creating manually, the order matters: Always create from the Final backwards — the Final first (getting its UUID), then the Semifinals referencing that UUID, then Quarterfinals, and so on. This is required because `next_match_id` is a forward reference and the target match must already exist.

**Request:**

```json
{
  "round_id": "...",
  "next_match_id": "uuid-of-the-match-this-winner-advances-to",
  "next_match_slot": "pair_a",
  "pair_a_id": null,
  "pair_b_id": null,
  "points_to_win": 21,
  "scheduled_at": null,
  "shuttles_used": null
}
```

**`next_match_id` and `next_match_slot` rules:**

| Phase                              | `next_match_id`                                                            | `next_match_slot`                       |
| ---------------------------------- | -------------------------------------------------------------------------- | --------------------------------------- |
| `group`                            | **always `null`** — group advancement is via standings, not bracket wiring | **always `null`**                       |
| `knockout` / `playoff` (non-Final) | **required** — UUID of the next match in the bracket                       | **required** — `"pair_a"` or `"pair_b"` |
| Final (`next_match_id = null`)     | `null` — winner writes to `prize_ranks` instead                            | `null`                                  |

The service rejects a group match with a non-null `next_match_id`, and rejects a non-final knockout match with a null `next_match_id`.

Both pair slots are always `null` at creation time — pairs are seeded separately via `/seed`.

**Response `201`:** Returns the created match object.

---

### `PATCH /matches/:match_id`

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

**Conflict detection:** If the requested `court_id` and `scheduled_at` conflict with an existing `ongoing` or `scheduled` match on the same court, the service rejects with `409 Conflict` and returns details of the conflicting match.

**Response `200`:** Returns updated match.

---

### `POST /matches/:match_id/seed`

Manually assign pair(s) into a knockout match's bracket slots. Used after group stage completes to seed the first knockout round. Only applies to knockout/playoff matches — group matches never need seeding.

**Request:**

```json
{
  "pair_a_id": "...",
  "pair_b_id": "..."
}
```

Either field can be omitted if only one slot is being filled at a time. After seeding, if both slots are now filled the match status automatically becomes `pending`.

From this point on, bracket slots are filled automatically by the server on each `complete` or `walkover` call — no further `seed` calls are needed during the knockout phase.

**Response `200`:** Returns updated match.

---

### `POST /matches/:match_id/start`

Mark the match as `ongoing`. Sets `started_at` server-side.

No request body.

**Response `200`:** Returns updated match with `status: "ongoing"`.

---

### `POST /matches/:match_id/complete`

Mark the match as `completed` and trigger bracket advancement.

**Request:**

```json
{
  "winner_id": "...",
  "winner_score": 21,
  "loser_score": 15
}
```

**Constraint:** Both `pair_a_id` and `pair_b_id` must be non-null. The service rejects walkover on unseeded matches with error `MATCH_NOT_FULLY_SEEDED`. The server derives `loser_id` as the non-winning pair.

**Server-side effects:**

- Sets `winner_id`, `loser_id`, `winner_score`, `loser_score`, `completed_at`, `status = "completed"` on this match.
- **If `phase.type = "group"`:**
  - Incrementally updates `group_standings` for both pairs immediately:
    - Winner: `matches_played +1`, `wins +1`, `pf += winner_score`, `pa += loser_score`, `pd = pf - pa`
    - Loser: `matches_played +1`, `losses +1`, `pf += loser_score`, `pa += winner_score`, `pd = pf - pa`
  - Checks if all matches in this group are now `completed` or `walkover`.
  - If **not all done**: stops here — standings are partially updated with incremental stats.
  - If **all done**: applies tiebreakers in order: wins → pd → pf. Head-to-head is applied only when exactly two pairs are tied on all prior criteria (requires fetching their direct match result). If all tiebreakers are equal, positions are assigned arbitrarily by `pair_id` lexicographic order and the affected standings rows are flagged with `tiebreak_method: "arbitrary"` for frontend warning. Final `position` (1 = winner, 2 = runner-up) is written to standings.
  - ⚠️ **Note**: `second_place_rankings` are no longer automatically computed when all groups are done. Admins must manually trigger generation via `POST /tournaments/{tournament_id}/second-place-rankings/generate` after reviewing standings. The generation logic reads the knockout phase's `second_place_slots` column to determine how many runner-ups advance directly to knockout.
  - ⚠️ No bracket wiring happens — group advancement is handled manually via `/seed` after the admin reviews standings.
- **If `phase.type != "group"` (knockout/playoff):**
  - Writes `winner_id` into the `next_match_id` slot (`pair_a_id` or `pair_b_id`) of the next match.
  - If both slots of the next match are now filled → next match `status` auto-transitions to `pending`.
- **If this is the Final** (`next_match_id = null`): writes the winner to `prize_ranks` instead.

**Response `200`:** Returns the completed match.

---

### `POST /matches/:match_id/walkover`

Mark the match as `walkover`. Follows same bracket progression as `complete`.

**Request:**

```json
{
  "winner_id": "...",
  "walkover_reason": "Pair B did not show up at scheduled time"
}
```

**Constraint:** Both `pair_a_id` and `pair_b_id` must be non-null. The service rejects walkover on unseeded matches with error `MATCH_NOT_FULLY_SEEDED`. The server derives `loser_id` as the non-winning pair.

`walkover_reason` is **required**.

**Server-side effects:** Identical to `/complete` — including group standings update or knockout bracket advancement depending on the phase. The only differences are:

- `status = "walkover"`
- `walkover_reason` is persisted
- `loser_id` is derived server-side as the non-winning pair
- Scores are auto-calculated: `winner_score = points_to_win` (from match config), `loser_score = 0`

**Response `200`:** Returns updated match with `status: "walkover"`.

---

## 2. Group Standings

> **Read-only from the frontend's perspective.**
> Standings are always written server-side as a side effect of completing a group match.
> There is no POST, PUT, or DELETE on this resource.

### `GET /groups/:group_id/standings`

Returns standings for all pairs in a group, sorted by rank (wins → pd → pf).

**Response `200`:**

```json
{
  "message": "Group standings fetched successfully",
  "data": {
    "items": [
      {
        "pair_id": "...",
        "pair": {
          "player1": {
            "id": "...",
            "name": "Ahmad Fauzi",
            "community": {
              "id": "...",
              "name": "Community A"
            }
          },
          "player2": {
            "id": "...",
            "name": "Rudi Hartono",
            "community": {
              "id": "...",
              "name": "Community B"
            }
          }
        },
        "matches_played": 3,
        "wins": 3,
        "losses": 0,
        "pf": 6,
        "pa": 2,
        "pd": 4,
        "position": 1,
        "tiebreak_method": null
      },
      {
        "pair_id": "...",
        "pair": {
          "player1": {
            "id": "...",
            "name": "Slamet Riyadi",
            "community": {
              "id": "...",
              "name": "Community C"
            }
          },
          "player2": {
            "id": "...",
            "name": "Dani Pratama",
            "community": {
              "id": "...",
              "name": "Community D"
            }
          }
        },
        "matches_played": 3,
        "wins": 2,
        "losses": 1,
        "pf": 5,
        "pa": 3,
        "pd": 2,
        "position": 2,
        "tiebreak_method": null
      }
    ],
    "total": 4,
    "page": 1,
    "limit": 20
  }
}
```

> `position` is `null` until all group matches are complete. `tiebreak_method` is `null` unless positions were assigned arbitrarily.

---

### `POST /brackets/generate`

Generate an entire knockout bracket atomically. Creates all rounds and match shells in the correct order, wires all `next_match_id` chains, and either commits the entire bracket or rolls back completely on any failure. This is the recommended path for standard bracket setup.

**Request:**

```json
{
  "phase_id": "...",
  "rounds": [
    { "name": "Round of 16", "sequence": 1, "match_count": 8 },
    { "name": "Quarterfinal", "sequence": 2, "match_count": 4 },
    { "name": "Semifinal", "sequence": 3, "match_count": 2 },
    { "name": "Final", "sequence": 4, "match_count": 1 }
  ],
  "points_to_win": 21,
  "second_place_slots": 2
}
```

**`second_place_slots` (required):** Number of runner-ups from the group stage that advance directly to the knockout phase. The service uses this to determine how many second-place teams get `direct_knockout` vs `playoff` vs `eliminated` in the rankings computation.

**Response `201`:**

```json
{
  "message": "Bracket generated successfully",
  "data": {
    "phase_id": "...",
    "rounds_created": 4,
    "matches_created": 15,
    "rounds": [
      {
        "id": "...",
        "name": "Round of 16",
        "sequence": 1,
        "matches": [
          { "id": "...", "next_match_id": "...", "next_match_slot": "pair_a" },
          { "id": "...", "next_match_id": "...", "next_match_slot": "pair_b" },
          ...
        ]
      },
      ...
    ]
  }
}
```

---

### `GET /groups/standings`

Returns standings for **all groups** in the tournament in one call.
Useful for rendering a full group stage overview page.

**Response `200`:**

```json
{
  "message": "All group standings fetched successfully",
  "data": {
    "items": [
      {
        "group_id": "...",
        "group_name": "A",
        "standings": [ ... ]
      },
      {
        "group_id": "...",
        "group_name": "B",
        "standings": [ ... ]
      }
    ],
    "total": 10,
    "page": 1,
    "limit": 20
  }
}
```

---

## 3. Second-Place Rankings

> **Read-only from the frontend's perspective.**
> Rankings and advancement decisions are written server-side after all group standings are finalized.

### `GET /second-place-rankings`

Returns all runner-ups ranked against each other across groups.

**Response `200`:**

```json
{
  "message": "Second-place rankings fetched successfully",
  "data": {
    "items": [
      {
        "rank": 1,
        "advancement": "direct_knockout",
        "pair_id": "...",
        "pair": {
          "player1": { "id": "...", "name": "Ahmad Fauzi" },
          "player2": { "id": "...", "name": "Rudi Hartono" }
        },
        "group_id": "...",
        "group_name": "A",
        "standing": {
          "wins": 2,
          "losses": 1,
          "pf": 5,
          "pa": 3,
          "pd": 2
        }
      }
    ],
    "total": 10,
    "page": 1,
    "limit": 20
  }
}
```

> `rank` and `advancement` are `null` until computed.
> `advancement` is one of: `direct_knockout`, `playoff`, `eliminated`.

---

## Route Summary

| Method  | Path                          | Description                          |
| ------- | ----------------------------- | ------------------------------------ |
| `GET`   | `/matches`                    | List matches (filterable)            |
| `GET`   | `/matches/:match_id`          | Get single match                     |
| `POST`  | `/matches`                    | Create match shell (edge cases only) |
| `POST`  | `/brackets/generate`          | Generate knockout bracket atomically |
| `PATCH` | `/matches/:match_id`          | Update scheduling / court            |
| `POST`  | `/matches/:match_id/seed`     | Seed pair(s) into bracket slots      |
| `POST`  | `/matches/:match_id/start`    | Start match                          |
| `POST`  | `/matches/:match_id/complete` | Complete match + advance bracket     |
| `POST`  | `/matches/:match_id/walkover` | Walkover match + advance bracket     |
| `GET`   | `/groups/:group_id/standings` | Standings for one group              |
| `GET`   | `/groups/standings`           | Standings for all groups             |
| `GET`   | `/second-place-rankings`      | All runner-up rankings               |
