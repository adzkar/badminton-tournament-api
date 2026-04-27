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
- Bracket advancement (seeding the winner into the next match) is always done server-side.

---

## 1. Matches

### `GET /matches`

List matches with rich filtering. Primary endpoint for both schedule views and bracket views.

**Query params:**

| Param          | Type         | Description                                        |
| -------------- | ------------ | -------------------------------------------------- |
| `phase_id`     | UUID         | Filter by phase                                    |
| `round_id`     | UUID         | Filter by round                                    |
| `status`       | string       | `pending`, `ongoing`, `completed`, `walkover`      |
| `court_id`     | UUID         | Filter by court                                    |
| `pair_id`      | UUID         | All matches involving this pair (either slot)      |
| `player_id`    | UUID         | All matches involving this player (either slot)    |
| `community_id` | UUID         | All matches involving this community (either slot) |
| `date`         | `YYYY-MM-DD` | Filter by scheduled date                           |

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
        "points_to_win": 21,
        "walkover_reason": null,
        "next_match_id": "...",
        "scheduled_at": "2026-03-15T09:00:00Z",
        "started_at": "2026-03-15T09:05:00Z",
        "completed_at": "2026-03-15T09:42:00Z"
      }
    ],
    "total": 24,
    "page": 1,
    "limit": 20
  }
}
```

> `pair_a` and `pair_b` are `null` when the bracket slot is not yet seeded.
> `winner_id`, `loser_id`, `completed_at` are `null` until the match is resolved.

---

### `GET /matches/:match_id`

Fetch a single match by ID. Same shape as the list item above.

**Response `200`.**

---

### `POST /matches`

Create a match shell (used during bracket generation). Requires admin access.

**Request:**

```json
{
  "round_id": "...",
  "next_match_id": "...",
  "next_match_slot": "pair_a",
  "pair_a_id": null,
  "pair_b_id": null,
  "points_to_win": 21,
  "scheduled_at": null
}
```

> `next_match_id` and `next_match_slot` wire this match into the bracket chain.
> Both pair slots may be `null` at creation time — bracket is seeded separately.

**Response `201`:** Returns the created match object.

---

### `PATCH /matches/:match_id`

Update scheduling or court assignment. For pre-match logistics only.

**Request (any combination of):**

```json
{
  "court_id": "...",
  "scheduled_at": "2026-03-15T09:00:00Z",
  "points_to_win": 21
}
```

**Response `200`:** Returns updated match.

---

### `POST /matches/:match_id/seed`

Assign pair(s) into a match's bracket slots. Used when seeding the bracket after group stage.

**Request:**

```json
{
  "pair_a_id": "...",
  "pair_b_id": "..."
}
```

Either field can be omitted if only one slot is being filled.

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
  "loser_id": "..."
}
```

**Server-side effects:**

- Sets `winner_id`, `loser_id`, `completed_at`, `status = "completed"` on this match.
- If `phase.type = "group"`: recomputes and updates `group_standings` for both pairs (wins, losses, pf, pa, pd). If all group matches are done, also sets `position` (1st/2nd) on standings.
- If `phase.type != "group"`: seeds `winner_id` into the `next_match_id` slot (`pair_a_id` or `pair_b_id`) of the next match.
- If this is the Final (`next_match_id = null`): writes the winner to `prize_ranks`.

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

`walkover_reason` is **required**.

**Server-side effects:** Identical to `/complete`, but `status = "walkover"` and `walkover_reason` is persisted. `loser_id` is derived as the non-winning pair.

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
        "position": 1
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
        "position": 2
      }
    ],
    "total": 4,
    "page": 1,
    "limit": 20
  }
}
```

> `position` is `null` until all group matches are complete.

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

| Method  | Path                          | Description                      |
| ------- | ----------------------------- | -------------------------------- |
| `GET`   | `/matches`                    | List matches (filterable)        |
| `GET`   | `/matches/:match_id`          | Get single match                 |
| `POST`  | `/matches`                    | Create match shell               |
| `PATCH` | `/matches/:match_id`          | Update scheduling / court        |
| `POST`  | `/matches/:match_id/seed`     | Seed pair(s) into bracket slots  |
| `POST`  | `/matches/:match_id/start`    | Start match                      |
| `POST`  | `/matches/:match_id/complete` | Complete match + advance bracket |
| `POST`  | `/matches/:match_id/walkover` | Walkover match + advance bracket |
| `GET`   | `/groups/:group_id/standings` | Standings for one group          |
| `GET`   | `/groups/standings`           | Standings for all groups         |
| `GET`   | `/second-place-rankings`      | All runner-up rankings           |
