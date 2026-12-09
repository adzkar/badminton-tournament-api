# API Specification: Financial Ledger

This document defines all HTTP endpoints for the **Financial Ledger** module. The ledger is a flat list of transactions scoped to a tournament. There are no periods or grouping entities — categorization is handled entirely by `transaction_type`.

---

## Overview

- All amounts are **signed integers in IDR**: positive = money in, negative = money out.
- Zero amount is rejected at the API boundary.
- `transacted_at` accepts past and current dates and at most the next calendar day relative to the server's UTC date; dates two or more calendar days in the future are rejected.
- **Running balance is never stored** — always computed via SQL window function ordered deterministically by `transacted_at ASC, created_at ASC, id ASC`.
- Categorization uses the `transaction_type` seed table: `1=registration_fee`, `2=shuttle_deposit`, `3=refund`, `4=prize_payout`, `5=other`.

This document is the canonical **ledger semantics** reference: transaction types, the sign matrix, payment, refund, and adjustment semantics, how overpayment is represented, running-balance ordering, and shuttle and prize interactions. Billing read models are documented in [Player Billing](api_player_billing.md). They follow the semantics below and do not redefine them.

---

## Ledger Semantics

### Transaction types and sign matrix

`amount` is a signed `INTEGER` in IDR. Zero is rejected by the API (`TRANSACTION_AMOUNT_ZERO`) and by the database (`ck_transaction_amount_nonzero`). The type/sign pairing is enforced by the API on create and on the effective `(type, amount)` after a partial update, and by the database through `ck_transaction_type_sign`.

| ID | Name | Required sign | Meaning | Status |
| --- | --- | --- | --- | --- |
| 1 | `registration_fee` | positive | Registration payment received from the player | Final |
| 2 | `shuttle_deposit` | positive | Shuttle deposit received from the player | Final |
| 3 | `refund` | negative | Money returned to the player | Final for sign. Settlement meaning is incomplete (see Refunds). |
| 4 | `prize_payout` | negative | Prize money paid out | Final. Rows written by mark as paid are linked to their prize rank (see Prize interaction). |
| 5 | `other` | positive **or** negative | Legacy type with an overloaded documented meaning: negative = shuttle usage, positive = overflow or manual payment | **Incomplete, pending DG-08.** Either non-zero sign is accepted. No reclassification or new types have been introduced. |

`transaction_type` is a `SMALLINT` foreign key to the seed-only `transaction_type(id SMALLINT PK, name VARCHAR UNIQUE)` table. Unknown IDs return `TRANSACTION_INVALID_TYPE`.

### Payments

The billing read models count **positive** rows only as payments:

- positive `registration_fee` pays the registration bucket;
- positive `shuttle_deposit` and positive legacy `other` pay the shuttle bucket. Positive `other` is reported as `overflow_payment`.

Negative rows (refunds, prize payouts, negative legacy `other`) are never payments and are not subtracted from paid totals.

### Overpayment and credit

Overpayment is represented under [ADR-0004](../adr/0004-represent-billing-credit-in-independent-buckets.md): each bucket reports `outstanding = max(required - paid, 0)` and `credit = max(paid - required, 0)`. Credit is never netted across the registration and shuttle buckets, and a response can show outstanding and credit at the same time. **Incomplete, pending DG-09:** the API does not refund, carry forward, or apply credit automatically.

### Refunds

A `refund` row lowers the tournament running balance. It does not lower a player's billing paid totals or credit, because billing counts positive rows only. Whether and how a refund settles reported credit is part of the open DG-09 settlement decision. Until then, operators must read refund rows next to billing credit rather than expecting the credit to clear.

### Adjustments and corrections

There is no dedicated adjustment type. A mistaken row is corrected in one of three ways:

- update it in place (the effective type/sign and date rules are revalidated);
- soft-delete it, which removes it from running balances and billing;
- add a compensating row of an appropriate type.

