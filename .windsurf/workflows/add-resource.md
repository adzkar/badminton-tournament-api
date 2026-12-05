---
description: Add a new CRUD resource following layered architecture, schema rules, and git conventions
---

# Workflow: Add a New CRUD Resource

This workflow guides you through creating a full CRUD resource for a new entity following the project's layered architecture, database schema rules, and git commit conventions.

## Step 0 — Gather Entity Information

Before starting, you need to gather the following information about the entity you want to create:

**Ask the user for:**

1. **Entity name** (singular, snake_case): e.g., `player`, `tournament`, `match`
2. **Entity plural form** (snake_case): e.g., `players`, `tournaments`, `matches`
3. **Fields** with types and constraints:
   - Field name (snake_case)
   - Data type (following database_schema.md rules)
   - Constraints (NOT NULL, UNIQUE, DEFAULT, etc.)
   - Foreign key references (if any)
4. **Delete policy** (refer to database_schema.md):
   - `soft` - uses `deleted_at` column (default for most tables)
   - `hard` - permanent delete (for junction tables like `user_roles`, `group_members`)
   - `none` - no delete operation at all (for `matches`, `match_sets`, `roles`, `transaction_type`)

**Validate against schema rules:**

- **Primary key**: Must be `UUID` (app-generated, NOT database default like `gen_random_uuid()`)
- **Foreign keys**: Must be `UUID` for tournament-scoped tables
- **Monetary fields**: Must be `INTEGER` in IDR (never DECIMAL or FLOAT)
- **Timestamps**: Must be `TIMESTAMPTZ` (timezone-aware)
- **Soft delete tables**: Must include `deleted_at TIMESTAMPTZ NULL` column
- **Cascade deletes**: Tournament-scoped tables need `ON DELETE CASCADE` on foreign keys
- **No delete tables**: `matches` and `match_sets` have no delete operation
- **Seed tables**: `roles` and `transaction_type` have no delete operation

---

## Step 1 — Create Feature Branch

Create a new feature branch for this work. The branch name will be automatically generated based on the entity name.

```bash
git checkout -b feat/add-<entity_plural>
```

For example, if adding a "players" resource, the branch would be `feat/add-players`.

**No commit** - this is just branch creation.

---

## Step 2 — Migration

1. From the project root, generate a new migration file:

   ```bash
   sea-orm-cli migrate generate create_<entity_plural>_table
   ```

2. Open the generated file in `migration/src/`. Implement the `up` method using SeaORM's `Table::create()` builder:
   - Primary key: `id UUID NOT NULL` (no default, app-generated)
   - All fields with correct types and constraints
   - If soft delete: `.col(ColumnDef::new(<Entity>Fields::DeletedAt).timestamp_with_time_zone().null())`
   - Foreign keys with `ON DELETE CASCADE` for tournament-scoped tables
   - Timestamps: `created_at TIMESTAMPTZ NOT NULL DEFAULT now()`, `updated_at TIMESTAMPTZ NOT NULL DEFAULT now()`

3. Implement the `down` method using `Table::drop()`.

4. Register the new migration struct inside `migration/src/lib.rs` in the `migrations()` vec. **Append to the end** - never insert in the middle.

5. Run the migration:

   ```bash
   sea-orm-cli migrate up --database-url postgres://postgres:password@localhost:5432/tournament_db
   ```

6. **Commit** (after migration file is created and registered):
   ```bash
   git add migration/
   git commit -m "feat(migration): add <entity_plural> table"
   ```

---

## Step 3 — Generate Entity

Run the following command to generate the SeaORM entity from the live schema. Do not write the entity file by hand.

```bash
sea-orm-cli generate entity \
  --database-url postgres://postgres:password@localhost:5432/tournament_db \
  --output-dir src/infrastructure/database/entities \
  --date-time-crate chrono
```

**Note:** Do not generate Serde traits for the database entities. Serialization is handled exclusively by API DTOs.

Register the new entity module in `src/infrastructure/database/entities/mod.rs` if it is not already present.

> **Note:** The `src/infrastructure/database/entities/` directory is generated but tracked in git. Regenerate it deliberately after schema changes and commit the resulting canonical entity diff so builds and reviews use the same definitions.

**Commit generated entities intentionally** — include the entity diff with the schema/model change that caused it.

---

