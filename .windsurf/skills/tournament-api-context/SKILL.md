---
name: tournament-api-context
description: >
  Invoke this skill whenever working on the Tournament Management System Rust API.
  Covers the full layered architecture (Axum 0.8, SeaORM, JWT), all coding rules per
  layer, the complete PostgreSQL schema, delete policies, RBAC system, and the
  step-by-step CRUD implementation guide. Use when: creating handlers, services,
  repositories, domain models, migrations, error variants, DTOs, entities, or any
  code that touches this codebase.
version: 1.0.0
triggers: handler, service, repository, domain, migration, schema, dto, entity, tournament, match, player, group, standings, transaction, ledger, phase, round, court, prize, rbac, role, auth
---

# Tournament Management System — AI Context Skill

You are working on a **Rust web API** for a Badminton Tournament Management System. The stack is **Axum 0.8.x, SeaORM, and JWT authentication**, organized as a Cargo workspace with a dedicated `migration/` crate.

Read every section before writing any code. All rules here are non-negotiable.

## Architecture Decision Records

Before writing or reviewing code, check the architectural-significance threshold in [docs/adr/README.md](../../../docs/adr/README.md#when-an-adr-is-required). If the change crosses that threshold, the same pull request must include the ADR and index update. Never encode architectural decisions silently only in code, commit messages, or review comments. If unsure whether the threshold is crossed, ask rather than skipping the ADR.

---

## 1. Tech Stack & Versions

| Crate          | Version | Notes                                                                              |
| -------------- | ------- | ---------------------------------------------------------------------------------- |
| `axum`         | 0.8.x   | `axum::serve()` requires `.into_make_service()`                                    |
| `sea-orm`      | latest  | Entities generated via `sea-orm-cli`; never hand-write them                        |
| `async-trait`  | latest  | Use `#[async_trait::async_trait]` — `#[axum::async_trait]` was removed in Axum 0.8 |
| `thiserror`    | 2.0.18  | For typed error derivation                                                         |
| `jsonwebtoken` | latest  | JWT auth middleware                                                                |

**Critical constraints:**

- `sea-orm-migration` belongs **only** in `migration/Cargo.toml`, never in the root `Cargo.toml`.
- `src/infrastructure/database/entities/` is generated from the live database but is tracked in git. Regenerate it deliberately after schema changes, do not hand-write it, and commit the resulting canonical entity diff.
- When running `cargo add`, do it from the correct directory (`migration/` or project root) depending on which crate needs the dependency.

---

## 2. Project Structure

```
src/
├── main.rs                        # Process startup; calls application composition
├── lib.rs                         # Library module root and `build_app` re-export
├── app.rs                         # Dependency injection and router composition
├── config.rs                      # Environment config
├── error.rs                       # Centralized AppError with IntoResponse
├── api/
│   ├── router.rs                  # Route definitions and auth/RBAC layering
│   ├── middleware/                # Authentication, RBAC, and rate limiting
│   ├── handlers/                  # One file per resource
│   └── dto/                       # Request/response shapes (HTTP boundary)
├── services/                      # Business logic, one file per resource
├── domain/
│   ├── models/                    # Pure Rust structs, no external deps
│   └── repositories/              # Async traits defining data contracts
└── infrastructure/
    └── database/
        ├── entities/                  # SeaORM generated — tracked canonical output
        └── sea_<entity>_repository.rs # Implements domain traits
```

---

## 3. Layered Architecture — Golden Rules

**Dependency direction is inward only.** Each layer may only depend on the layer directly inside it.

```
API → Service → Domain trait ← implements — Infrastructure
```

1. **No layer skipping.** Never inject `DatabaseConnection` into a handler or service. Always go through a repository.
2. **Domain is pure Rust.** No Axum, SeaORM, or infrastructure imports inside `src/domain/`.
3. **Dependency inversion at the domain boundary.** Services depend on the _trait_ in `domain/repositories/`, not on the concrete infrastructure struct.
4. **DTOs stay at the HTTP boundary.** Never leak SeaORM entity models or domain models directly to HTTP responses. Map domain models → DTOs in the API layer.
5. **Do not pre-split DTOs into service inputs.** Pass DTOs directly into services until a second non-HTTP entry point (background job, CLI) actually exists. Premature splitting adds boilerplate with no payoff.
6. **State management.** Services and repositories are initialized in `src/app.rs`, wrapped in `Arc`, and passed to handlers via `axum::extract::State`; `src/main.rs` is process startup only.

---

## 4. Error Handling (`src/error.rs`)

Use **typed variants with meaningful data** — never bare `String` variants.

```rust
// ✅ CORRECT
pub enum AppError {
    UserNotFound(Uuid),
    TournamentNotFound(Uuid),
    TransactionAmountZero,
    // Infrastructure
    Database,
}

// ❌ WRONG
pub enum AppError {
    NotFound(String),
    InternalError(String),
}
```

**HTTP mapping** lives in a single `impl IntoResponse for AppError` — never scattered across handlers.

**`BadRequest(String)` already exists** for JSON deserialization errors. Do not add another string-based variant. Append new typed variants to the existing enum only.

**Custom JSON extractor** — the project uses `JsonExtractor<T>` (defined in `src/error.rs`) instead of Axum's `Json<T>`. Always use it in handler signatures:

```rust
use crate::error::{AppError, JsonExtractor};

async fn create_something(
    JsonExtractor(dto): JsonExtractor<CreateSomethingDto>,
) -> Result<impl IntoResponse, AppError> { ... }
```

When adding a new error variant, add the minimum typed variants: `<Entity>NotFound(Uuid)`, `<Entity>EmptyRequiredField(&'static str)`, `<Entity>AlreadyDeleted(Uuid)`. Map them: NotFound → 404, EmptyRequired → 400, AlreadyDeleted → 409.

---

## 5. Database Schema — Design Principles

- **All PKs are UUID**, app-generated. Never use `gen_random_uuid()` as a column default.
- **All monetary values are `INTEGER` in IDR.** Never use `DECIMAL` or `FLOAT`.
- **All timestamps are `TIMESTAMPTZ`.** Never use `TIMESTAMP WITHOUT TIME ZONE`.
- **Running balance is never stored** — always computed via SQL window function at query time.
- **Soft delete** via `deleted_at TIMESTAMPTZ NULL`. Non-null = deleted. Never unset (no restore to old value — restore sets it back to NULL).
- **Tournament format** (group-only, group+playoff+knockout, pure knockout) is determined entirely by which `phases` rows exist and how `matches.next_match_id` is wired — not by any flag on the tournament.
- **Cascade deletes follow tournament scope.** Any table with `tournament_id` FK uses `ON DELETE CASCADE`.

---

## 6. Delete Policy Per Table

This is the most critical section. Before writing any repository method, look up the table here.

| Table                   | Policy             | Notes                                                                             |
| ----------------------- | ------------------ | --------------------------------------------------------------------------------- |
| `users`                 | Soft delete        | `UPDATE SET deleted_at = now()`                                                   |
| `tournaments`           | Soft delete        |                                                                                   |
| `communities`           | Soft delete        |                                                                                   |
| `players`               | Soft delete        |                                                                                   |
| `player_pairs`          | Soft delete        |                                                                                   |
| `groups`                | Soft delete        |                                                                                   |
| `courts`                | Soft delete        |                                                                                   |
| `phases`                | Soft delete        |                                                                                   |
| `rounds`                | Soft delete        |                                                                                   |
| `transaction`           | Soft delete        |                                                                                   |
| `prize_ranks`           | Soft delete        |                                                                                   |
| `user_roles`            | Hard delete        | SQL `DELETE`; junction table, no audit trail needed                               |
| `tournament_admins`     | Hard delete        | SQL `DELETE`; junction table                                                      |
| `player_registrations`  | Hard delete        | Immutable event record; no `updated_at`; no `deleted_at`                          |
| `group_members`         | Hard delete        | SQL `DELETE`; junction table                                                      |
| `group_standings`       | No delete          | UPDATE only — never DELETE                                                        |
| `second_place_rankings` | No delete          | UPDATE only — never DELETE                                                        |
| `matches`               | **No delete ever** | Not soft, not hard. Corrections via UPDATE only. Do not generate any DELETE path. |
| `roles`                 | No delete          | Seed-only lookup table                                                            |
| `transaction_type`      | No delete          | Seed-only lookup table                                                            |

**Soft delete rules for repository implementations:**

- `list()` — filter `.filter(Column::DeletedAt.is_null())` by default. Skip filter when `include_deleted = true`.
- `count()` — apply the same `deleted_at` filter as `list()`.
- `find_by_id()` — filter `deleted_at IS NULL` by default.
- `delete()` — `UPDATE SET deleted_at = now()`. First check `deleted_at IS NULL`; if already set, return `AppError::<Entity>AlreadyDeleted(id)`.
- `restore()` — `UPDATE SET deleted_at = NULL`. First check `deleted_at IS Some`; if already null, return the entity-specific not-deleted conflict (for example `AppError::<Entity>NotDeleted(id)`).
- `update()` — reject if `deleted_at IS Some`, return `AppError::<Entity>NotFound(id)`.

**PD sync (group_standings only):** Whenever `pf` or `pa` is updated, the service must also recompute `pd = pf - pa` in the same UPDATE statement. Ranking starts with wins desc → PD desc → PF desc; exact two-way head-to-head and deterministic fallback behavior are documented in `docs/match_state_machine.md`.

**Bracket progression (matches only):** Completion and walkover are app-side transactional lifecycle operations — no DB triggers. When third-place topology resolves cleanly, the source result, winner advancement into an empty slot of a `pending` downstream match, deterministic third-place routing, participant snapshots, and eligible group-standing updates commit or roll back together; occupied slots, sibling duplication, non-`pending` downstream matches, and integrity failures reject the operation. Malformed or ambiguous third-place topology is the documented deferred exception. Automatic prize-rank creation on Final/3rd-place completion is decision-gated and not currently implemented; prize-rank rows are created manually through the prize-ranks API. See `docs/match_state_machine.md` for the authoritative lifecycle contract.

---

## 7. Implementation Progress

Use this to understand what already exists before adding new code.

| Module                                  | Status      | Notes                                                                 |
| --------------------------------------- | ----------- | --------------------------------------------------------------------- |
| Auth (login, register, logout, profile) | ✅ Complete | JWT-based; public self-registration is mounted but disabled with 403 |
| Users CRUD                              | ✅ Complete | Soft delete, superadmin only                                          |
| Roles (read-only)                       | ✅ Complete | Seed data                                                             |
| Tournament CRUD                         | ✅ Complete | Soft delete                                                           |
| Communities CRUD                        | ✅ Complete | Scoped to tournament                                                  |
| Players CRUD                            | ✅ Complete | Scoped to tournament                                                  |
| Player Pairs CRUD                       | ✅ Complete | Soft delete                                                           |
| Player Registrations                    | ✅ Complete | Hard delete, immutable event                                          |
| Courts CRUD                             | ✅ Complete | Soft delete                                                           |
| Groups CRUD                             | ✅ Complete | Soft delete                                                           |
| Group Members                           | ✅ Complete | Managed as part of the group aggregate; no standalone member routes   |
| Group Standings                         | ✅ Complete | Update-only table, no delete                                          |
| Second Place Rankings                   | ✅ Complete | Update-only table, no delete                                          |
| Transaction Types (read-only)           | ✅ Complete | Reference-data reads                                                  |
| Phases CRUD                             | ✅ Complete | Soft delete, scoped to tournament                                     |
| Rounds CRUD                             | ✅ Complete | Soft delete, scoped to phase                                          |
| Matches                                 | ✅ Complete | No delete; bracket progression and operations implemented             |
| Transactions                            | ✅ Complete | Soft delete and restore                                               |
| Prize Ranks                             | ✅ Complete | Soft delete and restore; manual CRUD only                             |

There is no implemented ledger-periods module; do not treat it as an existing API surface. Automatic prize-rank creation after match completion remains decision-gated and unimplemented.

---

## 8. RBAC System

**Three roles** (seed data in `roles` table, IDs are fixed):

| ID  | Name         | Access                                                                          |
| --- | ------------ | ------------------------------------------------------------------------------- |
| 1   | `superadmin` | Full access to all endpoints and all tournaments                                |
| 2   | `admin`      | Auth + contextual access to assigned tournaments only (via `tournament_admins`) |
| 3   | `viewer`     | Auth endpoints only                                                             |

**JWT Claims structure:**

```rust
pub struct Claims {
    pub sub: String,        // user UUID as string
    pub email: String,
    pub roles: Vec<String>, // e.g., ["admin"]
    pub exp: usize,         // Unix timestamp expiry (24h)
}
```

**Two middleware layers** in `src/api/router.rs`:

1. `auth_middleware` — validates JWT, reloads fresh user/role state, and stores fresh claims in request extensions. Returns 401 if invalid/missing.
2. `require_superadmin` or `require_admin_or_superadmin` — checks database-fresh role membership. Returns 403 if insufficient.

**Contextual access for admins** — admin users can only access tournaments where a row exists in `tournament_admins` for their `user_id`. Superadmins bypass this check entirely. Services enforce this decision through `TournamentAccessPolicy` before repository access:

```rust
self.access_policy
    .require_access(actor, tournament_id)
    .await?;
```

**Apply the centralized access policy to every new tournament-scoped service.** Repositories normally receive already scoped tournament IDs and visibility predicates; do not reimplement per-user authorization joins in nested-resource repository list or count queries. The top-level `/tournaments` list/count is the deliberate exception: its `tournament_admins` join is the visibility predicate that defines the accessible set, and `count()` must mirror it exactly.

**Permission pattern for new routes:**

- Tournament-scoped resources → `admin` + `superadmin` for read/write
- System-level resources (users, roles) → `superadmin` only
- Auth endpoints → public or any authenticated user
- Public registration endpoints → no auth required

---

## 9. CRUD Implementation Checklist

When adding a new resource, follow these steps in order. Do not skip steps.

### Step 1 — Migration

```bash
sea-orm-cli migrate generate create_<entity_plural>_table
```

- Implement `up()` with `Table::create()`. Include `deleted_at TIMESTAMPTZ NULL` for soft-delete tables.
- Implement `down()` with `Table::drop()`.
- Register in `migration/src/lib.rs` — append to end, never insert in the middle.
- Run: `sea-orm-cli migrate up --database-url <DATABASE_URL>`

### Step 2 — Generate Entity

```bash
sea-orm-cli generate entity \
  --database-url <DATABASE_URL> \
  --output-dir src/infrastructure/database/entities \
  --date-time-crate chrono
```

- Do not write entities by hand. Do not add `--with-serde` — serialization is handled by DTOs only.
- Register the new module in `src/infrastructure/database/entities/mod.rs`.

### Step 3 — Domain Layer

**3a. Domain model** (`src/domain/models/<entity>.rs`):

- Plain Rust struct, derive `Debug` + `Clone`.
- Include `pub deleted_at: Option<chrono::DateTime<chrono::Utc>>` for soft-delete tables.
- Zero imports from Axum, SeaORM, or infrastructure.

**3b. Repository trait** (`src/domain/repositories/<entity>_repository.rs`):

- Use `#[async_trait::async_trait]`.
- Methods depend on delete policy (see Section 6). For soft-delete tables: `list`, `count`, `find_by_id`, `create`, `update`, `delete`, `restore`. For hard-delete: same but no `restore`. For no-delete: `list`, `count`, `find_by_id`, `create`, `update` only.
- Define `<Entity>ListParams` in the same file: `page: u64` (1-based), `page_size: u64`, `search: Option<String>`, `include_deleted: bool`.
- Trait must be `Send + Sync`.
- **`count()` signature must always include `user_id: Option<Uuid>` and `is_superadmin: bool`** — even for tournament-scoped resources. This ensures `total` in paginated responses reflects what the caller is allowed to see, not the global table count.

**3c.** Register new modules in `src/domain/models/mod.rs` and `src/domain/repositories/mod.rs`.

### Step 4 — Error Variants

Add to `src/error.rs` (never create a new error file):

```rust
<Entity>NotFound(Uuid),
<Entity>EmptyRequiredField(&'static str),
<Entity>AlreadyDeleted(Uuid),  // only for soft-delete tables
```

Add HTTP mappings to the existing `IntoResponse` impl.

### Step 5 — Infrastructure

Create `src/infrastructure/database/sea_<entity>_repository.rs`:

- Struct: `Sea<Entity>Repository { db: Arc<DatabaseConnection> }` with a `new(db: Arc<DatabaseConnection>)` constructor.
- Implement the domain trait.
- Map SeaORM models → domain models via a private `to_domain()` function. Never return raw SeaORM models up the stack.
- Apply soft-delete filtering rules from Section 6.
- For `list()`: use `ILIKE` for case-insensitive search on name/title. Apply `.offset((page-1) * page_size).limit(page_size)` for pagination.
- Validate required string fields before hitting the DB; return typed `AppError` if blank.
- **For `count()`:** apply the exact same visibility, soft-delete, search, and tournament-scope predicates as `list()` after the service has authorized the actor through `TournamentAccessPolicy`. **Never implement `count()` that describes a different row set from `list()`** — an admin seeing `"total": 81` when the list can contain only 1 accessible tournament is a real bug that has occurred in this codebase.

Register in `src/infrastructure/database/mod.rs`.

### Step 6 — Service

Create `src/services/<entity>_service.rs`:

- Holds `repo: Arc<dyn <Entity>Repository>`.
- Constructor: `pub fn new(repo: Arc<dyn <Entity>Repository>) -> Self`.
- In `list()`: cap `page_size` at 100 (clamp silently), default to 10 if 0.
- All other methods are thin delegations to the repo.

Register in `src/services/mod.rs`.

### Step 7 — API Layer

**DTOs** (`src/api/dto/<entity>_dto.rs`):

```rust
pub struct Create<Entity>Dto { /* required fields */ }       // Deserialize
pub struct Update<Entity>Dto { /* all Option<> fields */ }   // Deserialize
pub struct <Entity>QueryParams {                              // Deserialize
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub include_deleted: bool,
}
pub struct <Entity>Dto {                                      // Serialize
    /* all fields */
    pub deleted_at: Option<chrono::DateTime<chrono::Utc>>, // serialized as ISO 8601
}
```

- Use the same `<Entity>Dto` for both list and detail responses.
- Do not create a separate service-level input type.

**Handler** (`src/api/handlers/<entity>_handler.rs`) — six functions:

| Function           | Method | Path                       |
| ------------------ | ------ | -------------------------- |
| `list_<entities>`  | GET    | `/<entities>`              |
| `get_<entity>`     | GET    | `/<entities>/{id}`         |
| `create_<entity>`  | POST   | `/<entities>`              |
| `update_<entity>`  | PUT    | `/<entities>/{id}`         |
| `delete_<entity>`  | DELETE | `/<entities>/{id}`         |
| `restore_<entity>` | POST   | `/<entities>/{id}/restore` |

- `list`: extract `Query<<Entity>QueryParams>`, call `service.list()` and `service.count()` with identical filtering/authorization context, and return `SuccessResponse<ListResponse<<Entity>Dto>>` whose `data` is `{ items, total, page, limit }`. Current handlers generally perform those calls sequentially; do not describe concurrency as an existing invariant. **Pass `user_id` and `is_superadmin` to both `service.list()` and `service.count()` — they must receive identical RBAC context. Never call `count()` with fewer arguments than `list()`.**
- Follow ADR-0005: successful create, update, delete, and restore endpoints return HTTP 200 in the unversioned API. Do not introduce 201 or 204 without a superseding compatibility decision.
- `create` and `update`: return HTTP 200 with the resource inside the standard success envelope `data` field.
- `delete`: return HTTP 200 with `data: {}`.
- `restore`: return HTTP 200 with the restored resource in `data`.
- All handlers return `Result<_, AppError>` — never `.unwrap()`.

**Router** (`src/api/router.rs`): append a new `Router` and merge with `.merge()`. Never replace existing routes.

Register DTO and handler modules in their `mod.rs` files.

### Step 8 — Wire in the application composition

1. Instantiate `Sea<Entity>Repository::new(db_arc.clone())` in `src/app.rs`.
2. Wrap in `Arc::new(...)` if the constructor does not already return shared state.
3. Pass into `Arc::new(<Entity>Service::new(repo))`.
4. Merge the entity router in the `build_app` router composition, following the existing module pattern.

Do not remove existing wiring — only add. `src/main.rs` remains process startup and calls the composition layer.

### Step 9 — Smoke Test

Create `scripts/smoke_test_<entity_plural>.sh`. Must be self-contained, use only `curl` + `jq`, exit 0 on all pass. Cover 14 scenarios in order: create valid, create missing field, list default, list with search, list paginated, get by id, get 404, update valid, update 404, delete, delete already-deleted (409), list include_deleted, restore, update after soft-delete (404).

### Step 10 — Postman Collection

Create `scripts/gen_postman_<entity_plural>.py` that generates `postman/<entity_plural>_collection.json`. Run after smoke tests pass.

---

## 10. Hard Constraints (Never Violate)

- Never bypass layers — no DB access in handlers or services directly.
- Never return SeaORM entity models outside the infrastructure layer.
- Never import from `infrastructure` inside `domain`.
- Never use `.unwrap()` or `.expect()` in library code. Only `.expect()` is allowed in `main.rs` startup.
- Never add a bare `String` error variant (except `BadRequest(String)` which already exists).
- Never use `DELETE` SQL for soft-delete tables. Always `UPDATE SET deleted_at = now()`.
- Never generate any DELETE path for `matches`, `group_standings`, `second_place_rankings`, `roles`, or `transaction_type`.
- Never store a running balance column — always compute with SQL window function.
- Never add `gen_random_uuid()` as a column default — UUIDs come from the app layer.
- Never use `DECIMAL` or `FLOAT` for money — always `INTEGER` (IDR).
- Never use `TIMESTAMP WITHOUT TIME ZONE` — always `TIMESTAMPTZ`.
- Never add scoring config to `tournaments`, `phases`, or `rounds` — `points_to_win` lives on `matches` only.
- Always use `JsonExtractor<T>` instead of `Json<T>` for request body extraction in handlers.
- Always apply `WHERE deleted_at IS NULL` in repository queries for soft-delete tables (unless `include_deleted = true`).
- Always run `cargo build` before considering any step done — it must pass with zero errors and zero warnings.
- **Never implement `count()` without RBAC context (`user_id`, `is_superadmin`).** `list()` and `count()` must apply identical access filters — mismatched filtering produces a wrong `total` in paginated responses while `items` looks correct, making the bug invisible without inspecting the metadata.
