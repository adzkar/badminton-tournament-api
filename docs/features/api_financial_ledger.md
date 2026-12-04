# API Specification: Financial Ledger

This document defines all HTTP endpoints for the **Financial Ledger** module. The ledger is a flat list of transactions scoped to a tournament. There are no periods or grouping entities — categorization is handled entirely by `transaction_type`.

---

## Overview

- All amounts are **signed integers in IDR**: positive = money in, negative = money out.
- Zero amount is rejected at the API boundary.
- **Running balance is never stored** — always computed via SQL window function ordered deterministically by `transacted_at ASC, created_at ASC, id ASC`.
- Categorization uses the `transaction_type` seed table: `1=registration_fee`, `2=shuttle_deposit`, `3=refund`, `4=prize_payout`, `5=other`.

---

## Base Path

```
/api/v1/tournaments/:tournament_id/transactions
```

---

## RBAC

| Role         | Access                                  |
| ------------ | --------------------------------------- |
| `superadmin` | Full access                             |
| `admin`      | Full access (assigned tournaments only) |
| `viewer`     | Read only                               |

---

## TransactionDto

All endpoints that return a transaction use this shape:

| Field                   | Type    | Notes                                        |
| ----------------------- | ------- | -------------------------------------------- |
| `id`                    | uuid    |                                              |
| `tournament_id`         | uuid    |                                              |
| `player_id`             | uuid    |                                              |
| `player_name`           | string  | Joined from `players`                        |
| `transaction_type`      | integer | 1–5                                          |
| `transaction_type_name` | string  | e.g. `"registration_fee"`                    |
| `payment_method`        | string  | `"transfer"` or `"cash"`                     |
| `amount`                | integer | Signed IDR. Positive = in, negative = out    |
| `running_balance`       | integer | 64-bit cumulative tournament balance up to this row |
| `notes`                 | string? | Nullable                                     |
| `transacted_at`         | date    | `YYYY-MM-DD`                                 |
| `created_by`            | uuid    |                                              |
| `created_at`            | string  | ISO 8601                                     |
| `updated_at`            | string  | ISO 8601                                     |
| `deleted_at`            | string? | ISO 8601, nullable                           |

---

## Endpoints

### `GET /tournaments/:tournament_id/transactions`

Returns a paginated list of transactions ordered deterministically by `transacted_at ASC, created_at ASC, id ASC`.

**Auth:** Required (admin, superadmin, viewer)

**Query Parameters:**

| Parameter          | Type    | Default | Notes                   |
| ------------------ | ------- | ------- | ----------------------- |
| `page`             | integer | 1       |                         |
| `page_size`        | integer | 10      | Max 100                 |
| `player_id`        | uuid    | —       | Filter by player        |
| `transaction_type` | integer | —       | Filter by type ID (1–5) |
| `include_deleted`  | boolean | false   |                         |

**Response `200 OK`:**

```json
{
  "results": [
    /* TransactionDto[] */
  ],
  "page": 1,
  "page_size": 10,
  "total": 24
}
```

---

### `GET /tournaments/:tournament_id/transactions/:id`

Returns a single transaction by ID.

**Auth:** Required (admin, superadmin, viewer)

**Response `200 OK`:** `TransactionDto`

**Errors:**

| Code | Error Code              | Condition                   |
| ---- | ----------------------- | --------------------------- |
| 404  | `TRANSACTION_NOT_FOUND` | No transaction with this ID |

---

### `POST /tournaments/:tournament_id/transactions`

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
| `transacted_at`    | date    | Yes      | `YYYY-MM-DD`                   |

**Response `201 Created`:** `TransactionDto` (without `running_balance` — omitted to avoid a second window-function query on every write)

**Errors:**

| Code | Error Code                           | Condition                              |
| ---- | ------------------------------------ | -------------------------------------- |
| 400  | `TRANSACTION_EMPTY_REQUIRED_FIELD`   | Any required field is missing or blank |
| 400  | `TRANSACTION_INVALID_TYPE`           | `transaction_type` does not reference `transaction_type`          |
| 400  | `TRANSACTION_INVALID_PAYMENT_METHOD` | Not `"transfer"` or `"cash"`           |
| 400  | `TRANSACTION_AMOUNT_ZERO`            | `amount` is zero                       |
| 400  | `TRANSACTION_INVALID_AMOUNT_FOR_TYPE` | Amount sign conflicts with the type    |
| 404  | `PLAYER_NOT_FOUND`                   | `player_id` not found in tournament    |

---

### `PUT /tournaments/:tournament_id/transactions/:id`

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
| `transacted_at`    | date    | No       | `YYYY-MM-DD`                  |

**Response `200 OK`:** `TransactionDto` (without `running_balance`)

**Errors:**

| Code | Error Code                           | Condition                               |
| ---- | ------------------------------------ | --------------------------------------- |
| 400  | `TRANSACTION_INVALID_TYPE`           | `transaction_type` does not reference `transaction_type`           |
| 400  | `TRANSACTION_INVALID_PAYMENT_METHOD` | Not `"transfer"` or `"cash"`            |
| 400  | `TRANSACTION_AMOUNT_ZERO`            | `amount` is zero                        |
| 400  | `TRANSACTION_INVALID_AMOUNT_FOR_TYPE` | Amount sign conflicts with the type     |
| 404  | `TRANSACTION_NOT_FOUND`              | No transaction with this ID             |
| 404  | `PLAYER_NOT_FOUND`                   | New `player_id` not found in tournament |
| 409  | `TRANSACTION_ALREADY_DELETED`        | Transaction is soft-deleted             |

---

### `DELETE /tournaments/:tournament_id/transactions/:id`

Soft-deletes a transaction.

**Auth:** Required (admin, superadmin)

**Response `204 No Content`**

**Errors:**

| Code | Error Code                    | Condition                   |
| ---- | ----------------------------- | --------------------------- |
| 404  | `TRANSACTION_NOT_FOUND`       | No transaction with this ID |
| 409  | `TRANSACTION_ALREADY_DELETED` | Already soft-deleted        |

---

## Key Design Decisions

**`running_balance` omitted from write responses.** Create and update responses intentionally omit it to avoid a second window-function query on every write. Callers that need the updated balance call `GET /transactions/:id`.

**Running balance is a 64-bit aggregate.** Individual ledger rows keep the database `INTEGER` amount contract, but their cumulative tournament-wide balance can exceed the 32-bit range. Read responses therefore expose `running_balance` as a 64-bit integer rather than truncating it to the row-amount width. UUIDs are used only as a deterministic final ordering tie-breaker; their order is not otherwise meaningful.

**`transaction_type` validated against the reference table.** Valid IDs are the rows in `transaction_type` (`1=registration_fee`, `2=shuttle_deposit`, `3=refund`, `4=prize_payout`, `5=other` in the current seed data). Unknown IDs return `TRANSACTION_INVALID_TYPE`; the database also enforces the foreign key. Registration-fee and shuttle-deposit rows must be positive, refund and prize-payout rows must be negative, and legacy `other` rows may use either non-zero sign while DG-08 remains open.

**Soft delete, no restore.** Deleting a transaction sets `deleted_at`. There is no restore endpoint — if a transaction was deleted by mistake, create a correcting entry instead. This keeps the audit trail intact and avoids a dedicated restore path.

**`amount` cannot be zero.** Rejected at the API boundary with `TRANSACTION_AMOUNT_ZERO`. A zero-amount transaction has no financial meaning.