## Step 4 — Domain Layer

**3a. Domain model** — create `src/domain/models/<entity>.rs`:

- A plain Rust struct with derived `Debug` and `Clone`
- If soft delete: Include `pub deleted_at: Option<chrono::DateTime<chrono::Utc>>`
- No imports from Axum, SeaORM, or any infrastructure crate

**3b. Repository trait** — create `src/domain/repositories/<entity>_repository.rs`:

- Use `#[async_trait::async_trait]`
- Declare exactly these methods:
  ```rust
  async fn list(&self, params: <Entity>ListParams) -> Result<Vec<<Entity>>, AppError>;
  async fn count(&self, ...same filters and actor context as list...) -> Result<u64, AppError>;
  async fn find_by_id(&self, id: Uuid) -> Result<<Entity>, AppError>;
  async fn create(&self, ...) -> Result<<Entity>, AppError>;
  async fn update(&self, id: Uuid, ...) -> Result<<Entity>, AppError>;
  async fn delete(&self, id: Uuid) -> Result<(), AppError>;      // soft delete (if applicable)
  async fn restore(&self, id: Uuid) -> Result<<Entity>, AppError>; // undo soft delete (if applicable)
  ```
- Define `<Entity>ListParams` as a plain struct:
  ```rust
  pub struct <Entity>ListParams {
      pub page: u64,                      // 1-based
      pub page_size: u64,                 // default 10, max 100
      pub search: Option<String>,
      pub include_deleted: bool,          // false by default
  }
  ```
- The trait must be `Send + Sync`
- If delete policy is `hard`, keep `delete` but omit `restore`; if delete policy is `none`, omit both `delete` and `restore`

**3c. Register modules** — add the new model and repository to their respective `mod.rs` files under `src/domain/models/` and `src/domain/repositories/`.

**Commit:**

```bash
git add src/domain/
git commit -m "feat(domain): add <Entity> model and repository trait"
```

---

## Step 5 — Error Handling

Open `src/error.rs`. Add typed error variants for this entity — never add a generic string variant. At minimum add:

```rust
<Entity>NotFound(Uuid),
<Entity>EmptyRequiredField(&'static str),
<Entity>AlreadyDeleted(Uuid),  // only for soft-delete tables
```

Add the corresponding HTTP mappings inside the existing `IntoResponse` implementation:

- `NotFound` → `404`
- `EmptyRequiredField` → `400`
- `AlreadyDeleted` → `409`

**Note:** The `BadRequest(String)` variant already exists in `AppError` for JSON deserialization errors. Do not add another string-based error variant.

Do not create a new error file. Append to the existing `AppError` enum and its `IntoResponse` impl.

**Commit:**

```bash
git add src/error.rs
git commit -m "feat: add <Entity> error variants"
```

---

## Step 5b — Custom JSON Extractor

The project uses a custom `JsonExtractor<T>` in `src/error.rs` instead of Axum's standard `Json` extractor. This ensures that JSON deserialization errors return proper JSON error responses instead of plain text strings.

Import it in handlers:

```rust
use crate::error::{AppError, JsonExtractor};
```

Use it in handler signatures:

```rust
JsonExtractor(dto): JsonExtractor<CreateDto>
```

---

## Step 6 — Infrastructure Layer

Create `src/infrastructure/database/sea_<entity>_repository.rs`.

- Define a struct `Sea<Entity>Repository { db: Arc<DatabaseConnection> }` with a `new(db: Arc<DatabaseConnection>)` constructor
- Implement the domain repository trait on it
- Map SeaORM entity models to domain models using a private `to_domain()` function — never return raw SeaORM models up the stack

**Soft delete rules (apply consistently across all methods for soft-delete tables):**

- `list()`: by default filter `.filter(<entity>::Column::DeletedAt.is_null())`. When `include_deleted` is `true`, skip that filter
- `count()`: apply the same `DeletedAt` filter to keep the total consistent with `list()`
- `find_by_id()`: filter by `DeletedAt.is_null()` unless you have an explicit reason to include deleted records (e.g., inside `restore()`)
- `delete()`: do **not** issue a SQL `DELETE`. Instead issue an `UPDATE` that sets `deleted_at = NOW()`. Before updating, check that `deleted_at` is currently `NULL`; if not, return `AppError::<Entity>AlreadyDeleted(id)`
- `restore()`: issue an `UPDATE` that sets `deleted_at = NULL`. Before updating, check that `deleted_at` is currently `Some`; if it is `NULL` already, return the entity-specific not-deleted conflict (for example `AppError::<Entity>NotDeleted(id)`)
- `update()`: refuse to update a soft-deleted record — return `AppError::<Entity>NotFound(id)` if `deleted_at` is `Some`

