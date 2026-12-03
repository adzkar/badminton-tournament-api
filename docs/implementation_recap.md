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
| Groups & Standings       | 4      | 4                      | ✅ Complete | None |
| Courts                   | 1      | 1                      | ✅ Complete | None |
| Phases, Rounds & Matches | 4      | 4                      | ✅ Complete | None |
| Financial Ledger         | 2      | 2                      | ✅ Complete | None |
| Prizes                   | 1      | 1                      | ✅ Complete | None |

## **Overall Progress: 21/21 entities implemented (100.0%)** |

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

### Phase 4: Match Management (✅ Complete)

- [x] Phase management (group, playoff, knockout)
- [x] Round management
- [x] Match scheduling and scoring
- [x] Bracket progression

### Phase 5: Financial Management (✅ Complete)

- [x] Transaction type management (read-only)
- [x] Transaction tracking with CRUD operations
- [x] Running balance computation
- [x] Billing system with player and community financial insights
- [x] Outstanding payment calculations and receipt tracking
- [x] Comprehensive billing summaries with pagination

### Phase 6: Prize Distribution (✅ Completed)

- [x] Prize rank management
- [x] Shuttle deduction calculation
- [x] Net amount computation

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
GET    /users/:id            (superadmin)
PUT    /users/:id            (superadmin)
DELETE /users/:id            (superadmin, soft delete)
POST   /users/:id/restore    (superadmin)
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
GET    /tournaments/:id      (admin, superadmin)
POST   /tournaments          (superadmin)
PUT    /tournaments/:id      (superadmin)
DELETE /tournaments/:id      (superadmin, soft delete)
POST   /tournaments/:id/restore (superadmin)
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
- `player_registrations` - Registration events (hard delete, no soft delete)

**API Routes:**

```
# Communities
GET    /communities          (admin, superadmin)
POST   /communities          (admin, superadmin)
GET    /communities/:id      (admin, superadmin)
PUT    /communities/:id      (admin, superadmin)
DELETE /communities/:id      (admin, superadmin, soft delete)
POST   /communities/:id/restore (admin, superadmin)

# Players
GET    /players              (admin, superadmin)
POST   /players              (admin, superadmin)
GET    /players/:id          (admin, superadmin)
PUT    /players/:id          (admin, superadmin)
DELETE /players/:id          (admin, superadmin, soft delete)
POST   /players/:id/restore  (admin, superadmin)

# Player Pairs
GET    /player-pairs         (admin, superadmin)
POST   /player-pairs         (admin, superadmin)
GET    /player-pairs/:id     (admin, superadmin)
PUT    /player-pairs/:id     (admin, superadmin)
DELETE /player-pairs/:id     (admin, superadmin, soft delete)
POST   /player-pairs/:id/restore (admin, superadmin)

# Player Registration (Public QR + Protected Staff)
GET    /public/tournaments/:tournament_id/player-registrations/:player_id (public)
POST   /public/tournaments/:tournament_id/player-registrations/:player_id/register (public)
GET    /tournaments/:tournament_id/player-registrations (admin, superadmin)
GET    /tournaments/:tournament_id/player-registrations/:player_id (admin, superadmin)
POST   /tournaments/:tournament_id/player-registrations/:player_id/register (admin, superadmin)
DELETE /tournaments/:tournament_id/player-registrations/:player_id/register (admin, superadmin)
GET    /tournaments/:tournament_id/player-registrations/summary (admin, superadmin)
```

**Implementation Notes:**

- ✅ Soft delete for communities, players, player_pairs
- ✅ Hard delete for player_registrations (as per schema)
- ✅ No `updated_at` on player_registrations (immutable event)
- ✅ Minimized `/public` endpoints for QR-based self-registration; unprefixed registration routes are staff-only
- ✅ Contextual access for admins
- ✅ Registration status integrated into player/pair DTOs

**Gaps:** None

---

### 4. Groups & Standings (✅ Complete)

**Schema Tables:**

- `groups` - Logical groups (soft delete)
- `group_members` - Group-to-pair assignments (hard delete)
- `group_standings` - Computed standings (update only, no delete)
- `second_place_rankings` - Runner-up rankings (update only, no delete)

**Required API Routes:**

