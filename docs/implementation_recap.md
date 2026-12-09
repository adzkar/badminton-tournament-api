# Implementation Recap: Database Schema to API Router Mapping

This document provides a comprehensive recap of the implementation status, mapping the database schema to the actual API router implementation. It serves as a presentation progress tracker and gap analysis tool.

> **Note:** `docs/api_endpoints.md` is the canonical endpoint contract after the security hardening split. In particular, intentional viewer/QR endpoints now live under `/public`, while unprefixed endpoints are protected administrative routes. For match lifecycle behavior, validation, reset limitations, and correction decision gates, use [`docs/match_state_machine.md`](match_state_machine.md) as the current authority.

---

## 📊 Executive Summary

| Schema Module            | Tables | API Routes Implemented | Status      | Gap  |
| ------------------------ | ------ | ---------------------- | ----------- | ---- |
| Users & Roles            | 4      | 4                      | ✅ Complete | None |
| Tournaments              | 1      | 1                      | ✅ Complete | None |
| Communities & Players    | 4      | 4                      | ✅ Complete | None |
| Groups & Standings       | 4      | 4                      | ✅ Complete | Multi-way head-to-head sophistication remains outside the current contract |
| Courts                   | 1      | 1                      | ✅ Complete | Court/time conflict detection is not implemented |
| Phases, Rounds & Matches | 3      | 3                      | ⚠️ Routes complete; behavior partly open | Reset stays limited. Walkover correction (DG-17) is open. |
| Financial Ledger         | 2      | 2                      | ⚠️ Routes complete; semantics interim | Type-5 `other` meaning (DG-08), credit settlement (DG-09), and billing due dates (DG-20) are open, explicitly deferred by ADR-0014. Billing's fixed required deposit is tracked in #96. |
| Prizes                   | 2      | 2                      | ✅ Complete | Per-rank configuration, calculated gross/deduction (ADR-0012, ADR-0014), mark as paid, payout locking, and void (ADR-0014). |

## **Overall Progress: 21/21 physical tables have API/service coverage. That is route coverage, not functional completeness: open decision gates are marked ⚠️ above and listed per module.**

## 🎯 Presentation Progress

### Phase 1: Foundation (✅ Complete)

- [x] Authentication system (JWT-based)
- [x] User management with RBAC
- [x] Role-based access control
- [x] Layered architecture setup

### Phase 2: Core Tournament Management (✅ Complete)

- [x] Tournament CRUD operations
- [x] Community management
- [x] Player management
- [x] Player pair management
- [x] Player registration system
- [x] Court management

### Phase 3: Tournament Structure (✅ Complete)

- [x] Group management
- [x] Group member assignment
- [x] Group standings tracking
- [x] Second place rankings

### Phase 4: Match Management (⚠️ Routes complete; DG-17 open)

- [x] Phase management (group, playoff, knockout)
- [x] Round management
- [x] Match scheduling and scoring
- [x] Bracket progression

### Phase 5: Financial Management (⚠️ Routes complete; DG-08, DG-09, DG-20 open)

- [x] Transaction type management (read-only)
- [x] Transaction tracking with CRUD operations
- [x] Running balance computation
- [x] Billing system with player and community financial insights
- [x] Outstanding payment calculations and receipt tracking
- [x] Comprehensive billing summaries with pagination

### Phase 6: Prize Distribution (✅ Complete)