**Repository Pattern for Soft-Delete Safety:**

To eliminate the risk of developers forgetting the `WHERE deleted_at IS NULL` clause, all database interactions must route through a dedicated Repository struct. This is a critical security measure:

- **No database queries in handlers:** Handlers should never contain SeaORM queries or raw SQL; all persistence operations belong in repository implementations.
- **Centralized soft-delete logic:** All soft-delete filtering is encapsulated within the repository layer. This ensures consistency and prevents accidental exposure of deleted records.
- **Standardized soft delete:** Ensure no repository uses `DELETE FROM` for tables that require soft deletes according to the database schema document. All deletions must be soft deletes via `UPDATE ... SET deleted_at = NOW()`.
- **Security checklist:**
  1. Verify no SeaORM or raw SQL queries exist in handlers or services
  2. Confirm all repository methods consistently apply `WHERE deleted_at IS NULL` for soft-delete tables
  3. Ensure `delete()` methods use `UPDATE` not `DELETE` for soft-delete tables
  4. Write integration tests verifying that deleted records are not accessible through standard queries

**For hard delete tables:**

- `delete()`: issue a SQL `DELETE`
- No `restore()` method needed
- No `deleted_at` filtering needed

**For no-delete tables:**

- Omit `delete()` and `restore()` methods entirely

**Additional rules:**

- For `list()`: apply case-insensitive filtering by converting the search term to lowercase and using `like` on the `title` / `name` field when `search` is `Some`. Apply `.offset()` and `.limit()` for pagination. Offset is calculated as `(page - 1) * page_size`
- For any mutating method: validate that required string fields are not blank before hitting the database; return the appropriate typed `AppError` variant if they are

Register the new module in `src/infrastructure/database/mod.rs`.

**Commit:**

```bash
git add src/infrastructure/
git commit -m "feat(infra): implement Sea<Entity>Repository"
```

---

## Step 7 — Service Layer

Create `src/services/<entity>_service.rs`.

- The service holds `repo: Arc<dyn <Entity>Repository>`
- Provide a `new(repo: Arc<dyn <Entity>Repository>) -> Self` constructor
- For the `list` method, enforce the `page_size` cap of **100** here — clamp any incoming value silently. Set the default to **10** if `page_size` is 0. Pass `include_deleted` through from the caller unchanged
- All other methods are thin delegations to the repository — no business logic duplication

Register the module in `src/services/mod.rs`.

**Commit:**

```bash
git add src/services/
git commit -m "feat(service): add <Entity>Service"
```

---

## Step 8 — API Layer

**7a. DTOs** — create `src/api/dto/<entity>_dto.rs`:

```rust
// Input
pub struct Create<Entity>Dto { /* required fields */ }
pub struct Update<Entity>Dto { /* all fields Optional<> */ }

// Query params for list endpoint
pub struct <Entity>QueryParams {
    #[serde(default = "default_page")]
    pub page: u64,
    #[serde(default = "default_page_size")]
    pub page_size: u64,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub include_deleted: bool,   // soft-delete filter
}

// Response — single item
pub struct <Entity>ResponseDto {
    /* all fields */
    pub deleted_at: Option<chrono::DateTime<chrono::Utc>>, // serialized as ISO 8601, None when active
}

// Responses use the shared types:
// SuccessResponse<T> { message: String, data: T }
// ListResponse<T> { items: Vec<T>, total: i64, page: i64, limit: i64 }
```

- Derive `Deserialize` on inputs and query params, `Serialize` on responses
- Implement `From<<Entity>> for <Entity>ResponseDto`
- Do **not** create a separate service-level input type — pass DTOs directly into the service

**7b. Handler** — create `src/api/handlers/<entity>_handler.rs` with these six functions (omit delete/restore if delete policy is hard or none):