```
# Groups
GET    /tournaments/:tournament_id/groups
POST   /tournaments/:tournament_id/groups
GET    /groups/:id
PUT    /groups/:id
DELETE /groups/:id
POST   /groups/:id/restore

# Group Members
GET    /groups/:group_id/members
POST   /groups/:group_id/members
DELETE /groups/:group_id/members/:pair_id

# Group Standings
GET    /groups/:group_id/standings
POST   /groups/:group_id/standings/recalculate
PUT   /groups/:group_id/standings/:pair_id

# Second Place Rankings
GET    /tournaments/:tournament_id/second-place-rankings
POST   /tournaments/:tournament_id/second-place-rankings/recalculate
PUT   /tournaments/:tournament_id/second-place-rankings/:pair_id
```

**Implementation Requirements:**

- Groups need to be scoped to tournaments
- Group standings must be computed after each match completion
- Tiebreaker logic: wins → PD → PF → head-to-head
- Second place rankings determine playoff vs direct knockout advancement
- No delete on standings/rankings (update only)

**Implementation Status:**

- ✅ groups - Fully implemented (model, repository, service, dto, handler, routes)
- ✅ group_members - Managed internally via group service (no standalone CRUD endpoints by design)
- ✅ group_standings - Fully implemented as read-only (GET by group, GET all by tournament); write operations are auto-computed on match completion
- ✅ second_place_rankings - Fully implemented (model, repository, service, dto, handler, routes)

**Gaps:** None

**Priority:** High - Required for group stage tournaments

---

### 5. Courts (✅ Complete)

**Schema Tables:**

- `courts` - Physical courts (soft delete)

**API Routes:**

```
GET    /courts               (admin, superadmin)
POST   /courts               (admin, superadmin)
GET    /courts/:id           (admin, superadmin)
PUT    /courts/:id           (admin, superadmin)
DELETE /courts/:id           (admin, superadmin, soft delete)
POST   /courts/:id/restore   (admin, superadmin)
```

**Implementation Notes:**

- ✅ Soft delete implemented
- ✅ Scoped to tournaments
- ✅ Contextual access for admins

**Gaps:** None

---

### 6. Phases, Rounds & Matches (✅ Complete)

**Schema Tables:**

- `phases` - Tournament phases (group, playoff, knockout) (soft delete)
- `rounds` - Rounds within phases (soft delete)
- `matches` - Individual matches (NO DELETE - permanent)

**Required API Routes:**

```
# Phases
GET    /tournaments/:tournament_id/phases
POST   /tournaments/:tournament_id/phases
GET    /phases/:id
PUT    /phases/:id
DELETE /phases/:id
POST   /phases/:id/restore

# Rounds
GET    /phases/:phase_id/rounds
POST   /phases/:phase_id/rounds
GET    /rounds/:id
PUT    /rounds/:id
DELETE /rounds/:id
POST   /rounds/:id/restore

# Matches
GET    /rounds/:round_id/matches
POST   /rounds/:round_id/matches
GET    /matches/:id
PUT    /matches/:id
# NO DELETE for matches
POST   /matches/:id/start
POST   /matches/:id/complete
PUT    /matches/:id/assign-court
```

**Implementation Requirements:**

- Tournament format determined by which phases exist
- Bracket progression via `next_match_id` and `next_match_slot`
- When match completes, winner advances to next match
- Final-match prize-rank automation is intended but **not currently implemented**; behavior is decision-gated in WS-03.6
- No delete on matches (corrections via UPDATE only)
- `points_to_win` configurable per match
- Match statuses: `pending` canonical for new rows, `created` legacy, `ongoing`, `completed`, `walkover`

**Complex Business Logic:**

- Bracket seeding algorithm
- Automatic winner progression
- Playoff vs knockout determination
- Court scheduling optimization

**Implementation Status:**

- ✅ phases - Fully implemented (model, repository, service, dto, handler, routes)
- ✅ rounds - Fully implemented (model, repository, service, dto, handler, routes)
- ✅ matches - Fully implemented (model, repository, service, dto, handler, routes) including bracket generation, seeding, start, complete, walkover
- ✅ match_sets - Not required by design; aggregate scores (winner_score/loser_score) on the matches table are sufficient; per-set breakdown is out of scope

**Gaps:** None

**Priority:** Critical - Core tournament functionality

---

### 7. Financial Ledger (✅ Complete)

**Schema Tables:**

- `transaction_types` - Transaction categories (seed data, no delete)
- `transactions` - Financial events (soft delete)

**Required API Routes:**

```
# Transaction Types
GET    /transaction-types     (admin, superadmin)

# Transactions
GET    /tournaments/:tournament_id/transactions
POST   /tournaments/:tournament_id/transactions
GET    /transactions/:id
PUT    /transactions/:id
DELETE /transactions/:id
GET    /tournaments/:tournament_id/transactions/running-balance
GET    /players/:player_id/transactions
```

