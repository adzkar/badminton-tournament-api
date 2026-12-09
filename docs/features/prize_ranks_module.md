# Prize Ranks Module

- **Base path:** `/tournaments/{tournament_id}/prize-ranks`
- **Tables:** `prize_rank` (soft delete with explicit restore), bounded by `tournament_prize` configuration
- **Access:** superadmin (full) · admin (assigned tournament only) · viewer (none)

---

## Overview

- Prize ranks record final standings and prize amounts per pair in a tournament.
- All monetary values are **integers in IDR** — no decimals.
- Placement is manual and money is system-calculated ([ADR-0011](../adr/0011-keep-prize-placement-manual-and-derive-prize-money.md), [ADR-0012](../adr/0012-bound-prize-ranks-by-rank-configuration-and-recompute-prize-money-on-read.md), [ADR-0014](../adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md)). Admins submit only `rank` and `pair_id`.
- `gross_amount` is the rank's configured amount from [prize configuration](#prize-configuration). Each pair at a joint rank receives the full amount.
- `shuttle_deduction` is the pair's **unsettled shuttle usage**: per player `max(usage_cost − shuttle_paid, 0)`, where `shuttle_paid` is that player's own positive shuttle deposits plus overflow payments, summed over both players and capped at `gross_amount`. The shuttle deposit is refundable, so the tournament's fixed `shuttle_deposit` is never part of the deduction. This deliberately differs from billing's shuttle `outstanding`, which still requires the fixed deposit until #96.
- `net_amount` = `gross_amount − shuttle_deduction`.
- **Recompute on read:** responses show live values for every unpaid row whose rank has a live configuration, so a shuttle payment, a match correction, or a configuration amount change shows up on the next read. The stored columns are a snapshot refreshed on create, update, and restore. A paid row shows its frozen payout. A row without a live configuration (legacy data, or a soft-deleted row) shows its stored snapshot.
- **Rank bound:** a rank holds at most its configured `max_pairs` live prize ranks. Create, update, and restore check this under a row lock on the configuration, so concurrent requests cannot exceed it.
- **Mark as paid** freezes the amounts and writes the payout ledger rows in one transaction. A paid row is locked until its payout is voided. See [Payout](#payout).
- **No auto-creation:** completing a Final or 3rd-place match does not insert prize ranks.
- **Manual creation/update:** admins POST or PUT prize ranks to choose rank and pair.
- **Explicit restore endpoint.** Soft-deleted rows can be restored without changing their rank or pair. The rank must still be configured and have room.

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
| `/tournaments/{tournament_id}/prize-ranks/{id}/mark-paid` | POST | ✓          | ✓                | ✗      |
| `/tournaments/{tournament_id}/prize-ranks/{id}/void-payout` | POST | ✓          | ✓                | ✗      |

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
| `gross_amount`      | integer | Configured rank amount, in IDR. Live on read until paid          |
| `shuttle_deduction` | integer | Pair's unsettled shuttle usage capped at gross, in IDR. Live on read until paid |
| `net_amount`        | integer | `gross_amount − shuttle_deduction`, in IDR                       |
| `paid_at`           | string? | ISO 8601; set while the payout is frozen and the row is locked   |
| `paid_by`           | uuid?   | User who marked the row as paid                                  |
| `voided_at`         | string? | ISO 8601; set by the last void, cleared by the next mark as paid |
| `voided_by`         | uuid?   | User who voided the last payout                                  |
| `created_at`        | string  | ISO 8601                                                         |
| `deleted_at`        | string? | ISO 8601, nullable                                               |

Resolved via: `prize_rank` → `player_pairs` → `players` (×2) → `communities` (×2), plus the tournament's live `tournament_prize` rows and the billing shuttle breakdown for the listed players (one batched billing calculation per response).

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
        "paid_at": null,
        "paid_by": null,
        "voided_at": null,
        "voided_by": null,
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
        "paid_at": null,
        "paid_by": null,
        "voided_at": null,
        "voided_by": null,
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
    "paid_at": null,
    "paid_by": null,
    "voided_at": null,
    "voided_by": null,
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

Place a pair at a rank.

> **Note:** Placement is manual ([ADR-0011](../adr/0011-keep-prize-placement-manual-and-derive-prize-money.md)): Final and 3rd-place completion never insert prize-rank rows, so manual POST is the only creation path.

**Request payload**

```json
{
  "rank": 1,
  "pair_id": "uuid"
}
```

| Field     | Type    | Required | Rules                                                                                     |
| --------- | ------- | -------- | ----------------------------------------------------------------------------------------- |
| `rank`    | integer | ✓        | ≥ 1; must have a live prize configuration with room below `max_pairs`                     |
| `pair_id` | uuid    | ✓        | Must be a live pair of this tournament, must not already have an active rank entry        |

**Money fields are never accepted.** `gross_amount`, `shuttle_deduction`, `net_amount`, and any other unknown field are rejected with `400`.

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
    "paid_at": null,
    "paid_by": null,
    "voided_at": null,
    "voided_by": null,
    "created_at": "2026-04-26T18:00:00Z",
    "deleted_at": null
  }
}
```

**Response `400` — validation failures**

Validation failures use the standard error body `{"message": "<specific validation message>", "error": {}}`. Possible messages include:

- `Invalid rank: must be >= 1`
- `Rank <n> has no prize configuration for this tournament`
- a JSON deserialization message naming an unknown field such as `gross_amount`

**Response `404`**

A missing or cross-tournament pair uses the standard error body with message `Player pair not found: <uuid>`.

**Response `409`**

```json
{
  "message": "Pair already has an active prize rank entry",
  "error": {}
}
```

or `Rank <n> already holds the configured maximum of <max_pairs> pair(s)`.

---

### `PUT /tournaments/{tournament_id}/prize-ranks/{id}`

Change placement. Both fields are optional; an omitted field keeps its stored value. Every successful update recalculates and stores the amounts for the effective rank and pair. Money fields are rejected with `400`. A paid row returns `409` (`Prize rank <uuid> is paid; void the payout before changing it`).

**Request payload**

```json
{
  "rank": 3,
  "pair_id": "uuid"
}
```

| Field     | Type    | Required | Rules                                                                                       |
| --------- | ------- | -------- | ------------------------------------------------------------------------------------------- |
| `rank`    | integer | ✗        | ≥ 1 if provided. The effective rank must be configured (`400`) and have room (`409`), not counting this row |
| `pair_id` | uuid    | ✗        | Must be a live pair of this tournament if provided; must not already have an active entry   |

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
    "gross_amount": 3000000,
    "shuttle_deduction": 150000,
    "net_amount": 2850000,
    "paid_at": null,
    "paid_by": null,
    "voided_at": null,
    "voided_by": null,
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

Soft-delete a prize rank. Deleting an already-deleted row or a paid row returns `409 Conflict`; a missing or cross-tournament row returns `404 Not Found`.

**Response `200`**

```json
{
  "message": "Prize rank deleted successfully",
  "data": {}
}
```

---

### `POST /tournaments/{tournament_id}/prize-ranks/{id}/restore`

Restore a soft-deleted prize rank's visibility without changing its rank or pair. The stored amounts are refreshed. The rank must still have a live configuration (`400`) and room below `max_pairs` (`409`), and the pair must not hold another live prize rank (`409`). Restoring a row that is not deleted, or a paid row, returns `409 Conflict`; a missing or cross-tournament row returns `404 Not Found`.

**Response `200`:** `PrizeRankDto` in the standard success envelope.

---

### `POST /tournaments/{tournament_id}/prize-ranks/{id}/mark-paid`

Pay out a live prize rank. In one database transaction the row is locked (`SELECT ... FOR UPDATE`), the amounts are recomputed from the rank configuration and the ledger, frozen in the row, and the payout ledger rows are written.

**Request payload**

```json
{
  "payment_method": "cash"
}
```

| Field            | Type   | Required | Rules                                         |
| ---------------- | ------ | -------- | --------------------------------------------- |
| `payment_method` | string | ✓        | `cash` or `transfer`; used on every payout row |

Unknown fields, including money fields, are rejected with `400`.

**Ledger rows** (linked through `transaction.prize_rank_id`; zero amounts produce no row):

| Row | Player | Type | Amount |
| --- | --- | --- | --- |
| Payout | player 1 | `prize_payout` (4) | `−(gross − floor(gross / 2))` |
| Payout | player 2 | `prize_payout` (4) | `−floor(gross / 2)` |
| Deduction | player 1 | `shuttle_deposit` (2) | player 1's unsettled usage |
| Deduction | player 2 | `shuttle_deposit` (2) | player 2's unsettled usage |

When the cap applies (the pair's usage exceeds gross), the capped deduction is split in proportion to each player's usage: player 2 gets `floor(deduction × d2 / (d1 + d2))` and player 1 the rest. Ledger cash out is `gross − deduction = net`, and each deduction row settles that player's own usage in billing.

**Response `200`:** `PrizeRankDto` with the frozen amounts and `paid_at`/`paid_by` set.

**Response `409`:** `Prize rank <uuid> is already marked as paid`. Concurrent requests write the payout exactly once.

**Response `400`:** an invalid `payment_method`, or the rank no longer has a live configuration. **Response `404`:** a missing, soft-deleted, or cross-tournament prize rank.

---

### `POST /tournaments/{tournament_id}/prize-ranks/{id}/void-payout`

Undo a payout. In one transaction under the row lock, every live ledger row linked to the prize rank is soft-deleted, `paid_at`/`paid_by` are cleared, and `voided_at`/`voided_by` are recorded. The row is unlocked and its amounts go live again. Billing and the running balance drop the voided rows; `include_deleted` transaction lists still show them. Marking the rank as paid again writes fresh rows.

No request body.

**Response `200`:** `PrizeRankDto` with live amounts and `voided_at`/`voided_by` set.

**Response `409`:** `Prize rank <uuid> is not paid`. **Response `404`:** a missing, soft-deleted, or cross-tournament prize rank.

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

## Prize Configuration

- **Base path:** `/tournaments/{tournament_id}/prize-configs`
- **Table:** `tournament_prize` (soft delete with explicit restore)
- **Access:** superadmin (full) · admin (assigned tournament only) · viewer (none)

One live row per rank holds the gross `amount` per pair and `max_pairs`, the number of pairs allowed at that rank (default `1`; `2` for a joint third). Configure ranks 1 to N as the tournament needs, for example 1st to 3rd or 1st to 4th.

| Endpoint | Method | Notes |
| --- | --- | --- |
| `/tournaments/{tournament_id}/prize-configs` | GET | List ordered by rank (not paginated); `include_deleted` query flag |
| `/tournaments/{tournament_id}/prize-configs` | POST | `{ "rank": 3, "amount": 500000, "max_pairs": 2 }`; `409` if the rank is already configured |
| `/tournaments/{tournament_id}/prize-configs/{id}` | GET | |
| `/tournaments/{tournament_id}/prize-configs/{id}` | PUT | `{ "amount"?, "max_pairs"? }`; `rank` is not updatable. Lowering `max_pairs` below the live prize ranks at that rank returns `409` |
| `/tournaments/{tournament_id}/prize-configs/{id}` | DELETE | `409` while live prize ranks hold the rank |
| `/tournaments/{tournament_id}/prize-configs/{id}/restore` | POST | `409` if live or the rank is configured again |

Validation: `rank ≥ 1`, `amount ≥ 0`, `max_pairs ≥ 1` (`400`), also enforced by database checks. Live-rank uniqueness is enforced by `uq_tournament_prize_live_tournament_rank`.

---

## Payout

[ADR-0014](../adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) governs payouts.

- **Lock.** A paid row rejects `PUT`, `DELETE`, and restore with `409`. Configuration changes and new payments do not move its frozen amounts. Configuration delete and lowering `max_pairs` are already rejected while live prize ranks hold the rank.
- **Ledger guard.** Payout ledger rows change only through mark as paid and void. Updating, deleting, or restoring one through `/transactions` returns `409`, so a voided row can never be restored individually.
- **Concurrency.** Mark as paid and void lock the same row, so they serialize. The amounts are recomputed after the lock, so a mark as paid that follows a void excludes the voided deduction rows.
- **No netting between partners.** Each player is charged only their own unsettled usage ([ADR-0004](../adr/0004-represent-billing-credit-in-independent-buckets.md)). **Operating practice:** when a pair pays one shared deposit, record it split across both players (for example a 100,000 deposit as 50,000 + 50,000), so each player's surplus or shortfall is their own.
- **Refunds.** A player whose deposit exceeds their usage keeps the surplus as billing credit. Refunding it stays a manual `refund` transaction (DG-09).

---

## Design Notes

**Money is derived, never accepted as input.**

The service derives all three amounts (ADR-0011). Configuration supplies gross, billing supplies each player's unsettled shuttle usage, and `net_amount = gross_amount − shuttle_deduction` is also enforced by the `ck_prize_rank_net_amount` check.

**Deduction source.**

The deduction reuses billing's per-player `usage_cost` and shuttle `paid` values ([ADR-0014](../adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md)) for each of the pair's two players and adds `max(usage_cost − paid, 0)`. One player's surplus does not offset the partner's shortfall. An unpaid fixed deposit is never deducted: the deposit is refundable, so only usage beyond what the player paid is charged. Billing's shuttle bucket still requires the fixed deposit (#96), so its `outstanding` can differ from the prize deduction.

**Soft delete with explicit restore.**

Deleting a prize rank sets `deleted_at`. `POST /tournaments/{tournament_id}/prize-ranks/{id}/restore` clears it, subject to the configuration and pair rules above; restoring a live row returns `409 Conflict`.

**Conflict guard on `pair_id`.**

A pair can only have one active prize rank entry per tournament. The service pre-checks it for a friendly error, and `uq_prize_rank_live_tournament_pair` guarantees it under concurrency.

**Rank values are shared but bounded.**

Multiple pairs can share a rank (joint third), so `rank` has no unique constraint. The configured `max_pairs` bounds it: create, update, and restore lock the rank's `tournament_prize` row with `SELECT ... FOR UPDATE`, count live prize ranks at that rank, and reject the write when the rank is full. Configuration update and delete take the same lock, so they cannot strand assigned ranks.
