# Prize Ranks Module — API Draft

**Base path:** `/tournaments/:tournament_id/prize-ranks`  
**Table:** `prize_ranks` (soft delete · no restore)  
**Access:** superadmin (full) · admin (assigned tournament only) · viewer (none)

---

## Overview

- Prize ranks record final standings and prize amounts per pair in a tournament.
- All monetary values are **integers in IDR** — no decimals.
- `shuttle_deduction` = shuttlecocks used by the pair × `tournaments.shuttle_price`. Calculated by the service and stored.
- `net_amount` = `gross_amount − shuttle_deduction`. Stored (not recomputed on every read).
- **Auto-creation:** when a Final match (or 3rd-place match) is marked `completed`, the service automatically inserts the corresponding `prize_ranks` rows for `rank = 1`, `rank = 2`, and `rank = 3` (joint) based on `winner_id` / `loser_id`.
- **Manual creation/update:** admins can also manually POST or PUT prize ranks for corrections, custom prize configs, or tournaments without a bracket phase.
- **No restore endpoint.** Soft delete is permanent from a user perspective — if a row was deleted by mistake, create a new one.

---

## Permission Matrix

| Endpoint                                      | Method | superadmin | admin (assigned) | viewer |
| --------------------------------------------- | ------ | ---------- | ---------------- | ------ |
| `/tournaments/:tournament_id/prize-ranks`     | GET    | ✓          | ✓                | ✗      |
| `/tournaments/:tournament_id/prize-ranks/:id` | GET    | ✓          | ✓                | ✗      |
| `/tournaments/:tournament_id/prize-ranks`     | POST   | ✓          | ✓                | ✗      |
| `/tournaments/:tournament_id/prize-ranks/:id` | PUT    | ✓          | ✓                | ✗      |
| `/tournaments/:tournament_id/prize-ranks/:id` | DELETE | ✓          | ✓                | ✗      |

---

## PrizeRankDto

All endpoints that return a prize rank use this shape:

| Field               | Type    | Notes                                                            |
| ------------------- | ------- | ---------------------------------------------------------------- |
| `id`                | uuid    |                                                                  |
| `tournament_id`     | uuid    |                                                                  |
| `rank`              | integer | 1 = champion, 2 = runner-up, 3 = joint third, etc.               |
| `pair_id`           | uuid    |                                                                  |
| `player1`           | object  | `{ id, name, community }` — joined from `player_pairs → players` |
| `player2`           | object  | `{ id, name, community }` — joined from `player_pairs → players` |
| `gross_amount`      | integer | Total prize before deductions, in IDR                            |
| `shuttle_deduction` | integer | Shuttlecocks used × `shuttle_price`, in IDR                      |
| `net_amount`        | integer | `gross_amount − shuttle_deduction`, in IDR                       |
| `created_at`        | string  | ISO 8601                                                         |
| `deleted_at`        | string? | ISO 8601, nullable                                               |

Resolved via: `prize_ranks` → `player_pairs` → `players` (×2) → `communities` (×2).  
All lookups are on indexed PK/FK columns — one query per endpoint, no N+1.

---

## Endpoints

---

### `GET /tournaments/:tournament_id/prize-ranks`

List all active prize ranks for a tournament, ordered by `rank ASC`.

**Query params**

| Param   | Type    | Default | Notes     |
| ------- | ------- | ------- | --------- |
| `page`  | integer | `1`     | 1-based   |
| `limit` | integer | `10`    | max `100` |

**Response `200`**

```json
{
  "message": "Prize ranks fetched successfully",
  "data": {
    "items": [
      {
        "id": "uuid",
        "tournament_id": "uuid",
        "rank": 1,
        "pair_id": "uuid",
        "player1": {
          "id": "uuid",
          "name": "Andi Firmansyah",
          "community": "Kiniminton"
        },
        "player2": {
          "id": "uuid",
          "name": "Budi Santoso",
          "community": "SKB"
        },
        "gross_amount": 3000000,
        "shuttle_deduction": 150000,
        "net_amount": 2850000,
        "created_at": "2026-04-26T18:00:00Z",
        "deleted_at": null
      },
      {
        "id": "uuid",
        "tournament_id": "uuid",
        "rank": 2,
        "pair_id": "uuid",
        "player1": {
          "id": "uuid",
          "name": "Candra Wijaya",
          "community": "RMC"
        },
        "player2": {
          "id": "uuid",
          "name": "Doni Herlambang",
          "community": "RMC"
        },
        "gross_amount": 1500000,
        "shuttle_deduction": 180000,
        "net_amount": 1320000,
        "created_at": "2026-04-26T18:00:00Z",
        "deleted_at": null
      }
    ],
    "total": 4,
    "page": 1,
    "limit": 10
  }
}
```

