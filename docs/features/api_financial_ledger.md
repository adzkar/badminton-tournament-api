# API Specification: Financial Ledger

This document defines all HTTP endpoints for the **Financial Ledger** module. The ledger is a flat list of transactions scoped to a tournament. There are no periods or grouping entities — categorization is handled entirely by `transaction_type`.

---

## Overview

- All amounts are **signed integers in IDR**: positive = money in, negative = money out.
- Zero amount is rejected at the API boundary.
- `transacted_at` accepts past and current dates and at most the next calendar day relative to the server's UTC date; dates two or more calendar days in the future are rejected.
- **Running balance is never stored** — always computed via SQL window function ordered deterministically by `transacted_at ASC, created_at ASC, id ASC`.
- Categorization uses the `transaction_type` seed table: `1=registration_fee`, `2=shuttle_deposit`, `3=refund`, `4=prize_payout`, `5=other`.

---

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

---

## Key Design Decisions

**`running_balance` is not computed for write responses.** Create and update responses intentionally return `running_balance: null` to avoid a second window-function query on every write. Callers that need the updated balance call `GET /tournaments/{tournament_id}/transactions/{id}`.

**Running balance is a 64-bit aggregate.** Individual ledger rows keep the database `INTEGER` amount contract, but their cumulative tournament-wide balance can exceed the 32-bit range. Read responses therefore expose `running_balance` as a 64-bit integer rather than truncating it to the row-amount width. UUIDs are used only as a deterministic final ordering tie-breaker; their order is not otherwise meaningful.

**`transaction_type` validated against the reference table.** Valid IDs are the rows in `transaction_type` (`1=registration_fee`, `2=shuttle_deposit`, `3=refund`, `4=prize_payout`, `5=other` in the current seed data). Unknown IDs return `TRANSACTION_INVALID_TYPE`; the database also enforces the foreign key. Registration-fee and shuttle-deposit rows must be positive, refund and prize-payout rows must be negative, and legacy `other` rows may use either non-zero sign while DG-08 remains open.

**Transaction dates are bounded by server UTC.** `transacted_at` is a calendar date, not a tournament-window assertion. The API accepts any past or current date and the next calendar day relative to the server's UTC date; dates two or more calendar days in the future are rejected with `TRANSACTION_INVALID_DATE`. The current wire error message is `Transaction date cannot be more than one calendar day in the future`. Create validates the supplied date. Update validates the effective date after applying the partial patch, so a legacy row whose stored date is too far in the future must correct `transacted_at` in the same update before any other field can be changed. Tournament `started_at`/`ended_at` are intentionally not part of this rule because registration and payment can legitimately occur before tournament start and those fields are nullable.

**Soft delete with explicit restore.** Deleting a transaction sets `deleted_at`; `POST /tournaments/{tournament_id}/transactions/{id}/restore` clears that visibility state without altering amounts or payment allocations. The audit trail remains intact because delete/restore never rewrite the ledger row's financial values.

**`amount` cannot be zero.** Rejected at the API boundary with `TRANSACTION_AMOUNT_ZERO`. A zero-amount transaction has no financial meaning.