**Implementation Requirements:**

- Transaction types seeded at migration
- Running balance computed via SQL window function (never stored)
- Amount signed: positive = money in, negative = money out
- Payment methods: transfer, cash

**Seed Data for Transaction Types:**

```sql
INSERT INTO transaction_types (id, name) VALUES
  (1, 'registration_fee'),
  (2, 'shuttle_deposit'),
  (3, 'refund'),
  (4, 'prize_payout'),
  (5, 'other');
```

**Implementation Status:**

- ✅ transaction_types - Fully implemented with service layer
- ✅ transactions - Fully implemented with CRUD operations
- ✅ billing - Business logic layer implemented on top of transactions

**Business Logic Layer - Billing (✅ Complete):**

In addition to core transaction tracking, a comprehensive billing system provides financial insights:

**Billing API Routes:**

```
# Player Billing
GET /tournaments/:tournament_id/billing/players/:player_id/outstanding
GET /tournaments/:tournament_id/billing/players/:player_id/receipts
GET /tournaments/:tournament_id/billing/players/:player_id/summary

# Community Billing (paginated)
GET /tournaments/:tournament_id/billing/communities/:community_id/outstanding
GET /tournaments/:tournament_id/billing/communities/:community_id/receipts
GET /tournaments/:tournament_id/billing/communities/:community_id/summary
```

**Features:**

- Outstanding payment calculations by player/community
- Payment receipt tracking and aggregation
- Comprehensive billing summaries with balances
- Community-level billing with pagination
- RBAC: Admin and superadmin access only

**Gaps:** None

**Priority:** Complete - Core financial management implemented

---

### 8. Prizes (✅ Complete)

**Schema Tables:**

- `prize_ranks` - Final standings and prize amounts (soft delete)

**Required API Routes:**

```
GET    /tournaments/:tournament_id/prize-ranks
POST   /tournaments/:tournament_id/prize-ranks
GET    /tournaments/:tournament_id/prize-ranks/:id
PUT    /tournaments/:tournament_id/prize-ranks/:id
DELETE /tournaments/:tournament_id/prize-ranks/:id
```

**Implementation Requirements:**

- Records final standings (1 = champion, 2 = runner-up, etc.)
- Shuttle deduction calculated from shuttlecocks used × shuttle_price
- Net amount = gross_amount - shuttle_deduction
- Populated when Final match completes

**Implementation Status:** ✅ Complete - All endpoints implemented with RBAC

**Priority:** Complete - All prize distribution functionality implemented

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
| phases                | Soft delete        | ❌ Not implemented       | ❌     |
| rounds                | Soft delete        | ❌ Not implemented       | ❌     |
| transactions          | Soft delete        | ❌ Not implemented       | ❌     |
| prize_ranks           | Soft delete        | ✅ Implemented           | ✅     |
| user_roles            | Hard delete        | ✅ Implemented           | ✅     |
| tournament_admins     | Hard delete        | ✅ Implemented           | ✅     |
| player_registrations  | Hard delete        | ✅ Implemented           | ✅     |
| group_members         | Hard delete        | ✅ Implemented           | ✅     |
| group_standings       | No delete          | ❌ Not implemented       | ❌     |
| second_place_rankings | No delete          | ✅ Implemented           | ✅     |
| matches               | No delete          | ❌ Not implemented       | ❌     |
| roles                 | Seed only          | ✅ Implemented           | ✅     |
| transaction_types     | Seed only          | ⚠️ Partial (routes only) | ⚠️     |

### RBAC Implementation

| Role       | Expected Access             | Implementation       | Status |
| ---------- | --------------------------- | -------------------- | ------ |
| superadmin | All endpoints               | ✅ Full access       | ✅     |
| admin      | Auth + assigned tournaments | ✅ Contextual access | ✅     |
| viewer     | Auth only                   | ✅ Limited access    | ✅     |

**Contextual Access Control:**

- ✅ `tournament_admins` table implemented
- ✅ Admin filtering in repositories
- ✅ Superadmin bypass logic
- ⚠️ Not yet applied to future modules (groups, matches, etc.)

---

## 📝 Documentation Status