---

### `GET /tournaments/:tournament_id/prize-ranks/:id`

Fetch a single prize rank by ID.

**Response `200`**

```json
{
  "message": "Prize rank fetched successfully",
  "data": {
    "id": "uuid",
    "tournament_id": "uuid",
    "rank": 1,
    "pair_id": "uuid",
    "player1": {
      "id": "uuid",
      "name": "Andi Firmansyah",
      "community": "Kiniminton"
    },
    "player2": {
      "id": "uuid",
      "name": "Budi Santoso",
      "community": "SKB"
    },
    "gross_amount": 3000000,
    "shuttle_deduction": 150000,
    "net_amount": 2850000,
    "created_at": "2026-04-26T18:00:00Z",
    "deleted_at": null
  }
}
```

**Response `404`**

```json
{
  "message": "Prize rank not found",
  "error": "not_found"
}
```

---

### `POST /tournaments/:tournament_id/prize-ranks`

Manually create a prize rank entry. Used for corrections or when prizes are configured outside a bracket flow.

> **Note:** When a Final or 3rd-place match is marked `completed`, the service automatically inserts the corresponding rows. Manual POST is for overrides or custom setups.

**Request payload**

```json
{
  "rank": 1,
  "pair_id": "uuid",
  "gross_amount": 3000000,
  "shuttle_deduction": 150000
}
```

| Field               | Type    | Required | Rules                                                                      |
| ------------------- | ------- | -------- | -------------------------------------------------------------------------- |
| `rank`              | integer | ✓        | ≥ 1                                                                        |
| `pair_id`           | uuid    | ✓        | Must belong to this tournament, must not already have an active rank entry |
| `gross_amount`      | integer | ✓        | ≥ 0, in IDR                                                                |
| `shuttle_deduction` | integer | ✗        | ≥ 0, defaults to `0` if omitted. `net_amount` is derived by the service    |

**`net_amount` is never accepted in the request body** — it is always computed by the service as `gross_amount − shuttle_deduction`.

**Response `201`**

```json
{
  "message": "Prize rank created successfully",
  "data": {
    "id": "uuid",
    "tournament_id": "uuid",
    "rank": 1,
    "pair_id": "uuid",
    "player1": {
      "id": "uuid",
      "name": "Andi Firmansyah",
      "community": "Kiniminton"
    },
    "player2": {
      "id": "uuid",
      "name": "Budi Santoso",
      "community": "SKB"
    },
    "gross_amount": 3000000,
    "shuttle_deduction": 150000,
    "net_amount": 2850000,
    "created_at": "2026-04-26T18:00:00Z",
    "deleted_at": null
  }
}
```

**Response `400` — validation failures**

```json
{
  "message": "Validation failed",
  "error": "rank must be >= 1"
}
```

```json
{
  "message": "Validation failed",
  "error": "gross_amount must be >= 0"
}
```

```json
{
  "message": "Validation failed",
  "error": "shuttle_deduction must be >= 0"
}
```

```json
{
  "message": "Validation failed",
  "error": "shuttle_deduction cannot exceed gross_amount"
}
```

**Response `404`**

```json
{
  "message": "Pair not found or does not belong to this tournament",
  "error": "not_found"
}
```

**Response `409`**

```json
{
  "message": "This pair already has an active prize rank entry",
  "error": "conflict"
}
```

---

### `PUT /tournaments/:tournament_id/prize-ranks/:id`

Update an existing prize rank. All fields are optional — only supplied fields are changed.  
`net_amount` is always recomputed by the service after any update to `gross_amount` or `shuttle_deduction`.

**Request payload**

```json
{
  "rank": 1,
  "pair_id": "uuid",
  "gross_amount": 3500000,
  "shuttle_deduction": 150000
}
```