Delete and restore change visibility only and never rewrite financial values. Rows linked to a prize payout (`prize_rank_id` set) are the exception to manual correction: updating, deleting, or restoring them through `/transactions` returns `409`, and only mark as paid and void change them (see Prize interaction). See [Soft-Delete Visibility Rules](../soft_delete_visibility.md). Manual adjustments that fit no type are currently recorded as legacy `other` rows, which is part of the DG-08 ambiguity.

### Running-balance ordering

The running balance is never stored. Reads compute it per tournament over **live rows only** with `SUM(amount) OVER (PARTITION BY tournament_id ORDER BY transacted_at, created_at, id)`, returned as a 64-bit integer. The `id` tie-breaker exists only for determinism. Deleted rows listed with `include_deleted=true` and create/update responses return `running_balance: null`.

### Shuttle interaction

Billing prices shuttle usage as `shuttles_used × tournaments.shuttle_price`. For each player, `shuttles_used` is summed over that tournament's matches with status `completed` or `walkover` in which the player appears in any participant snapshot column (`player_a_id`, `player_a2_id`, `player_b_id`, `player_b2_id`; see [ADR-0010](../adr/0010-materialize-match-participant-snapshots-at-assignment-writes.md)). Each participating player is charged the match's full shuttle count. The shuttle bucket requires the tournament `shuttle_deposit` plus this usage cost.

Per [ADR-0011](../adr/0011-keep-prize-placement-manual-and-derive-prize-money.md) (DG-18), `shuttle_price` is the price per player per shuttle. The walkover endpoint accepts an optional non-negative `shuttles_used` and keeps the stored value when it is omitted. Usage cost stays derived: no shuttle-usage ledger rows are created automatically, and billing does not consume manual legacy `other` rows. Correcting `shuttles_used` through `correct-score` on a completed match changes derived billing figures on the next read. Walkover matches are not correctable (DG-17).

### Prize interaction

