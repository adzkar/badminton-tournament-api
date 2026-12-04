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

## Numeric representation

Individual ledger rows store `amount` as a signed 32-bit integer in IDR. Billing outputs that are calculated from multiple rows or priced shuttle usage — paid totals, outstanding totals, required totals, deposit consumption, and community aggregates — are represented as signed 64-bit integers so cumulative IDR values cannot silently wrap or truncate at the 32-bit boundary. Individual receipt rows still expose their stored transaction amount.

## Current Transaction Types

Based on the existing transaction_type table:

1. `registration_fee` - Tournament registration fee payment
2. `shuttle_deposit` - Deposit paid for shuttle cock usage
3. `refund` - Refund transactions (negative amounts)
4. `prize_payout` - Prize money payouts (negative amounts)
5. `other` - Other transactions (including shuttle usage and overflow payments)

## Endpoint Specifications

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
      "due_date": "2024-01-20"
    },
    {
      "type": "shuttle_deposit",
      "amount": 20000,
      "description": "Shuttle cock deposit",
      "due_date": "2024-01-15"
    }
  ],
  "total_outstanding": 70000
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
  "total_paid": 70000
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
    "status": "paid"
  },
  "shuttle_cock_usage": {
    "deposit_required": 20000,
    "deposit_paid": 20000,
    "deposit_used": 15000,
    "overflow_payment": 0,
    "remaining_deposit": 5000,
    "status": "active"
  },
  "overall_balance": {
    "total_required": 70000,
    "total_paid": 70000,
    "total_outstanding": 0,
    "status": "fully_paid"
  }
}
```

### 2. Community Billing Endpoints

#### GET /tournaments/{tournament_id}/billing/communities/{community_id}/outstanding

**Description**: Retrieves outstanding billing for all players in a community.

**Query Parameters**:

- `page` (integer, optional, default: 1) - Page number for pagination
- `page_size` (integer, optional, default: 20) - Items per page (max 100)

**Response Structure**:

````json
{
  "community_id": "789e0123-e45b-67d8-a456-426614174000",
  "community_name": "Community A",
  "summary": {
    "total_players": 25,
    "players_with_outstanding": 8,
    "total_outstanding_amount": 1600000
  },
  "players": [
    {
      "player_id": "456e7890-e12b-34d5-a456-426614174000",
      "player_name": "John Doe",
      "total_outstanding": 70000,
      "items": [
        {
          "type": "registration_fee",
          "amount": 50000
        },
        {
          "type": "shuttle_deposit",
          "amount": 20000
        }
      ]
    }
  ]
}
```

#### GET /tournaments/{tournament_id}/billing/communities/{community_id}/receipts

**Description**: Retrieves payment receipts for all players in a community.

**Response Structure**:
```json
{
  "community_id": "789e0123-e45b-67d8-a456-426614174000",
  "community_name": "Community A",
  "summary": {
    "total_players": 25,
    "players_with_payments": 20,
    "total_paid_amount": 14000000
  },
  "players": [
    {
      "player_id": "456e7890-e12b-34d5-a456-426614174000",
      "player_name": "John Doe",
      "total_paid": 70000,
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
    "total_items": 20,
    "total_pages": 1
  }
}
```

#### GET /tournaments/{tournament_id}/billing/communities/{community_id}/summary

**Description**: Retrieves complete billing summary for a community.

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
      "total_outstanding": 250000
    },
    "shuttle_deposits": {
      "total_deposits_paid": 500000,
      "total_deposits_used": 350000,
      "total_remaining": 150000
    },
    "overall_balance": {
      "total_required": 1750000,
      "total_paid": 1500000,
      "total_outstanding": 250000
    }
  },
  "players": [
    {
      "player_id": "456e7890-e12b-34d5-a456-426614174000",
      "player_name": "John Doe",
      "status": "fully_paid",
      "total_paid": 70000,
      "total_outstanding": 0
    }
  ]
}
```

## Business Logic

### Outstanding Payments Calculation

1. **Registration Fee**: Check if player has `registration_fee` transaction (type = 1)
   - If not found, mark as outstanding with tournament fee amount
   - If found but amount is less than required, calculate difference
2. **Shuttle Deposit**: Check if player has `shuttle_deposit` transaction (type = 2)
   - If not found, mark as outstanding with standard deposit amount
   - If deposit is used up, calculate additional deposit needed

### Payment Receipts Processing

1. **Registration Receipts**: All `registration_fee` transactions
2. **Shuttle Deposit Receipts**: All `shuttle_deposit` transactions
3. **Usage Deductions**: Negative transactions marked as shuttle usage
4. **Other Payments**: `other` type transactions for overflow payments

### Summary Generation

1. **Player Status**: Calculate based on outstanding vs paid amounts
   - `fully_paid` - No outstanding amounts
   - `partially_paid` - Some amounts paid, some outstanding
   - `unpaid` - No payments made
2. **Shuttle Usage Tracking**: Track deposit consumption and remaining balance
3. **Community Aggregation**: Sum up all player data for community-level views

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

- Extend `TransactionRepository` to support community filtering
- Add methods for billing-specific queries
- Optimize joins for performance with billing data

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
2. **Community managers**: Track payment status of their players
3. **Players**: View their payment history and outstanding amounts
4. **Accounting**: Generate reports and reconcile payments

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
  "error": "Player not found",
  "message": "Player with ID 456e7890-e12b-34d5-a456-426614174000 not found in tournament"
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

**2. Faster Aggregations:**
- Community totals calculated from 20 players vs 50
- 60% less data to process per page
- Quicker response times even with pagination

**3. Better Caching:**
- Smaller data sets cache more efficiently
- Less memory usage per cached page
- Higher cache hit rates due to predictable page sizes
````