- [x] Prize rank management (manual placement, ADR-0011)
- [x] Per-tournament, per-rank prize configuration with `max_pairs` (ADR-0012)
- [x] System-calculated gross, shuttle deduction (per-player unsettled usage, ADR-0014), and net, recomputed on read
- [x] Mark as paid with ledger rows, payout locking, and void (#32, ADR-0014)

---

## 📋 Detailed Module Analysis

### 1. Users & Roles (✅ Complete)

**Schema Tables:**

- `users` - User accounts with soft delete
- `roles` - Role definitions (seed data)
- `user_roles` - User-role junction (hard delete)
- `tournament_admins` - Tournament-specific admin assignments (hard delete)

**API Routes:**

```
POST   /auth/login           (public)
POST   /auth/register        (disabled, returns 403)
POST   /auth/logout          (public)
GET    /auth/profile         (authenticated)
POST   /users                (superadmin)
GET    /users                (superadmin)
GET    /users/{id}            (superadmin)
PUT    /users/{id}            (superadmin)
DELETE /users/{id}            (superadmin, soft delete)
POST   /users/{id}/restore    (superadmin)
GET    /roles                (superadmin)
```

**Implementation Notes:**

- ✅ Soft delete implemented for `users`
- ✅ Hard delete for `user_roles` and `tournament_admins`
- ✅ RBAC correctly enforced via middleware
- ✅ Contextual access control via `tournament_admins` table
- ✅ DG-12 decision implemented: JWT authentication with 24-hour tokens and fresh per-request user/role validation; deletion, demotion, and promotion take effect immediately while logout remains semantic/non-revoking
- ✅ Password-setting paths enforce a minimum of 12 characters and reject whitespace-only passwords, bcrypt work is offloaded with `spawn_blocking`, and login uses generic responses plus dummy verification to reduce email-enumeration signals
- ✅ Redis-backed distributed rate limiting on login, logout, disabled registration, and public QR registration mutations; limited requests receive generic 429 responses with `Retry-After`, and Redis outages fail closed with 503

**Gaps:** None

---

### 2. Tournaments (✅ Complete)

**Schema Tables:**

- `tournaments` - Tournament events with soft delete

**API Routes:**

```
GET    /tournaments          (admin, superadmin)
GET    /tournaments/{id}      (admin, superadmin)
POST   /tournaments          (superadmin)
PUT    /tournaments/{id}      (superadmin)
DELETE /tournaments/{id}      (superadmin, soft delete)
POST   /tournaments/{id}/restore (superadmin)
```

**Implementation Notes:**

- ✅ Soft delete implemented
- ✅ Financial parameters (registration_fee, shuttle_deposit, shuttle_price) included
- ✅ Status tracking (draft, active, completed)
- ✅ RBAC: Read access for admin/superadmin, write access for superadmin only
- ✅ Contextual access for admins via `tournament_admins` table

**Gaps:** None

---

### 3. Communities & Players (✅ Complete)

**Schema Tables:**

- `communities` - Tournament-scoped communities (soft delete)
- `players` - Individual participants (soft delete)
- `player_pairs` - Doubles pairs (soft delete)
- `player_registration` - Registration events (hard delete, no soft delete)

**API Routes:**

```
# Communities
GET    /tournaments/{tournament_id}/communities          (admin, superadmin)
POST   /tournaments/{tournament_id}/communities          (admin, superadmin)
GET    /tournaments/{tournament_id}/communities/{id}     (admin, superadmin)
PUT    /tournaments/{tournament_id}/communities/{id}     (admin, superadmin)
DELETE /tournaments/{tournament_id}/communities/{id}     (admin, superadmin, soft delete)
POST   /tournaments/{tournament_id}/communities/{id}/restore (admin, superadmin)

# Players
GET    /tournaments/{tournament_id}/players              (admin, superadmin)
POST   /tournaments/{tournament_id}/players              (admin, superadmin)
GET    /tournaments/{tournament_id}/players/{id}         (admin, superadmin)
PUT    /tournaments/{tournament_id}/players/{id}         (admin, superadmin)
DELETE /tournaments/{tournament_id}/players/{id}         (admin, superadmin, soft delete)
POST   /tournaments/{tournament_id}/players/{id}/restore (admin, superadmin)

# Player Pairs
GET    /tournaments/{tournament_id}/player-pairs         (admin, superadmin)
POST   /tournaments/{tournament_id}/player-pairs         (admin, superadmin)
GET    /tournaments/{tournament_id}/player-pairs/{id}    (admin, superadmin)
PUT    /tournaments/{tournament_id}/player-pairs/{id}    (admin, superadmin)
DELETE /tournaments/{tournament_id}/player-pairs/{id}    (admin, superadmin, soft delete)
POST   /tournaments/{tournament_id}/player-pairs/{id}/restore (admin, superadmin)

# Player Registration (Public QR + Protected Staff)
GET    /public/tournaments/{tournament_id}/player-registrations/{player_id} (public)
POST   /public/tournaments/{tournament_id}/player-registrations/{player_id}/register (public)
GET    /tournaments/{tournament_id}/player-registrations (admin, superadmin)
GET    /tournaments/{tournament_id}/player-registrations/{player_id} (admin, superadmin)
POST   /tournaments/{tournament_id}/player-registrations/{player_id}/register (admin, superadmin)
DELETE /tournaments/{tournament_id}/player-registrations/{player_id}/register (admin, superadmin)
GET    /tournaments/{tournament_id}/player-registrations/summary (admin, superadmin)
```

**Implementation Notes:**

- ✅ Soft delete for communities, players, player_pairs
- ✅ Hard delete for `player_registration` (as per schema)
- ✅ No `updated_at` on `player_registration` (immutable event)
- ✅ Minimized `/public` endpoints for QR-based self-registration; unprefixed registration routes are staff-only
- ✅ Contextual access for admins
- ✅ Registration status integrated into player/pair DTOs

**Gaps:** None

---

### 4. Groups & Standings (✅ Complete)

**Schema Tables:**

- `groups` - Logical groups (soft delete)
- `group_members` - Group-to-pair assignments (hard delete)
- `group_standing` - Computed standings (update only, no delete)
- `second_place_ranking` - Runner-up rankings (update only, no delete)

**API Routes:**

```
# Groups
GET    /tournaments/{tournament_id}/groups
POST   /tournaments/{tournament_id}/groups
GET    /tournaments/{tournament_id}/groups/{id}
PUT    /tournaments/{tournament_id}/groups/{id}
DELETE /tournaments/{tournament_id}/groups/{id}
POST   /tournaments/{tournament_id}/groups/{id}/restore

# Group Members
# No standalone endpoints by design; membership is replaced atomically through PUT /tournaments/{tournament_id}/groups/{id}.

# Group Standings
GET    /tournaments/{tournament_id}/groups/{group_id}/standings
GET    /tournaments/{tournament_id}/groups/standings

# Second Place Rankings
GET    /tournaments/{tournament_id}/second-place-rankings
POST   /tournaments/{tournament_id}/second-place-rankings/generate
```

**Implementation Requirements:**

- Groups need to be scoped to tournaments
- Group standings must be computed after each eligible group-phase match completion
- Tiebreaker logic starts with wins → PD → PF; exact two-way head-to-head and deterministic fallback behavior are documented in `docs/match_state_machine.md`
- Second place rankings determine direct knockout advancement and playoff eligibility according to ADR-0009
- No delete on standings/rankings (update only)

**Implementation Status:**

- ✅ groups - Fully implemented (model, repository, service, dto, handler, routes)
- ✅ group_members - Managed internally via group service (no standalone CRUD endpoints by design)
- ✅ `group_standing` - Fully implemented as read-only (GET by group, GET all by tournament); write operations are auto-computed on eligible group-phase match completion
- ✅ `second_place_ranking` - Fully implemented (model, repository, service, dto, handler, routes)

**Gaps:** Standings positions and head-to-head tiebreaks use the conservative documented exact-two-way/evidence-agreement policy; broader multi-way tiebreak sophistication remains outside the current contract.

**Priority:** High - Required for group stage tournaments

---

### 5. Courts (✅ Complete)

**Schema Tables:**

- `courts` - Physical courts (soft delete)

**API Routes:**

```
GET    /tournaments/{tournament_id}/courts               (admin, superadmin)
POST   /tournaments/{tournament_id}/courts               (admin, superadmin)
GET    /tournaments/{tournament_id}/courts/{id}          (admin, superadmin)
PUT    /tournaments/{tournament_id}/courts/{id}          (admin, superadmin)
DELETE /tournaments/{tournament_id}/courts/{id}          (admin, superadmin, soft delete)
POST   /tournaments/{tournament_id}/courts/{id}/restore  (admin, superadmin)
```

**Implementation Notes:**

- ✅ Soft delete implemented
- ✅ Scoped to tournaments
- ✅ Contextual access for admins

**Gaps:** Court/time conflict detection is not implemented; scheduling validates court ownership/lifecycle only.

---

### 6. Phases, Rounds & Matches (⚠️ Routes complete; behavior partly open)

**Schema Tables:**

- `phase` - Tournament phases (group, playoff, knockout) (soft delete)
- `round` - Rounds within phases (soft delete)
- `"match"` - Individual matches (NO DELETE - permanent)

**API Routes:**

```
# Phases
GET    /tournaments/{tournament_id}/phases
POST   /tournaments/{tournament_id}/phases
GET    /tournaments/{tournament_id}/phases/{id}
PUT    /tournaments/{tournament_id}/phases/{id}
DELETE /tournaments/{tournament_id}/phases/{id}
POST   /tournaments/{tournament_id}/phases/{id}/restore

# Rounds
GET    /phases/{phase_id}/rounds
POST   /phases/{phase_id}/rounds
GET    /phases/{phase_id}/rounds/{id}
PUT    /phases/{phase_id}/rounds/{id}
DELETE /phases/{phase_id}/rounds/{id}
POST   /phases/{phase_id}/rounds/{id}/restore

# Matches
GET    /tournaments/{tournament_id}/matches
POST   /tournaments/{tournament_id}/matches
GET    /tournaments/{tournament_id}/matches/{id}
PATCH  /tournaments/{tournament_id}/matches/{id}
POST   /tournaments/{tournament_id}/matches/{id}/seed
DELETE /tournaments/{tournament_id}/matches/{id}/seed/a
DELETE /tournaments/{tournament_id}/matches/{id}/seed/b
POST   /tournaments/{tournament_id}/matches/{id}/start
POST   /tournaments/{tournament_id}/matches/{id}/complete
POST   /tournaments/{tournament_id}/matches/{id}/walkover
POST   /tournaments/{tournament_id}/matches/{id}/correct-score
POST   /tournaments/{tournament_id}/matches/{id}/reset
POST   /tournaments/{tournament_id}/matches/{id}/clear-schedule
POST   /tournaments/{tournament_id}/brackets/generate
# NO DELETE for match records themselves
```

**Implementation Requirements:**

- Tournament format determined by which phases exist
- Bracket progression via `next_match_id` and `next_match_slot`
- When match completes, winner advances to next match
- Prize-rank placement is manual ([ADR-0011](adr/0011-keep-prize-placement-manual-and-derive-prize-money.md)).
- Walkover accepts an optional non-negative `shuttles_used`; shuttle cost is derived, with no automatic ledger rows (ADR-0011).
- No delete on matches (corrections via UPDATE only)
- `points_to_win` configurable per match
- Match statuses: `pending` canonical for new rows, `created` legacy, `ongoing`, `completed`, `walkover`
- Denormalized participant player/community fields follow the materialized assignment-snapshot contract in ADR-0010. Participant-slot writes refresh them in the same transaction under the match row lock, and mutation responses return the post-refresh row (#78).
- Second-place advancement follows ADR-0009: an active playoff phase makes lower-ranked runner-ups `playoff`-eligible, and otherwise they are `eliminated` (#77).

**Complex Business Logic:**

- Bracket seeding algorithm
- Automatic winner progression
- Playoff eligibility and direct knockout determination
- Court scheduling optimization remains a future enhancement; current scheduling validates court ownership/lifecycle but does not implement conflict detection

**Implementation Status:**

- ✅ `phase` - Fully implemented (model, repository, service, dto, handler, routes)
- ✅ `round` - Fully implemented (model, repository, service, dto, handler, routes)
- ✅ `"match"` - Fully implemented (model, repository, service, dto, handler, routes) including bracket generation, seeding, start, complete, walkover, correction, reset, and schedule operations. Start is a locked conditional transition. Completion and walkover use transactional bracket/standings side effects; correction performs the transactional full-reversal workflow, and reset remains the limited operation documented in `docs/match_state_machine.md`.
- ✅ Per-set breakdown - Not required by design; aggregate scores (`winner_score`/`loser_score`) on `"match"` are sufficient; per-set breakdown is out of scope

**Gaps:**

- Reset remains the limited operation. It clears the current row's result and removes a verified semifinal loser only from its deterministic third-place slot, without reversing downstream state.
- Walkover correction is decision-gated (DG-17).
- Court/time conflict detection is not implemented.

**Priority:** Critical - Core tournament functionality

---

### 7. Financial Ledger (⚠️ Routes complete; semantics interim)

**Schema Tables:**

- `transaction_type` - Transaction categories (seed data, no delete)
- `transaction` - Financial events (soft delete)

**API Routes:**

```
# Transaction Types
GET    /transaction-types       (admin, superadmin)
GET    /transaction-types/{id}  (admin, superadmin)

# Transactions
GET    /tournaments/{tournament_id}/transactions
POST   /tournaments/{tournament_id}/transactions
GET    /tournaments/{tournament_id}/transactions/{id}
PUT    /tournaments/{tournament_id}/transactions/{id}
DELETE /tournaments/{tournament_id}/transactions/{id}
POST   /tournaments/{tournament_id}/transactions/{id}/restore
```

**Implementation Requirements:**

- Transaction types seeded at migration
- Running balance computed via SQL window function (never stored)
- Amount signed: positive = money in, negative = money out. Types 1–2 must be positive and types 3–4 negative. Type 5 `other` accepts either sign pending DG-08. Enforced by the API and by `ck_transaction_type_sign`.
- Payment methods: transfer, cash
- Canonical semantics (sign matrix, payments, refunds, credit, shuttle/prize interaction): [Financial Ledger: Ledger Semantics](features/api_financial_ledger.md#ledger-semantics)
- Rows written by a prize payout carry `prize_rank_id` and change only through mark as paid and void; manual update, delete, and restore of them return `409` (ADR-0014)

**Seed Data for Transaction Types:**

```sql
INSERT INTO transaction_type (id, name) VALUES
  (1, 'registration_fee'),
  (2, 'shuttle_deposit'),
  (3, 'refund'),
  (4, 'prize_payout'),
  (5, 'other');
```

**Implementation Status:**

- ✅ transaction_type - Fully implemented as read-only reference-data routes backed by the repository
- ✅ transaction - Fully implemented with CRUD operations
- ✅ billing - Business logic layer implemented on top of transactions

**Business Logic Layer - Billing (⚠️ Interim per ADR-0004):**

In addition to core transaction tracking, a comprehensive billing system provides financial insights:

**Billing API Routes:**

```
# Player Billing
GET /tournaments/{tournament_id}/billing/players/{player_id}/outstanding
GET /tournaments/{tournament_id}/billing/players/{player_id}/receipts
GET /tournaments/{tournament_id}/billing/players/{player_id}/summary

# Community Billing (paginated)
GET /tournaments/{tournament_id}/billing/communities/{community_id}/outstanding
GET /tournaments/{tournament_id}/billing/communities/{community_id}/receipts
GET /tournaments/{tournament_id}/billing/communities/{community_id}/summary
```

**Features:**

- Outstanding payment calculations by player/community
- Payment receipt tracking and aggregation
- Comprehensive billing summaries with balances
- Community-level billing with pagination
- RBAC: Admin and superadmin access only

**Gaps (documented interim behavior, not final):**

- **DG-08:** type 5 `other` stays an overloaded legacy type. Positive values count as shuttle overflow payments, and negative values (legacy shuttle usage or manual adjustments) are ignored by billing.
- **DG-09:** credit is reported per bucket but never refunded, carried forward, or applied. Refund rows do not reduce billing paid totals or credit.
- **DG-20:** outstanding-item `due_date` is always `null`.

DG-08, DG-09, and DG-20 are explicitly deferred for the #4 closeout by [ADR-0014](adr/0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md). Billing's shuttle `required` still adds the tournament's fixed `shuttle_deposit`, which the prize deduction deliberately ignores; #96 owns that question.

**Priority:** Routes and validation implemented; final ledger semantics depend on the open gates above

---

### 8. Prizes (✅ Complete)

**Schema Tables:**

- `prize_rank` - Final standings, prize amounts, and payout state (`paid_at`/`paid_by`, `voided_at`/`voided_by`; soft delete)
- `tournament_prize` - Per-rank prize configuration (soft delete)

**API Routes:**

```
GET    /tournaments/{tournament_id}/prize-ranks
POST   /tournaments/{tournament_id}/prize-ranks
GET    /tournaments/{tournament_id}/prize-ranks/{id}
PUT    /tournaments/{tournament_id}/prize-ranks/{id}
DELETE /tournaments/{tournament_id}/prize-ranks/{id}
POST   /tournaments/{tournament_id}/prize-ranks/{id}/restore
POST   /tournaments/{tournament_id}/prize-ranks/{id}/mark-paid
POST   /tournaments/{tournament_id}/prize-ranks/{id}/void-payout
GET    /tournaments/{tournament_id}/prize-configs
POST   /tournaments/{tournament_id}/prize-configs
GET    /tournaments/{tournament_id}/prize-configs/{id}
PUT    /tournaments/{tournament_id}/prize-configs/{id}
DELETE /tournaments/{tournament_id}/prize-configs/{id}
POST   /tournaments/{tournament_id}/prize-configs/{id}/restore
```

**Implementation Requirements:**

- Records final standings (1 = champion, 2 = runner-up, etc.)
- `gross_amount` is the rank's configured `tournament_prize.amount`; `shuttle_deduction` is the sum of each player's `max(usage_cost - shuttle_paid, 0)` capped at gross, with no partner netting; neither is client input (ADR-0012, ADR-0014)
- Net amount = gross_amount - shuttle_deduction; reads recompute all three live for unpaid rows
- Each rank holds at most `max_pairs` live prize ranks, enforced under a configuration row lock
- Placement is manual through POST (ADR-0011). Correcting a final or third-place result does not update prize ranks; the correction response and log flag a manual prize review.
- Mark as paid freezes the amounts under the row lock and writes `prize_payout` rows (−gross, split across the pair) plus a positive `shuttle_deposit` row per player for their own deduction, linked through `transaction.prize_rank_id`. A paid row rejects PUT, DELETE, and restore. Void soft-deletes the linked rows and unlocks the rank (ADR-0014)

**Implementation Status:** ✅ Prize-rank and prize-configuration CRUD with RBAC; calculated money; mark as paid, payout locking, and void

**Gaps:** The prize deduction deliberately differs from billing's fixed required deposit until #96. Unused-deposit refunds stay manual (DG-09).

**Priority:** Complete

---

## 🔍 Architecture Compliance Analysis

### Layered Architecture Adherence

| Layer                | Compliance Score | Notes                                                  |
| -------------------- | ---------------- | ------------------------------------------------------ |
| API Layer            | ✅ 100%          | All routes follow handler pattern, no business logic   |
| Service Layer        | ✅ 100%          | Services delegate to repositories, no direct DB access |
| Domain Layer         | ✅ 100%          | Pure Rust models and traits, no infrastructure deps    |
| Infrastructure Layer | ✅ 100%          | Implements domain traits, no upward leakage            |

### Soft Delete Implementation

| Table                 | Schema Requirement | Implementation           | Status |
| --------------------- | ------------------ | ------------------------ | ------ |
| users                 | Soft delete        | ✅ Implemented           | ✅     |
| tournaments           | Soft delete        | ✅ Implemented           | ✅     |
| communities           | Soft delete        | ✅ Implemented           | ✅     |
| players               | Soft delete        | ✅ Implemented           | ✅     |
| player_pairs          | Soft delete        | ✅ Implemented           | ✅     |
| courts                | Soft delete        | ✅ Implemented           | ✅     |
| groups                | Soft delete        | ✅ Implemented           | ✅     |
| phase                 | Soft delete        | ✅ Implemented           | ✅     |
| round                 | Soft delete        | ✅ Implemented           | ✅     |
| transaction           | Soft delete        | ✅ Implemented           | ✅     |
| prize_rank            | Soft delete        | ✅ Implemented           | ✅     |
| user_roles            | Hard delete        | ✅ Implemented           | ✅     |
| tournament_admins     | Hard delete        | ✅ Implemented           | ✅     |
| player_registration   | Hard delete        | ✅ Implemented           | ✅     |
| group_members         | Hard delete        | ✅ Implemented           | ✅     |
| group_standing        | No delete          | ✅ No delete endpoints by design | ✅     |
| second_place_ranking  | No delete          | ✅ No delete endpoints by design | ✅     |
| match                 | No delete          | ✅ No delete endpoints by design | ✅     |
| roles                 | Seed only          | ✅ Implemented           | ✅     |
| transaction_type      | Seed only          | ✅ Implemented           | ✅     |

### RBAC Implementation

| Role       | Expected Access             | Implementation       | Status |
| ---------- | --------------------------- | -------------------- | ------ |
| superadmin | All endpoints               | ✅ Full access       | ✅     |
| admin      | Auth + assigned tournaments | ✅ Contextual access | ✅     |
| viewer     | Auth only                   | ✅ Limited access    | ✅     |

**Contextual Access Control:**

- ✅ `tournament_admins` table implemented
- ✅ Service-level tournament-assignment enforcement
- ✅ Superadmin bypass logic
- ✅ Applied across tournament-scoped modules including groups, matches, transactions, prize ranks, billing, and protected player registrations

---

## 📝 Documentation Status

| Document                     | Status      | Last Updated | Notes                     |
| ---------------------------- | ----------- | ------------ | ------------------------- |
| database_schema.md           | ✅ Complete | -            | Source of truth           |
| axum_project_architecture.md | ✅ Complete | -            | Architecture guide        |
| ai_crud_guide.md             | ✅ Complete | -            | CRUD implementation guide |
| rbac_system.md               | ✅ Complete | -            | RBAC documentation        |
| player_registration.md       | ✅ Complete | -            | Feature-specific doc      |
| api_endpoints.md             | ✅ Complete | -            | Canonical endpoint contract |
| endpoint_policy_matrix.md    | ✅ Complete | -            | Canonical authorization and public-endpoint matrix |
| match_state_machine.md       | ✅ Complete | -            | Canonical match lifecycle; open gates marked |
| database_constraint_inventory.md | ✅ Complete | -        | Constraint ownership and gate-pending rows |
| soft_delete_visibility.md    | ✅ Complete | -            | Canonical soft-delete visibility rules |
| features/api_financial_ledger.md | ⚠️ Interim | -          | Canonical ledger semantics; DG-08/09/18/20 open |
| deployment_runbook.md        | ✅ Complete | -            | Migration and operations runbook |
| implementation_recap.md      | ✅ Current  | -            | This document             |

**Documentation Notes:**

- `docs/api_endpoints.md` and `docs/endpoint_policy_matrix.md` are the canonical endpoint and policy references.
- Match lifecycle behavior is documented in `docs/match_state_machine.md`.
- Financial ledger and prize-rank workflows have feature-specific documentation under `docs/features/`.

---

## 🛠 Workflow Status

| Workflow            | Status      | Notes                         |
| ------------------- | ----------- | ----------------------------- |
| add-resource.md     | ✅ Complete | Works for implemented modules |
| generate-api-doc.md | ✅ Complete | Works for implemented modules |
| git-commit.md       | ✅ Complete | Git conventions               |
| handle-warnings.md  | ✅ Complete | Rust warning handling         |
| review.md           | ✅ Complete | Code review guide             |
| update-api-docs.md  | ✅ Complete | API doc updates               |

**Workflow Gaps:**

- No workflow for bracket generation
- No workflow for match scheduling
- No workflow for prize calculation

---

## 🎯 Implementation Order Followed

The original implementation sequence is retained for historical context. All items below are now complete:

1. **Groups & Standings** — groups CRUD, atomic member assignment, standings computation, and second-place rankings.
2. **Phases & Rounds** — phase and round management plus format structure.
3. **Matches** — match operations, bracket generation/progression, seeding, winner advancement, and scheduling operations.
4. **Financial Ledger** — transaction types, transaction tracking, running-balance computation, and billing read models.
5. **Prizes** — manual prize-rank placement, per-rank prize configuration, and system-calculated prize money (ADR-0011, ADR-0012). The payout step is pending #32.

---

## 📊 Implementation Metrics

### Code Coverage

Automated test coverage percentages are not maintained in this recap; use the current verification commands and CI results for authoritative measurements.

### API Endpoint Coverage

- All routes mounted in `src/api/router.rs` are represented in the canonical endpoint documentation and endpoint-policy matrix.
- The matrix intentionally distinguishes protected administrative routes from unauthenticated root, auth-compatibility, health, viewer, and QR endpoints.

### Database Table Coverage

- All schema modules listed in the executive summary have backing implementations.
- There is no implemented ledger-period table or module; transaction accounting is represented by `transaction_type`, `transaction`, and billing read models.

---

## 🔄 Update Recommendations

### Documentation Maintenance Recommendations

1. **Keep the canonical contract synchronized**
   - Update `docs/api_endpoints.md` and `docs/endpoint_policy_matrix.md` in the same change as any route, authentication, authorization, minimized-public-data, or abuse-control change.

2. **Preserve compatibility explicitly**
   - Follow ADR-0005 for successful create/update/delete/restore responses. Any move to REST-conventional 201/204 responses requires a superseding ADR and migration plan.

3. **Keep unresolved decision-gated behavior marked as unimplemented**
   - Once a decision is resolved, replace gate-pending wording with the ADR link and the current implementation status; reserve decision-gated wording for gates that remain open.

### Workflow Maintenance Recommendations

1. When adding bracket or match workflows, link them to `docs/match_state_machine.md` rather than duplicating lifecycle rules.
2. When adding financial or prize workflows, link them to the feature documents under `docs/features/` and the canonical endpoint matrix.

---

## 🎓 Key Learnings from Implementation

### What Worked Well

1. **Layered Architecture** - Clean separation of concerns enabled easy testing
2. **Soft Delete Pattern** - Consistent implementation across implemented modules
3. **RBAC System** - Contextual access control via `tournament_admins` works well
4. **Public Registration** - QR-based self-registration without accounts is practical
5. **Repository Pattern** - Centralized soft-delete filtering prevents bugs

### Challenges Encountered

1. **Complex Business Logic** - Match progression and bracket wiring requires careful design
2. **Tiebreaker Logic** - Group standings tiebreakers need clear rules
3. **No Delete Tables** - Matches, standings, and rankings require different correction/update handling from soft-deletable resources

### Design Decisions to Carry Forward

1. **UUID Primary Keys** - App-generated IDs work well for distributed systems
2. **Monetary as Integer** - IDR as integer avoids floating-point issues
3. **Computed Running Balances** - Window functions are efficient
4. **Immutable Events** - Player registrations as event records simplifies audit trails

---

## 📅 Current Follow-up Areas

Every module in this recap has its routes implemented. The remaining work is resolving open decisions and hardening, not initial CRUD implementation:

1. Resolve the open decision gates tracked in the [regression matrix decision-inputs table](regression_matrix.md#decision-inputs) before implementing their behavior. Until then the interim behavior above is the documented contract. Access-policy gates are recorded in [ADR-0013](adr/0013-record-registration-public-surface-and-access-error-decisions.md): DG-01 is deferred, DG-03 is resolved, and DG-02 stays open only for the QR registration token design (#92).
2. Maintain endpoint-policy and compatibility documentation alongside any route or response-surface change.
3. Add integration coverage for critical match, registration, billing, and public viewer flows as those flows evolve.
4. Evaluate court scheduling optimization and financial reporting dashboards as separate product enhancements.

---

## 📌 Conclusion

The Badminton Tournament API has route and service coverage for every schema module in this recap. Ledger semantics, prize automation, and parts of the match lifecycle are interim behind open decision gates, as marked ⚠️ above. The layered architecture, RBAC system, soft-delete policies, tournament-scoped access checks, match operations, financial ledger, billing read models, and manual prize-rank management are implemented.

For current consumers, `docs/api_endpoints.md` is the canonical endpoint contract and `docs/endpoint_policy_matrix.md` is the canonical authentication, minimized-public-data, and abuse-control matrix. This recap is a module-level implementation summary and should not override those documents.

**Overall Assessment:** The core implementation is functional. Interim behavior is documented explicitly wherever a decision gate (DG-08 and others) is still open.
