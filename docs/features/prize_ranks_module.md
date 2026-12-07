# Prize Ranks Module — API Draft

- **Base path:** `/tournaments/{tournament_id}/prize-ranks`
- **Table:** `prize_ranks` (soft delete with explicit restore)
- **Access:** superadmin (full) · admin (assigned tournament only) · viewer (none)

---

## Overview

- Prize ranks record final standings and prize amounts per pair in a tournament.
- All monetary values are **integers in IDR** — no decimals.
- Decided contract ([ADR-0011](../adr/0011-keep-prize-placement-manual-and-derive-prize-money.md)): placement is manual; `gross_amount` comes from per-tournament, per-rank prize configuration; `shuttle_deduction` is the pair's unpaid shuttle balance capped at gross; neither is admin-editable; "mark as paid" writes the ledger rows and locks the prize rank.
- **Interim until #32:** `gross_amount` and `shuttle_deduction` (default `0`) are still manual input on POST and PUT, and nothing is linked to the ledger.
- `net_amount` = `gross_amount − shuttle_deduction`. Calculated by the service and stored (not recomputed on every read).
- **No auto-creation:** completing a Final or 3rd-place match does not insert prize ranks.
- **Manual creation/update:** admins POST or PUT prize ranks to choose rank and pair.
- **Explicit restore endpoint.** Soft-deleted rows can be restored without changing their rank, pair, or amounts.

---

## Permission Matrix

| Endpoint                                      | Method | superadmin | admin (assigned) | viewer |
| --------------------------------------------- | ------ | ---------- | ---------------- | ------ |
| `/tournaments/{tournament_id}/prize-ranks`     | GET    | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/prize-ranks/{id}` | GET    | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/prize-ranks`     | POST   | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/prize-ranks/{id}` | PUT    | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/prize-ranks/{id}` | DELETE | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/prize-ranks/{id}/restore` | POST | ✓          | ✓                | ✗      |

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
| `gross_amount`      | integer | Total prize before deductions, in IDR. Interim manual input until #32 |
| `shuttle_deduction` | integer | In IDR. Interim manual input; #32 derives it from the unpaid shuttle balance |
| `net_amount`        | integer | `gross_amount − shuttle_deduction`, in IDR                       |
| `created_at`        | string  | ISO 8601                                                         |
| `deleted_at`        | string? | ISO 8601, nullable                                               |

Resolved via: `prize_ranks` → `player_pairs` → `players` (×2) → `communities` (×2).
All lookups are on indexed PK/FK columns — one query per endpoint, no N+1.

---

## Endpoints

---

### `GET /tournaments/{tournament_id}/prize-ranks`

List all active prize ranks for a tournament, ordered by `rank ASC`.

**Query params**

| Param             | Type    | Default | Notes                         |
| ----------------- | ------- | ------- | ----------------------------- |
| `page`            | integer | `1`     | 1-based                       |
| `page_size`       | integer | `10`    | Query rows are capped at 100  |
| `include_deleted` | boolean | `false` | Include soft-deleted rows     |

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

### `GET /tournaments/{tournament_id}/prize-ranks/{id}`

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
  "message": "Prize rank not found: <uuid>",
  "error": {}
}
```

---

### `POST /tournaments/{tournament_id}/prize-ranks`

Manually create a prize rank entry. Used for corrections or when prizes are configured outside a bracket flow.

> **Note:** Placement is manual ([ADR-0011](../adr/0011-keep-prize-placement-manual-and-derive-prize-money.md)): Final and 3rd-place completion never insert prize-rank rows, so manual POST is the only creation path. The amount fields remain interim manual input until #32.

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

**Response `200`**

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

Validation failures use the standard error body `{"message": "<specific validation message>", "error": {}}`. Possible messages include:

- `Invalid rank: must be >= 1`
- `Invalid gross amount: must be >= 0`
- `Invalid shuttle deduction: must be >= 0`
- `Shuttle deduction cannot exceed gross amount`

**Response `404`**

A missing or cross-tournament pair uses the standard error body with message `Player pair not found: <uuid>`.

**Response `409`**

```json
{
  "message": "Pair already has an active prize rank entry",
  "error": {}
}
```

---

### `PUT /tournaments/{tournament_id}/prize-ranks/{id}`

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
  "message": "Prize rank not found: <uuid>",
  "error": {}
}
```

**Response `409`**

```json
{
  "message": "Pair already has an active prize rank entry",
  "error": {}
}
```

---

### `DELETE /tournaments/{tournament_id}/prize-ranks/{id}`

Soft-delete a prize rank. Deleting an already-deleted row returns `409 Conflict`; a missing or cross-tournament row returns `404 Not Found`.

**Response `200`**

```json
{
  "message": "Prize rank deleted successfully",
  "data": {}
}
```

---

### `POST /tournaments/{tournament_id}/prize-ranks/{id}/restore`

Restore a soft-deleted prize rank's visibility without changing its rank, pair, or amounts. Restoring a row that is not deleted returns `409 Conflict`; a missing or cross-tournament row returns `404 Not Found`.

**Response `200`:** `PrizeRankDto` in the standard success envelope.

---

## Common Error Responses

**`401` — missing or invalid token**

```json
{
  "message": "Unauthorized",
  "error": {}
}
```

**`403` — valid token, insufficient access**

```json
{
  "message": "Forbidden",
  "error": {}
}
```

---

## Design Notes

**`net_amount` is derived, never accepted as input.**

The service always computes `net_amount = gross_amount − shuttle_deduction` before writing. Accepting it from the client would risk inconsistency with stored `gross_amount` and `shuttle_deduction`.

**Soft delete with explicit restore.**

Deleting a prize rank sets `deleted_at`. `POST /tournaments/{tournament_id}/prize-ranks/{id}/restore` clears that visibility state without changing rank, pair, or amounts; restoring a live row returns `409 Conflict`.

**Conflict guard on `pair_id`.**

A pair can only have one active prize rank entry per tournament. POST and PUT both enforce this via `409 Conflict`. The guard uses `WHERE tournament_id = $1 AND pair_id = $2 AND deleted_at IS NULL`.

**Rank values are not unique-constrained at the DB level.**

Multiple pairs can share the same rank (e.g. two joint-third entries with `rank = 3`). Uniqueness enforcement, if desired, is left to business logic in the service layer rather than a DB constraint.