Per [ADR-0011](../adr/0011-keep-prize-placement-manual-and-derive-prize-money.md) (DG-10), placement is manual and correcting a final or third-place result does not adjust prize ranks or payouts; the correction response returns `manual_prize_review_required` and the structured log records it (see [Match State Machine](../match_state_machine.md#correction-audit-and-observability)). Prize money is system-calculated ([ADR-0012](../adr/0012-bound-prize-ranks-by-rank-configuration-and-recompute-prize-money-on-read.md), [ADR-0014](../adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md)): `gross_amount` comes from the rank's `tournament_prize` configuration, and `shuttle_deduction` is the pair's unsettled shuttle usage, capped at gross.

**Deduction base.** The shuttle deposit is refundable. Per player the deduction is `max(usage_cost − shuttle_paid, 0)`, where `usage_cost` is the derived usage above and `shuttle_paid` is that player's own positive `shuttle_deposit` plus positive `other` (overflow) rows. The pair's deduction is player 1 + player 2. The tournament's fixed `shuttle_deposit` is not used, so this deliberately differs from the shuttle bucket's `required`/`outstanding`, which still adds the fixed deposit until #96 resolves it.

**No netting between partners** ([ADR-0004](../adr/0004-represent-billing-credit-in-independent-buckets.md)). One player's surplus never offsets the partner's shortfall. Operating practice: record a deposit paid jointly by a pair split across both players (for example 100,000 as 50,000 + 50,000).

**Mark as paid** (`POST /tournaments/{tournament_id}/prize-ranks/{id}/mark-paid`) writes, in one transaction under the prize rank's row lock, rows linked through `transaction.prize_rank_id`:

- `prize_payout` (type 4, negative) totalling `−gross`: player 2 receives `floor(gross / 2)` and player 1 the remainder;
- one positive `shuttle_deposit` (type 2) row per player for that player's own deduction share. When the gross cap applies, player 2's share is `floor(deduction × d2 / (d1 + d2))` and player 1 receives the rest.

Zero amounts produce no row. Ledger cash out is `gross − deduction = net`, and each type-2 row counts as shuttle paid, so the player's usage is settled in billing. The prize rank freezes the amounts and is locked.

**Void** (`POST .../void-payout`) soft-deletes every live row linked to the prize rank, records `voided_at`/`voided_by`, and unlocks it. Billing and the running balance drop the voided rows; `include_deleted` lists still show them. This replaces ADR-0011's offsetting-rows design. A voided row can never be restored individually; marking the rank as paid again writes fresh rows.

**Refunds** of an unused deposit stay manual `refund` rows (DG-09).

## Base Path

```
/tournaments/{tournament_id}/transactions
```

---

## RBAC

| Role         | Access                                  |
| ------------ | --------------------------------------- |
| `superadmin` | Full access                             |
| `admin`      | Full access (assigned tournaments only) |
| `viewer`     | No access                               |

---

## TransactionDto

All endpoints that return a transaction use this shape:

| Field                   | Type    | Notes                                        |
| ----------------------- | ------- | -------------------------------------------- |
| `id`                    | uuid    |                                              |
| `tournament_id`         | uuid    |                                              |
| `player_id`             | uuid    |                                              |
| `player_name`           | string  | Joined from `players`                        |
| `community_name`        | string  | Joined through the player's community        |
| `transaction_type`      | integer | 1–5                                          |
| `transaction_type_name` | string  | e.g. `"registration_fee"`                    |
| `payment_method`        | string  | `"transfer"` or `"cash"`                     |
| `amount`                | integer | Signed IDR. Positive = in, negative = out    |
| `running_balance`       | integer? | 64-bit cumulative balance on reads; `null` when not computed for write responses |
| `notes`                 | string? | Nullable                                     |
| `transacted_at`         | date    | `YYYY-MM-DD`                                 |
| `created_by`            | uuid    |                                              |
| `created_at`            | string  | ISO 8601                                     |
| `updated_at`            | string  | ISO 8601                                     |
| `deleted_at`            | string? | ISO 8601, nullable                           |
| `prize_rank_id`         | uuid?   | Set on rows written by a prize payout; such rows change only through mark as paid and void |

---

## Endpoints

Successful responses use the standard `{"message": "...", "data": ...}` envelope and HTTP 200, including create, delete, and restore operations under [ADR-0005](../adr/0005-preserve-http-200-success-compatibility.md). When a section names `TransactionDto` without showing the full body, it describes the `data` payload. Error tables use domain error names for readability; the current wire error body is `{"message": "...", "error": {}}` rather than a machine-readable error-code field.

### `GET /tournaments/{tournament_id}/transactions`

Returns a paginated list of transactions ordered deterministically by `transacted_at ASC, created_at ASC, id ASC`.

**Auth:** Required (admin, superadmin)

**Query Parameters:**

| Parameter          | Type    | Default | Notes                        |
| ------------------ | ------- | ------- | ---------------------------- |
| `page`             | integer | 1       |                              |
| `page_size`        | integer | 10      | Query rows are capped at 100 |
| `search`           | string  | —       | Case-insensitive match on player name or transaction notes |
| `player_id`        | uuid    | —       | Filter by player             |
| `community_id`     | uuid    | —       | Filter by community          |
| `transaction_type` | integer | —       | Filter by type ID (1–5)      |
| `include_deleted`  | boolean | false   |                              |

**Response `200 OK`:**

```json
{
  "message": "Transactions retrieved successfully",
  "data": {
    "items": [
      /* TransactionDto[] */
    ],
    "total": 24,
    "page": 1,
    "limit": 10
  }
}
```

---

### `GET /tournaments/{tournament_id}/transactions/{id}`

Returns a single transaction by ID.

**Auth:** Required (admin, superadmin)

**Response `200 OK`:** `TransactionDto`

**Errors:**

| Code | Error Code              | Condition                   |
| ---- | ----------------------- | --------------------------- |
| 404  | `TRANSACTION_NOT_FOUND` | No transaction with this ID |

---

### `POST /tournaments/{tournament_id}/transactions`

Creates a new transaction.

**Auth:** Required (admin, superadmin)

**Request Body:**

| Field              | Type    | Required | Notes                          |
| ------------------ | ------- | -------- | ------------------------------ |
| `player_id`        | uuid    | Yes      | Must belong to this tournament |
| `transaction_type` | integer | Yes      | Must reference a row in `transaction_type`  |
| `payment_method`   | string  | Yes      | `"transfer"` or `"cash"`       |
| `amount`           | integer | Yes      | Signed IDR, cannot be zero     |
| `notes`            | string  | No       |                                |
| `transacted_at`    | date    | Yes      | `YYYY-MM-DD`; no more than one calendar day after the server UTC date |

**Response `200 OK`:** `TransactionDto` with `running_balance: null` because the write path does not perform a second window-function query

**Errors:**

| Code | Error Code                           | Condition                              |
| ---- | ------------------------------------ | -------------------------------------- |
| 400  | `TRANSACTION_EMPTY_REQUIRED_FIELD`   | Any required field is missing or blank |
| 400  | `TRANSACTION_INVALID_TYPE`           | `transaction_type` does not reference `transaction_type`          |
| 400  | `TRANSACTION_INVALID_PAYMENT_METHOD` | Not `"transfer"` or `"cash"`           |
| 400  | `TRANSACTION_AMOUNT_ZERO`            | `amount` is zero                       |
| 400  | `TRANSACTION_INVALID_AMOUNT_FOR_TYPE` | Amount sign conflicts with the type    |
| 400  | `TRANSACTION_INVALID_DATE`           | `transacted_at` is more than one calendar day after the server UTC date |
| 404  | `PLAYER_NOT_FOUND`                   | `player_id` not found in tournament    |

---

### `PUT /tournaments/{tournament_id}/transactions/{id}`

Updates an existing transaction. All fields are optional — only supplied fields are updated.

**Auth:** Required (admin, superadmin)

**Request Body:**

| Field              | Type    | Required | Notes                         |
| ------------------ | ------- | -------- | ----------------------------- |
| `player_id`        | uuid    | No       |                               |
| `transaction_type` | integer | No       | Must reference a row in `transaction_type` |
| `payment_method`   | string  | No       | `"transfer"` or `"cash"`      |
| `amount`           | integer | No       | Signed IDR, cannot be zero    |
| `notes`            | string  | No       |                               |
| `transacted_at`    | date    | No       | `YYYY-MM-DD`; the effective date must be no more than one calendar day after the server UTC date |

**Response `200 OK`:** `TransactionDto` with `running_balance: null`

**Errors:**

| Code | Error Code                           | Condition                               |
| ---- | ------------------------------------ | --------------------------------------- |
| 400  | `TRANSACTION_INVALID_TYPE`           | `transaction_type` does not reference `transaction_type`           |
| 400  | `TRANSACTION_INVALID_PAYMENT_METHOD` | Not `"transfer"` or `"cash"`            |
| 400  | `TRANSACTION_AMOUNT_ZERO`            | `amount` is zero                        |
| 400  | `TRANSACTION_INVALID_AMOUNT_FOR_TYPE` | Amount sign conflicts with the type     |
| 400  | `TRANSACTION_INVALID_DATE`           | The effective `transacted_at` is more than one calendar day after the server UTC date |
| 404  | `TRANSACTION_NOT_FOUND`              | No active transaction with this ID (missing and soft-deleted rows are indistinguishable on update) |
| 404  | `PLAYER_NOT_FOUND`                   | New `player_id` not found in tournament |
| 409  | `TRANSACTION_LINKED_TO_PRIZE_PAYOUT` | Row belongs to a prize payout; void the prize rank's payout instead (ADR-0014) |

---

### `DELETE /tournaments/{tournament_id}/transactions/{id}`

Soft-deletes a transaction.

**Auth:** Required (admin, superadmin)

**Response `200 OK`:**

```json
{
  "message": "Transaction deleted successfully",
  "data": {}
}
```

**Errors:**

| Code | Error Code                    | Condition                   |
| ---- | ----------------------------- | --------------------------- |
| 404  | `TRANSACTION_NOT_FOUND`       | No transaction with this ID |
| 409  | `TRANSACTION_ALREADY_DELETED` | Already soft-deleted        |
| 409  | `TRANSACTION_LINKED_TO_PRIZE_PAYOUT` | Row belongs to a prize payout; void the prize rank's payout instead (ADR-0014) |

---

### `POST /tournaments/{tournament_id}/transactions/{id}/restore`

Restores a soft-deleted transaction's visibility without changing its type, amount, payment method, player, or transaction date. Restore does not revalidate the stored `transacted_at` because the request supplies no replacement date; a soft-deleted legacy row with a far-future date can therefore return to the active ledger unchanged, and any later update must correct that date.

**Auth:** Required (admin, superadmin)

**Response `200 OK`:** `TransactionDto` with `running_balance` computed

**Errors:**

| Code | Error Code               | Condition                   |
| ---- | ------------------------ | --------------------------- |
| 404  | `TRANSACTION_NOT_FOUND`  | No transaction with this ID |
| 409  | `TRANSACTION_NOT_DELETED` | Transaction is not deleted  |
| 409  | `TRANSACTION_LINKED_TO_PRIZE_PAYOUT` | Row belongs to a prize payout; void or mark the prize rank as paid instead (ADR-0014) |

---

## Key Design Decisions

**`running_balance` is not computed for write responses.** Create and update responses intentionally return `running_balance: null` to avoid a second window-function query on every write. Callers that need the updated balance call `GET /tournaments/{tournament_id}/transactions/{id}`.

**Running balance is a 64-bit aggregate.** Individual ledger rows keep the database `INTEGER` amount contract, but their cumulative tournament-wide balance can exceed the 32-bit range. Read responses therefore expose `running_balance` as a 64-bit integer rather than truncating it to the row-amount width. UUIDs are used only as a deterministic final ordering tie-breaker; their order is not otherwise meaningful.

**`transaction_type` validated against the reference table.** Valid IDs are the rows in `transaction_type` (`1=registration_fee`, `2=shuttle_deposit`, `3=refund`, `4=prize_payout`, `5=other` in the current seed data). Unknown IDs return `TRANSACTION_INVALID_TYPE`; the database also enforces the foreign key. Registration-fee and shuttle-deposit rows must be positive, refund and prize-payout rows must be negative, and legacy `other` rows may use either non-zero sign while DG-08 remains open.

**Transaction dates are bounded by server UTC.** `transacted_at` is a calendar date, not a tournament-window assertion. The API accepts any past or current date and the next calendar day relative to the server's UTC date; dates two or more calendar days in the future are rejected with `TRANSACTION_INVALID_DATE`. The current wire error message is `Transaction date cannot be more than one calendar day in the future`. Create validates the supplied date. Update validates the effective date after applying the partial patch, so a legacy row whose stored date is too far in the future must correct `transacted_at` in the same update before any other field can be changed. Tournament `started_at`/`ended_at` are intentionally not part of this rule because registration and payment can legitimately occur before tournament start and those fields are nullable.

**Soft delete with explicit restore.** Deleting a transaction sets `deleted_at`; `POST /tournaments/{tournament_id}/transactions/{id}/restore` clears that visibility state without altering amounts or payment allocations. The audit trail remains intact because delete/restore never rewrite the ledger row's financial values.

**`amount` cannot be zero.** Rejected at the API boundary with `TRANSACTION_AMOUNT_ZERO`. A zero-amount transaction has no financial meaning.