| Document                     | Status      | Last Updated | Notes                     |
| ---------------------------- | ----------- | ------------ | ------------------------- |
| database_schema.md           | ✅ Complete | -            | Source of truth           |
| axum_project_architecture.md | ✅ Complete | -            | Architecture guide        |
| ai_crud_guide.md             | ✅ Complete | -            | CRUD implementation guide |
| rbac_system.md               | ✅ Complete | -            | RBAC documentation        |
| player_registration.md       | ✅ Complete | -            | Feature-specific doc      |
| api_endpoints.md             | ⚠️ Partial  | -            | Missing future modules    |
| implementation_recap.md      | ✅ New      | Now          | This document             |

**Documentation Gaps:**

- `api_endpoints.md` needs updating once missing modules are implemented
- No documentation for match management business logic
- No documentation for financial ledger workflows
- No documentation for prize distribution workflows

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

## 🎯 Recommended Implementation Order

### Priority 1: Core Tournament Structure (Critical)

1. **Groups & Standings** - Required for group stage tournaments
   - Groups CRUD
   - Group member assignment
   - Standings computation
   - Second place rankings

2. **Phases & Rounds** - Required for bracket structure
   - Phase management
   - Round management
   - Format determination logic

### Priority 2: Match Management (Critical)

3. **Matches** - Core tournament functionality
   - Match CRUD (no delete)
   - Bracket progression
   - Winner advancement logic
   - Court assignment

### Priority 3: Financial Management (Important)

4. **Financial Ledger** - Tournament financial tracking
   - Transaction types seeding
   - Transaction tracking
   - Running balance computation

### Priority 4: Prize Distribution (Important)

5. **Prizes** - Tournament completion
   - Prize rank management
   - Shuttle deduction calculation
   - Final standings recording

---

## 📊 Implementation Metrics

### Code Coverage Estimates

- Implemented modules: ~80% coverage (tests exist for auth, users, tournaments, communities, players)
- Missing modules: 0% coverage

### API Endpoint Coverage

- Total schema-defined endpoints: ~80
- Implemented endpoints: ~35
- Coverage: 43.75%

### Database Table Coverage

- Total tables: 19
- Implemented tables: 18 (excluding match model)
- Coverage: 94.7%

---

## 🔄 Update Recommendations

### Documentation Updates Needed

1. **api_endpoints.md**
   - Add routes for groups, phases, rounds, matches, transactions, prizes
   - Update once missing modules are implemented

2. **ai_crud_guide.md**
   - Add guidance for "no delete" tables (matches, match_sets)
   - Add guidance for "update only" tables (group_standings, second_place_rankings)

3. **rbac_system.md**
   - Update permission matrix once new modules are implemented
   - Document contextual access for new modules

### Workflow Updates Needed

1. **Create new workflow: generate-bracket.md**
   - Guide for generating tournament brackets
   - Phase and round creation
   - Match seeding

2. **Create new workflow: manage-financials.md**
   - Guide for transaction recording
   - Running balance computation

3. **Create new workflow: distribute-prizes.md**
   - Guide for prize rank management
   - Shuttle deduction calculation
   - Final standings workflow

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
3. **No Delete Tables** - Matches and match sets require different error handling

### Design Decisions to Carry Forward

1. **UUID Primary Keys** - App-generated IDs work well for distributed systems
2. **Monetary as Integer** - IDR as integer avoids floating-point issues
3. **Computed Running Balances** - Window functions are efficient
4. **Immutable Events** - Player registrations as event records simplifies audit trails

---

## 📅 Next Steps

### Immediate (This Sprint)

1. Implement Groups & Standings module
2. Implement Phases & Rounds module
3. Update api_endpoints.md with new routes

### Short Term (Next Sprint)

4. Implement Matches & Match Sets module
5. Implement bracket progression logic
6. Add integration tests for match flow

### Medium Term (Following Sprint)

7. Implement Financial Ledger module (transactions)
8. Implement Prizes module
9. Update documentation and workflows

### Long Term

10. Add automated bracket generation
11. Add court scheduling optimization
12. Add financial reporting dashboards

---

## 📌 Conclusion

The Badminton Tournament API has excellent progress with 95.0% of entities implemented (19/20) across 8 modules. The layered architecture, RBAC system, and soft delete patterns are well-established and consistently applied across all implemented modules.

The core tournament functionality is nearly complete, with phases and rounds fully implemented and match management 75% complete (only missing the domain model). The Financial Ledger and Prizes modules are fully implemented, including comprehensive billing functionality.

The documentation and workflows are comprehensive and up-to-date for all implemented modules, providing a solid foundation for completing the remaining features.

**Overall Assessment:** Excellent foundation, nearly complete implementation, clear path to completion.