| Function           | Method | Path                      |
| ------------------ | ------ | ------------------------- |
| `list_<entities>`  | GET    | `/<entities>`             |
| `get_<entity>`     | GET    | `/<entities>/{id}`         |
| `create_<entity>`  | POST   | `/<entities>`             |
| `update_<entity>`  | PUT    | `/<entities>/{id}`         |
| `delete_<entity>`  | DELETE | `/<entities>/{id}`         |
| `restore_<entity>` | POST   | `/<entities>/{id}/restore` |

- Import the custom extractor: `use crate::error::{AppError, JsonExtractor};`
- For POST/PUT handlers that accept JSON bodies, use `JsonExtractor(dto): JsonExtractor<CreateDto>` instead of `Json(dto): Json<CreateDto>`
- `list_<entities>` extracts `Query<<Entity>QueryParams>`, builds a `<Entity>ListParams` (applying defaults: page defaults to 1, page_size defaults to 10, include_deleted defaults to false), calls `service.list()` and `service.count()` with identical filtering/authorization context, and returns `SuccessResponse<ListResponse<<Entity>Dto>>` with `data.items`, `data.total`, `data.page`, and `data.limit`. Current handlers generally perform those calls sequentially; do not describe concurrency as an existing invariant.
- Follow ADR-0005: successful create, update, delete, and restore endpoints return HTTP 200 in the unversioned API. Do not introduce 201 or 204 without a superseding compatibility decision.
- `create_<entity>` and `update_<entity>` return the resource in `data` inside the standard success envelope
- `delete_<entity>` returns HTTP 200 with `data: {}` on success (soft delete — record is still in DB)
- `restore_<entity>` returns HTTP 200 with the restored resource in `data`
- All handlers return `Result<_, AppError>` — never `.unwrap()`

**7c. Router** — add routes for this entity inside `src/api/router.rs`. Do not replace existing routes — append a new `Router` and merge it with `.merge()`.

**RBAC Middleware Selection:**

Choose the appropriate middleware based on the resource type:

- **Tournament-scoped resources** (communities, players, pairs, groups, courts, phases, rounds, matches, transactions, prize ranks, billing, etc.): Use `require_admin_or_superadmin` plus service-level tournament-assignment checks where applicable
- **User/Role management and tournament mutations** (users, roles, tournament create/update/delete/restore): Use `require_superadmin`
- **Auth endpoints:** login, disabled register, and logout are intentionally public compatibility routes; only `/auth/profile` uses `auth_middleware`

Example for tournament-scoped resources:

```rust
let protected_routes = Router::new()
    .route("/<entities>", get(<entity>_handler::list_<entities>))
    .route("/<entities>", post(<entity>_handler::create_<entity>))
    .route("/<entities>/{id}", get(<entity>_handler::get_<entity>))
    .route("/<entities>/{id}", put(<entity>_handler::update_<entity>))
    .route("/<entities>/{id}", delete(<entity>_handler::delete_<entity>))
    .route("/<entities>/{id}/restore", post(<entity>_handler::restore_<entity>))
    .route_layer(axum::middleware::from_fn(require_admin_or_superadmin))
    .route_layer(axum::middleware::from_fn_with_state(
        auth_service,
        auth_middleware,
    ))
    .with_state(<entity>_service);
```

Register new DTO and handler modules in their respective `mod.rs` files.

**Commit:**

```bash
git add src/api/
git commit -m "feat(api): add <Entity> DTOs, handlers, and routes"
```

---

## Step 9 — Wire in the application composition

In `src/app.rs`, after the existing dependency injection block:

1. Instantiate `Sea<Entity>Repository::new(db_arc.clone())`
2. Wrap it in `Arc::new(...)` if the constructor does not already return shared state
3. Pass it into `Arc::new(<Entity>Service::new(repo))`
4. Merge the entity router in the `build_app` router composition, following the existing module pattern

Do not remove existing wiring — only add. `src/main.rs` remains responsible for process startup and calls the composition layer.

**Commit:**

```bash
git add src/app.rs src/api/router.rs
git commit -m "feat: wire <Entity> application composition"
```

---

## Step 10 — Smoke Test

Create a shell script at `scripts/smoke_test_<entity_plural>.sh`. The script must be self-contained, executable (`chmod +x`), and require only `curl` and `jq`.

**Structure and rules:**