| Field               | Type    | Required | Rules                                                                             |
| ------------------- | ------- | -------- | --------------------------------------------------------------------------------- |
| `rank`              | integer | ✗        | ≥ 1 if provided                                                                   |
| `pair_id`           | uuid    | ✗        | Must belong to this tournament if provided; must not already have an active entry |
| `gross_amount`      | integer | ✗        | ≥ 0 if provided                                                                   |
| `shuttle_deduction` | integer | ✗        | ≥ 0 if provided; cannot exceed the effective `gross_amount` after update          |

**Response `200`**

```json
{
  "message": "Prize rank updated successfully",
  "data": {
    "id": "uuid",
    "tournament_id": "uuid",
    "rank": 1,
    "pair_id": "uuid",
    "player1": {
      "id": "uuid",
      "name": "Andi Firmansyah",
      "community": "Kiniminton"
    },
    "player2": {
      "id": "uuid",
      "name": "Budi Santoso",
      "community": "SKB"
    },
    "gross_amount": 3500000,
    "shuttle_deduction": 150000,
    "net_amount": 3350000,
    "created_at": "2026-04-26T18:00:00Z",
    "deleted_at": null
  }
}
```

**Response `404`**

```json
{
  "message": "Prize rank not found",
  "error": "not_found"
}
```

**Response `409`**

```json
{
  "message": "This pair already has an active prize rank entry",
  "error": "conflict"
}
```

---

### `DELETE /tournaments/:tournament_id/prize-ranks/:id`

Soft-delete a prize rank. No restore endpoint — if deleted by mistake, create a new entry.

**Response `200`**

```json
{
  "message": "Prize rank deleted successfully",
  "data": null
}
```

**Response `404`**

```json
{
  "message": "Prize rank not found or already deleted",
  "error": "not_found"
}
```

---

## Auto-Creation on Match Completion

When the service marks a match as `completed`, it checks whether the match is a **Final** or **3rd-place match** (determined by `round.name` or `next_match_id IS NULL`):

| Match type      | Rows inserted                                                                 |
| --------------- | ----------------------------------------------------------------------------- |
| Final           | `rank = 1` → `winner_id`; `rank = 2` → `loser_id`                             |
| 3rd-place match | `rank = 3` → `winner_id` (joint third); `rank = 3` → `loser_id` (joint third) |

`shuttle_deduction` is computed per pair: sum of `matches.shuttles_used` across all matches where the pair participated, multiplied by `tournaments.shuttle_price`.

If a prize rank for the pair already exists (active), the auto-creation is skipped to avoid duplicates — admin can manually correct via PUT.

---

## Common Error Responses

**`401` — missing or invalid token**

```json
{
  "message": "Unauthorized",
  "error": "invalid_token"
}
```

**`403` — valid token, insufficient access**

```json
{
  "message": "Forbidden",
  "error": "No access to this tournament"
}
```

---

## Design Notes

**`net_amount` is derived, never accepted as input.**  
The service always computes `net_amount = gross_amount − shuttle_deduction` before writing. Accepting it from the client would risk inconsistency with stored `gross_amount` and `shuttle_deduction`.

**Auto-creation is idempotent.**  
If the Final match triggers auto-creation but a row already exists (e.g. admin pre-created it manually), the service skips insertion rather than failing or overwriting. This prevents double-entries while keeping the manual override path open.

**Shuttle deduction is per-pair, not per-match.**  
On auto-creation, the service aggregates `SUM(shuttles_used)` across all matches where `pair_a_id = pair_id OR pair_b_id = pair_id` for the tournament, then multiplies by `tournaments.shuttle_price`. This total is stored at creation time and does not change when more matches are played (since prize ranks are created at tournament end).

**Soft delete, no restore.**  
Deleting a prize rank sets `deleted_at`. No restore endpoint exists — per the project's general soft-delete policy. If a row was deleted by mistake, create a correcting entry via POST.

**Conflict guard on `pair_id`.**  
A pair can only have one active prize rank entry per tournament. POST and PUT both enforce this via `409 Conflict`. The guard uses `WHERE tournament_id = $1 AND pair_id = $2 AND deleted_at IS NULL`.

**Rank values are not unique-constrained at the DB level.**  
Multiple pairs can share the same rank (e.g. two joint-third entries with `rank = 3`). Uniqueness enforcement, if desired, is left to business logic in the service layer rather than a DB constraint.
