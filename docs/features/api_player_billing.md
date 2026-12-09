# Player Billing API Specification

## Overview

This document describes the billing endpoints that provide comprehensive billing information for players and communities within tournaments. The billing system is split into multiple endpoints for better REST design and functional clarity:

1. **Player-specific billing** - Individual player billing details
2. **Community billing** - Aggregated billing for all players in a community
3. **Functional separation** - Outstanding payments, payment receipts, and billing summaries

## Base Paths

```
/tournaments/{tournament_id}/billing/players/{player_id}
/tournaments/{tournament_id}/billing/communities/{community_id}
```

## Response envelope

Billing endpoints use endpoint-specific response wrappers containing only a top-level `data` field; they do not use the standard `message` success envelope. The JSON examples below show the payload inside that `data` field. For example, the player outstanding wire shape is `{"data": {"player_id": "...", "...": "..."}}`.

## Numeric representation

Transaction types, sign rules, and refund, credit, and shuttle semantics are defined canonically in [Financial Ledger: Ledger Semantics](api_financial_ledger.md#ledger-semantics). This document describes the billing read models built on them.

Individual ledger rows store `amount` as a signed 32-bit integer in IDR. Billing outputs that are calculated from multiple rows or priced shuttle usage — paid totals, outstanding totals, required totals, deposit consumption, and community aggregates — are represented as signed 64-bit integers so cumulative IDR values cannot silently wrap or truncate at the 32-bit boundary. Individual receipt rows still expose their stored transaction amount.

## Payment buckets and credit

Billing uses two independent payment buckets:

1. **Registration fee** — positive `registration_fee` transactions pay the tournament registration requirement.
2. **Shuttle usage** — positive `shuttle_deposit` transactions plus positive legacy `other` transactions pay the shuttle deposit requirement and priced shuttle usage. Positive `other` amounts are reported as `overflow_payment`; negative `other` rows remain legacy ledger rows and are not payments.

For each bucket:

```text
outstanding = max(required - paid, 0)
credit      = max(paid - required, 0)
```

Credit is never netted across the registration and shuttle buckets. For example, overpaying registration does not silently satisfy a shuttle shortfall; the response can therefore contain both outstanding amount and credit at the same time. `total_credit` fields are rollups of the bucket credits. This is only the interim DG-09 representation: the API does not refund, carry forward, or settle credit automatically.

Prize ranks do **not** deduct the shuttle-bucket `outstanding`. The deposit is refundable, so the prize deduction is each player's unsettled usage, `max(usage_cost - paid, 0)`, using the same per-player `usage_cost` and shuttle `paid` values as these read models, summed over the pair and capped at the prize gross ([ADR-0014](../adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md)).

**Known divergence (#96).** The shuttle bucket's `required` still adds the tournament's fixed `shuttle_deposit` to usage, but players deposit different amounts and some deposit nothing. The prize deduction deliberately ignores that fixed figure until #96 decides billing's required-deposit semantics. After a payout, a player who never paid a deposit therefore has their usage settled (`remaining_deposit` is `0`) but can still show the fixed deposit as shuttle `outstanding`.

Displaying a prize deduction writes no ledger rows. Marking a prize rank as paid writes one positive `shuttle_deposit` row per player for that player's deduction (plus negative `prize_payout` rows, which are not payments), so the deduction counts toward `deposit_paid` from then on. Voiding the payout soft-deletes those rows and billing returns to its pre-payout figures. See [Financial Ledger](api_financial_ledger.md#prize-interaction).

`remaining_deposit` is the shuttle money available for usage consumption: `shuttle_deposit paid + overflow_payment - shuttle usage cost`. It is informational and is separate from the bucket outstanding/credit calculation.

Outstanding item `due_date` is explicitly `null` until DG-20 defines real due-date semantics. The API does not synthesize the current date.

## Current Transaction Types

Based on the existing transaction_type table:

1. `registration_fee` - Tournament registration fee payment
2. `shuttle_deposit` - Deposit paid for shuttle cock usage
3. `refund` - Refund transactions (negative amounts)
4. `prize_payout` - Prize money payouts (negative amounts)
5. `other` - Other transactions (including shuttle usage and overflow payments)

## Endpoint Specifications

All billing endpoints require authentication and the `admin` or `superadmin` role. Assigned admins are limited to their tournaments. Viewer-role users and public clients have no billing access.

### 1. Player Billing Endpoints

#### GET /tournaments/{tournament_id}/billing/players/{player_id}/outstanding

**Description**: Retrieves outstanding amounts that a player needs to pay.

**Access Control**:

- Requires authentication (JWT token)
- Roles allowed: `admin`, `superadmin`
- Admins can only access billing for tournaments they're assigned to

**Response Structure**:

```json
{
  "player_id": "456e7890-e12b-34d5-a456-426614174000",
  "player_name": "John Doe",
  "community_id": "789e0123-e45b-67d8-a456-426614174000",
  "community_name": "Community A",
  "outstanding_items": [
    {
      "type": "registration_fee",
      "amount": 50000,
      "description": "Tournament registration fee",
      "due_date": null
    },
    {
      "type": "shuttle_deposit",
      "amount": 20000,
      "description": "Shuttle cock deposit",
      "due_date": null
    }
  ],
  "total_outstanding": 70000,
  "total_credit": 0
}
```

#### GET /tournaments/{tournament_id}/billing/players/{player_id}/receipts

**Description**: Retrieves payment receipts for a player (what has been paid).

**Response Structure**:

```json
{
  "player_id": "456e7890-e12b-34d5-a456-426614174000",
  "player_name": "John Doe",
  "community_id": "789e0123-e45b-67d8-a456-426614174000",
  "community_name": "Community A",
  "receipts": [
    {
      "transaction_id": "111e2222-e33b-44d5-a456-426614174000",
      "type": "registration_fee",
      "amount": 50000,
      "payment_method": "transfer",
      "paid_at": "2024-01-15",
      "notes": "Registration fee payment"
    },
    {
      "transaction_id": "222e3333-e44b-55d5-a456-426614174000",
      "type": "shuttle_deposit",
      "amount": 20000,
      "payment_method": "cash",
      "paid_at": "2024-01-15",
      "notes": "Shuttle cock deposit"
    }
  ],
  "total_paid": 70000,
  "total_credit": 0
}
```

#### GET /tournaments/{tournament_id}/billing/players/{player_id}/summary

**Description**: Retrieves complete billing summary for a player (paid + outstanding).

**Response Structure**:

```json
{
  "player_id": "456e7890-e12b-34d5-a456-426614174000",
  "player_name": "John Doe",
  "community_id": "789e0123-e45b-67d8-a456-426614174000",
  "community_name": "Community A",
  "registration_fee": {
    "required": 50000,
    "paid": 50000,
    "outstanding": 0,
    "credit": 0,
    "status": "paid"
  },
  "shuttle_cock_usage": {
    "deposit_required": 20000,
    "deposit_paid": 35000,
    "shuttles_used": 3,
    "deposit_used": 15000,
    "overflow_payment": 0,
    "remaining_deposit": 20000,
    "credit": 0,
    "status": "active"
  },
  "overall_balance": {
    "total_required": 85000,
    "total_paid": 85000,
    "total_outstanding": 0,
    "total_credit": 0,
    "status": "fully_paid"
  }
}
```

### 2. Community Billing Endpoints

#### Community aggregation and pagination

For the paginated outstanding and receipts endpoints, only the per-player `players` rows are page-scoped. The top-level `summary` object is always community-wide and is identical for every page number and page size. The complete community billing summary endpoint is intentionally unpaginated: its `players` array contains every live player in the community, including beyond the first 100.

Billing calculations use grouped aggregate queries for positive transaction amounts and shuttle usage rather than serializing paginated transaction lists. Receipt detail rows are batch-fetched only for players on the requested page. As a result, the number of database statements is constant as the number of players or transactions grows; only the amount of returned detail data changes.

Pagination input is normalized before use: `page` is at least 1 and `page_size` is clamped to the inclusive range 1–100. Empty communities report `total_pages: 0`; page numbers beyond the last page return an empty `players` array with the same community-wide summary.

#### GET /tournaments/{tournament_id}/billing/communities/{community_id}/outstanding

**Description**: Retrieves page-scoped outstanding rows and community-wide outstanding totals for a community.

**Query Parameters**:

- `page` (integer, optional, default: 1) - Page number for player rows; values below 1 normalize to 1
- `page_size` (integer, optional, default: 20) - Player rows per page, clamped to 1–100

**Response Structure**:

```json
{
  "community_id": "789e0123-e45b-67d8-a456-426614174000",
  "community_name": "Community A",
  "summary": {
    "total_players": 25,
    "players_with_outstanding": 8,
    "total_outstanding_amount": 1600000,
    "total_credit_amount": 0
  },
  "players": [
    {
      "player_id": "456e7890-e12b-34d5-a456-426614174000",
      "player_name": "John Doe",
      "total_outstanding": 70000,
      "total_credit": 0,
      "items": [
        {
          "type": "registration_fee",
          "amount": 50000,
          "description": "Tournament registration fee",
          "due_date": null
        },
        {
          "type": "shuttle_deposit",
          "amount": 20000,
          "description": "Shuttle cock deposit",
          "due_date": null
        }
      ]
    }
  ],
  "pagination": {
    "page": 1,
    "page_size": 20,
    "total_items": 25,
    "total_pages": 2
  }
}
```

#### GET /tournaments/{tournament_id}/billing/communities/{community_id}/receipts

**Description**: Retrieves page-scoped payment receipt rows and community-wide payment totals for a community.

**Query Parameters**:

- `page` (integer, optional, default: 1) - Page number for player rows; values below 1 normalize to 1
- `page_size` (integer, optional, default: 20) - Player rows per page, clamped to 1–100

**Response Structure**:
```json
{
  "community_id": "789e0123-e45b-67d8-a456-426614174000",
  "community_name": "Community A",
  "summary": {
    "total_players": 25,
    "players_with_payments": 20,
    "total_paid_amount": 14000000,
    "total_credit_amount": 0
  },
  "players": [
    {
      "player_id": "456e7890-e12b-34d5-a456-426614174000",
      "player_name": "John Doe",
      "total_paid": 70000,
      "total_credit": 0,
      "receipts": [
        {
          "transaction_id": "111e2222-e33b-44d5-a456-426614174000",
          "type": "registration_fee",
          "amount": 50000,
          "payment_method": "transfer",
          "paid_at": "2024-01-15"
        }
      ]
    }
  ],
  "pagination": {
    "page": 1,
    "page_size": 20,
    "total_items": 25,
    "total_pages": 2
  }
}
```

The receipts summary intentionally uses payment-specific field names. `players_with_payments` and `total_paid_amount` are the canonical fields; the misleading outstanding-field aliases are not emitted for this endpoint.

#### GET /tournaments/{tournament_id}/billing/communities/{community_id}/summary

**Description**: Retrieves the complete, intentionally unpaginated billing summary for every live player in a community.

**Response Structure**:

```json
{
  "community_id": "789e0123-e45b-67d8-a456-426614174000",
  "community_name": "Community A",
  "summary": {
    "total_players": 25,
    "registration_fees": {
      "total_required": 1250000,
      "total_paid": 1000000,
      "total_outstanding": 250000,
      "total_credit": 0
    },
    "shuttle_deposits": {
      "total_deposits_paid": 500000,
      "total_deposits_used": 350000,
      "total_overflow_payments": 0,
      "total_remaining": 150000,
      "total_credit": 0
    },
    "overall_balance": {
      "total_required": 1750000,
      "total_paid": 1500000,
      "total_outstanding": 250000,
      "total_credit": 0
    }
  },
  "players": [
    {
      "player_id": "456e7890-e12b-34d5-a456-426614174000",
      "player_name": "John Doe",
      "status": "fully_paid",
      "total_paid": 70000,
      "total_outstanding": 0,
      "total_credit": 0
    }
  ]
}
```

## Business Logic

### Outstanding Payments Calculation

1. **Registration Fee**: Sum all positive `registration_fee` transactions (type = 1), including multiple partial payments.
   - Required amount is the tournament's configured registration fee.
   - Outstanding is `max(required - paid, 0)`.
   - Credit is `max(paid - required, 0)`.
2. **Shuttle Usage**: Sum positive `shuttle_deposit` transactions (type = 2) and positive legacy `other` transactions (type = 5).
   - Required amount is the tournament's configured shuttle deposit plus the cost of shuttle usage recorded on completed or walkover matches.
   - Positive `other` payments are reported as `overflow_payment` and count toward this bucket.
   - Outstanding and credit use the same non-negative bucket formulas.
3. **Bucket independence**: Registration credit does not settle shuttle outstanding, and shuttle credit does not settle registration outstanding. Overall outstanding and overall credit are rollups of the two independent buckets.

### Payment Receipts Processing

1. **Registration Receipts**: All positive `registration_fee` transactions
2. **Shuttle Deposit Receipts**: All positive `shuttle_deposit` transactions
3. **Overflow Receipts**: Positive legacy `other` transactions, which also count as shuttle overflow payments
4. **Non-payment rows**: Negative refund, prize-payout, and legacy shuttle-usage rows are not payment receipts

### Summary Generation

1. **Player Status**: Calculate based on bucketed outstanding vs paid amounts
   - `fully_paid` - No outstanding amounts in either bucket
   - `partially_paid` - Some amounts paid, with outstanding remaining
   - `unpaid` - No payments made
2. **Shuttle Usage Tracking**: Track deposit consumption, overflow payments, and remaining deposit balance
3. **Credit Representation**: Expose bucket-level credit and overall credit rollups without refunding or applying credit automatically
4. **Community Aggregation**: Sum bucketed player data for community-level views; community totals therefore preserve simultaneous outstanding and credit rather than netting them away. For the paginated outstanding and receipts endpoints, these aggregates are community-wide as described under Community Billing Endpoints

## Implementation Requirements

### New DTOs Required

1. **Player Billing DTOs**:
   - `PlayerOutstandingDto` - Outstanding payment details
   - `PlayerReceiptsDto` - Payment receipt details
   - `PlayerBillingSummaryDto` - Complete billing summary

2. **Community Billing DTOs**:
   - `CommunityOutstandingDto` - Community outstanding summary
   - `CommunityReceiptsDto` - Community payment receipts
   - `CommunityBillingSummaryDto` - Complete community billing

3. **Common DTOs**:
   - `OutstandingItemDto` - Individual outstanding item
   - `ReceiptItemDto` - Individual payment receipt
   - `BillingPaginationDto` - Pagination for billing lists

### Repository Changes

- Add aggregate batch methods for positive transaction totals grouped by player and transaction type
- Reuse aggregate shuttle-usage queries for complete player batches
- Add explicit unpaginated community player retrieval for endpoint contracts whose rows are complete rather than page-scoped

### Service Layer Changes

- Create `BillingService` with separate methods for each endpoint
- Implement business logic for outstanding/receipts/summary calculations
- Add validation for player-community relationships

### Handler Changes

- Create `BillingHandler` with 6 endpoint methods
- Implement proper RBAC checks for each endpoint
- Handle pagination and response formatting

## Benefits of This Design

### REST Principles

- **Resource-oriented**: Clear separation between player and community billing
- **HTTP semantics**: GET endpoints for retrieving billing information
- **Scalable**: Easy to add new billing functions (e.g., `/refunds`, `/adjustments`)

### Functional Clarity

- **Outstanding**: Clear view of what needs to be paid
- **Receipts**: Complete payment history for accounting
- **Summary**: Quick overview for decision making

### Use Cases

1. **Tournament organizers**: Check outstanding payments across communities
2. **Tournament staff**: Track payment status of players in assigned tournaments
3. **Accounting staff**: Generate reports and reconcile payments

Players and viewer-role users do not have direct API access to these billing endpoints.

## Error Handling

### HTTP Status Codes

- `200 OK` - Successful billing retrieval
- `400 Bad Request` - Invalid player_id or community_id format
- `401 Unauthorized` - Missing or invalid JWT token
- `403 Forbidden` - User lacks required permissions
- `404 Not Found` - Player or community not found
- `500 Internal Server Error` - Database or server errors

### Error Response Format

```json
{
  "message": "Player not found: 456e7890-e12b-34d5-a456-426614174000",
  "error": {}
}
```

### Integration Tests

- Test complete billing endpoint flow
- Test RBAC authorization
- Test database joins and filtering
- Test error scenarios

### Performance Tests

- Test with large numbers of transactions
- Test concurrent access to billing data
- Validate query performance with appropriate indexes

## Future Enhancements

### Potential Features

1. **Billing Period Filtering** - Add date range parameters for historical billing
2. **Multiple Player Billing** - Support batch billing for multiple players
3. **Billing Export** - CSV/PDF export of billing statements
4. **Payment Reminders** - Automated notifications for outstanding balances
5. **Billing Analytics** - Aggregate billing data for reporting

### Performance Optimizations Needed

**Database Level:**
```sql
-- Critical indexes for performance
CREATE INDEX idx_transaction_tournament_player ON "transaction" (tournament_id, player_id, deleted_at);
CREATE INDEX idx_transaction_tournament_type ON "transaction" (tournament_id, transaction_type, deleted_at);
CREATE INDEX idx_players_tournament_community ON players(tournament_id, community_id, deleted_at);
```

**Application Level:**
1. **Batch Processing** - Fetch all related data in single queries
2. **Pagination** - Keep for API consistency (default 20 players per page)
3. **Caching Strategy** - Cache frequently accessed billing calculations
4. **Async Processing** - Background calculation for large communities

### Benefits of Smaller Communities

**1. Pagination Still Efficient:**
- 20 players per community = 1 page typically, but pagination kept for consistency
- API consumers expect consistent pagination across all endpoints
- Future-proof if communities grow larger

**2. Faster Aggregate Input:**
- Community-wide totals must include every player regardless of the selected page
- Smaller communities still reduce aggregate input rows and unpaginated detail output
- Page size affects returned row detail without changing the correctness of community totals

**3. Better Caching:**
- Smaller data sets cache more efficiently
- Less memory usage per cached page
- Higher cache hit rates due to predictable page sizes