```bash
#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${BASE_URL:-http://localhost:3000}"
TOKEN="${TOKEN:-}"
PASS=0; FAIL=0

# Helper: coloured output
green() { echo -e "\033[32m✔ $*\033[0m"; }
red()   { echo -e "\033[31m✗ $*\033[0m"; }

# Helper: assert HTTP status code
assert_status() {
  local label="$1" expected="$2" actual="$3"
  if [ "$actual" -eq "$expected" ]; then
    green "$label (HTTP $actual)"
    ((PASS++))
  else
    red "$label — expected HTTP $expected, got $actual"
    ((FAIL++))
  fi
}

AUTH_HEADER=""
[ -n "$TOKEN" ] && AUTH_HEADER="-H \"Authorization: Bearer $TOKEN\""
```

**Scenarios to cover, in order:**

1. **Create — valid payload** → expect `200`, capture `data.id` from the success envelope
2. **Create — missing required field** → expect `400`
3. **List — no filters** → expect `200`, assert `data.items` is an array and `data.total >= 1`
4. **List — search filter** → `?search=<known_value>` → expect `200`, assert `data.items` is non-empty
5. **List — pagination** → `?page=1&page_size=1` → expect `200`, assert `data.items` length equals `1` and `data.limit` is `1`
6. **Get by ID — existing** → expect `200`, assert `data.id` matches
7. **Get by ID — non-existent** → use a valid random UUID such as `00000000-0000-0000-0000-000000000000` → expect `404`
8. **Update — valid payload** → expect `200`
9. **Update — non-existent** → expect `404`
10. **Delete (soft)** → expect `200`, assert `data` is an empty object and the row is gone from the default list
11. **Delete — already deleted** → repeat the same id → expect `409` (only for soft-delete)
12. **List with `include_deleted=true`** → expect `200`, assert the deleted record appears in `data.items` with a non-null `deleted_at` (only for soft-delete)
13. **Restore** → `POST /<entities>/<id>/restore` → expect `200`, assert `data.deleted_at` is null (only for soft-delete)
14. **Update soft-deleted record** → expect `404` (only for soft-delete)

Omit delete/restore scenarios if delete policy is hard or none.

End the script with a summary block:

```bash
echo ""
echo "Results: $PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ] && exit 0 || exit 1
```

Make the script executable:

```bash
chmod +x scripts/smoke_test_<entity_plural>.sh
```

Run the smoke test and ensure all scenarios pass.

**Commit:**

```bash
git add scripts/
git commit -m "test: add <Entity> smoke test script"
```

---

## Step 11 — Generate Postman Collection

After the smoke tests pass, run the Python script to auto-generate a Postman Collection v2.1 JSON file using the live API testing approach.

1. Duplicate the template script:

   ```bash
   cp scripts/gen_postman_<resource_name>.py scripts/gen_postman_<entity_plural>.py
   ```

2. Open `scripts/gen_postman_<entity_plural>.py` and configure the **"Configuration & Payloads"** section:
   - Set `ENTITY` to the singular entity name (snake_case)
   - Set `ENTITY_PLURAL` to the plural form
   - Set `FOLDER_NAME` to `ENTITY_PLURAL` (e.g., "users", "tournaments")
   - Configure `USE_AUTH`, `LOGIN_PATH`, `LOGIN_PAYLOAD` if authentication is required
   - Set up `CREATE_BODY_SUCCESS` and `CREATE_BODY_BAD_REQUEST` payloads
   - Set up `UPDATE_BODY` payload

3. Customize the **"Smoke Test Runner"** section to test all 6 endpoints (or fewer if delete policy is hard/none):
   - Add test calls for GET list, GET by ID, POST create, PUT update, DELETE delete, POST restore
   - Capture the actual JSON responses from the running API

4. Customize the **"Postman Collection Builder"** section:
   - Build requests for all endpoints
   - Add the items to the folder with captured responses

5. Run the generator:

   ```bash
   BASE_URL=http://localhost:3000 python3 scripts/gen_postman_<entity_plural>.py
   ```

6. Verify that `postman/api_collection.json` is updated with the new folder for this resource.

**Commit:**

```bash
git add scripts/ postman/
git commit -m "chore: add <Entity> Postman collection generator"
```

---

## Step 12 — Update Documentation

After adding a new resource, update the documentation to reflect the new endpoints:

1. **Update `docs/api_endpoints.md`:**
   - Add a new section for the resource with all endpoints
   - Include RBAC requirements (public, authenticated, or superadmin only)
   - Follow the existing format

2. **Update `docs/rbac_system.md`:**
   - Add the new endpoints to the permission matrix table
   - Mark which roles can access each endpoint (typically superadmin only for tournament-scoped resources)

3. **Commit documentation updates:**

   ```bash
   git add docs/
   git commit -m "docs: add <Entity> endpoints to API documentation"
   ```

---

## Step 13 — Final Verification

1. Run `cargo build` — ensure no errors or warnings
2. Verify migration status: `sea-orm-cli migrate status`
3. Run smoke test again: `./scripts/smoke_test_<entity_plural>.sh` — ensure all scenarios pass

**Optional tag:**

```bash
git tag -a v0.x.0 -m "<Entity> CRUD complete"
```

---

## Step 14 — Merge to Master

After all verification is complete, merge the feature branch back to master.

1. **Pull latest changes from master:**

   ```bash
   git checkout master
   git pull origin master
   ```

2. **Merge the feature branch:**

   ```bash
   git merge feat/add-<entity_plural>
   ```

3. **Resolve conflicts if any occur:**

   Check for conflicts:

   ```bash
   git status
   ```

   **For code files (src/, migration/, scripts/):**
   - Open each conflicted file and review the changes
   - Keep feature branch changes for the new entity being added
   - Keep master changes if they're unrelated bug fixes or improvements
   - If both branches have valid changes to the same section, manually merge both sets of changes
   - Mark conflicts as resolved: `git add <file>`

   **For `postman/api_collection.json`:**
   - Accept the conflicts during merge
   - After resolving conflicts, re-run all postman generator scripts to regenerate the complete collection:

     ```bash
     # List all postman generator scripts
     ls scripts/gen_postman_*.py

     # Run each generator script (example)
     BASE_URL=http://localhost:3000 python3 scripts/gen_postman_users.py
     BASE_URL=http://localhost:3000 python3 scripts/gen_postman_tournaments.py
     # ... run for all resources
     ```

   - This ensures all resources from both branches are included in the collection
   - Stage the regenerated collection: `git add postman/api_collection.json`

4. **Complete the merge:**

   ```bash
   git commit  # Only needed if there were conflicts
   ```

5. **Push to master:**

   ```bash
   git push origin master
   ```

6. **Delete the feature branch:**
   ```bash
   git branch -d feat/add-<entity_plural>
   ```

---

## Constraints (must follow at all times)

- Never inject a `DatabaseConnection` directly into a handler or service. Always go through a repository
- Never return a SeaORM entity model outside of the infrastructure layer. Always map to a domain model first
- Never add `use` imports from `infrastructure` inside `domain`. Dependency arrow is one-way: infrastructure implements domain traits, domain never imports infrastructure
- Never use `.unwrap()` or `.expect()` in library code. Only `.expect()` is permitted in `main.rs` during startup
- Never add a new `AppError` variant with a bare `String` payload, except for `BadRequest(String)` which already exists for JSON deserialization errors. Always attach typed, meaningful data for new error variants
- Never perform a hard `DELETE` on soft-delete tables — always set `deleted_at`. The only exception is a dedicated admin purge endpoint, which is out of scope here
- When adding a `cargo add`, run it from the correct directory (`migration/` or project root) depending on which crate needs the dependency
- Always use `JsonExtractor<T>` instead of `Json<T>` for request bodies in handlers to ensure proper JSON error responses on deserialization failure

---

## Definition of Done

The task is complete when all of the following are satisfied:

- [ ] `cargo build` passes with no errors or warnings
- [ ] Migration ran successfully and the table exists in PostgreSQL with proper schema
- [ ] All endpoints respond correctly via `curl` or a REST client
- [ ] The `GET /<entities>` endpoint returns `{ message, data: { items, total, page, limit } }` and correctly filters via `?search=`, paginates via `?page=&page_size=`, and supports `?include_deleted=true` (if applicable)
- [ ] `scripts/smoke_test_<entity_plural>.sh` exits `0` with all scenarios green
- [ ] `postman/api_collection.json` exists, imports into Postman cleanly, and all requests have correct success and error response examples
- [ ] Documentation updated in `docs/api_endpoints.md` and `docs/rbac_system.md`
