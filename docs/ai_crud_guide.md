## AI Instruction: Add a New CRUD Resource

You are working inside a **Rust + Axum + SeaORM + PostgreSQL** project that follows a strict layered architecture. Read `axum_project_architecture.md` at the project root before doing anything. Every decision you make must comply with the rules in that document.

---

### Your Task

Implement a full CRUD resource for **`<ENTITY_NAME>`** with the following fields:

```
<LIST YOUR FIELDS HERE>
e.g.
- id: i32 (primary key, auto-increment)
- title: String (not null)
- done: bool (not null, default false)
```

---

### Step 1 — Migration

1. From the project root, generate a new migration file:
   ```bash
   sea-orm-cli migrate generate create_<entity_plural>_table
   ```
2. Open the generated file in `migration/src/`. Implement the `up` method using SeaORM's `Table::create()` builder with the fields listed above. **Always include a `deleted_at` column for soft delete:**
   ```rust
   .col(ColumnDef::new(<Entity>Fields::DeletedAt).timestamp_with_time_zone().null())
   ```
   Implement the `down` method using `Table::drop()`.
3. Register the new migration struct inside `migration/src/lib.rs` in the `migrations()` vec. Maintain chronological order — append to the end, never insert in the middle.
4. Run the migration:
   ```bash
   sea-orm-cli migrate up --database-url postgres://postgres:password@localhost:5432/todos_db
   ```

---

### Step 2 — Generate Entity

Run the following command to generate the SeaORM entity from the live schema. Do not write the entity file by hand.

```bash
sea-orm-cli generate entity \
  --database-url postgres://postgres:password@localhost:5432/todos_db \
  --output-dir src/infrastructure/database/entities \
  --date-time-crate chrono
```

_Note: Do not generate Serde traits for the database entities. Serialization is handled exclusively by API DTOs._

Register the new entity module in `src/infrastructure/database/entities/mod.rs` if it is not already present.

> **Note:** The `src/infrastructure/database/entities/` directory is gitignored because it is auto-generated from the live database. Any developer can re-run the `sea-orm-cli generate entity` command against the database to regenerate these files.

---

### Step 3 — Domain Layer

**3a. Domain model** — create `src/domain/models/<entity>.rs`:

- A plain Rust struct with derived `Debug` and `Clone`.
- Include `pub deleted_at: Option<chrono::DateTime<chrono::Utc>>` in the struct.
- No imports from Axum, SeaORM, or any infrastructure crate.

**3b. Repository trait** — create `src/domain/repositories/<entity>_repository.rs`:

- Use `#[async_trait::async_trait]`.
- Declare methods based on the table's delete policy (check `database_schema.md`):

  ```rust
  // For soft delete tables (most tables):
  async fn list(&self, params: <Entity>ListParams) -> Result<Vec<<Entity>>, AppError>;
  async fn count(&self, search: Option<&str>, user_id: Option<Uuid>, is_superadmin: bool) -> Result<u64, AppError>;
  async fn find_by_id(&self, id: i32) -> Result<<Entity>, AppError>;
  async fn create(&self, ...) -> Result<<Entity>, AppError>;
  async fn update(&self, id: i32, ...) -> Result<<Entity>, AppError>;
  async fn delete(&self, id: i32) -> Result<(), AppError>;      // soft delete
  async fn restore(&self, id: i32) -> Result<<Entity>, AppError>; // undo soft delete

  // For hard delete tables (junction tables, immutable events):
  async fn list(&self, params: <Entity>ListParams) -> Result<Vec<<Entity>>, AppError>;
  async fn count(&self, search: Option<&str>, user_id: Option<Uuid>, is_superadmin: bool) -> Result<u64, AppError>;
  async fn find_by_id(&self, id: i32) -> Result<<Entity>, AppError>;
  async fn create(&self, ...) -> Result<<Entity>, AppError>;
  async fn delete(&self, id: i32) -> Result<(), AppError>;      // hard delete (SQL DELETE)
  // No restore() method for hard delete tables

  // For no delete tables (permanent records, update only):
  async fn list(&self, params: <Entity>ListParams) -> Result<Vec<<Entity>>, AppError>;
  async fn count(&self, search: Option<&str>, user_id: Option<Uuid>, is_superadmin: bool) -> Result<u64, AppError>;
  async fn find_by_id(&self, id: i32) -> Result<<Entity>, AppError>;
  async fn create(&self, ...) -> Result<<Entity>, AppError>;
  async fn update(&self, id: i32, ...) -> Result<<Entity>, AppError>;
  // No delete() or restore() methods for no delete tables
  ```

> ⚠️ **RBAC rule:** `count()` **must always receive `user_id` and `is_superadmin`** — even for tournament-scoped resources. Omitting RBAC context from `count()` causes `total` to reflect the global table count instead of what the caller is actually allowed to see, producing wrong pagination metadata.

- Define `<Entity>ListParams` as a plain struct in the same file:
  ```rust
  pub struct <Entity>ListParams {
      pub page: u64,                      // 1-based
      pub page_size: u64,                 // default 10, max 100
      pub search: Option<String>,
      pub include_deleted: bool,          // false by default
  }
  ```
- The trait must be `Send + Sync`.

**3c. Register modules** — add the new model and repository to their respective `mod.rs` files under `src/domain/models/` and `src/domain/repositories/`.

---

### Step 4 — Error Handling

Open `src/error.rs`. Add typed error variants for this entity — never add a generic string variant. At minimum add:

```rust
<Entity>NotFound(i32),
<Entity>EmptyRequiredField(&'static str),
<Entity>AlreadyDeleted(i32),
```

Add the corresponding HTTP mappings inside the existing `IntoResponse` implementation:

- `NotFound` → `404`
- `EmptyRequiredField` → `400`
- `AlreadyDeleted` → `409`

**Note:** The `BadRequest(String)` variant already exists in `AppError` for JSON deserialization errors. Do not add another string-based error variant.

Do not create a new error file. Append to the existing `AppError` enum and its `IntoResponse` impl.

---

### Step 4b — Custom JSON Extractor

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

### Step 5 — Infrastructure Layer

Create `src/infrastructure/database/<entity>_repo_impl.rs`.

- Define a struct `Postgres<Entity>Repository { pub db: DatabaseConnection }`.
- Implement the domain repository trait on it.
- Map SeaORM entity models to domain models using a private `to_domain()` function — never return raw SeaORM models up the stack.
- **Delete policy rules (check database_schema.md for table-specific requirements):**
  - **Soft delete tables** (most tables): Use the following rules:
    - `list()`: by default filter `.filter(<entity>::Column::DeletedAt.is_null())`. When `include_deleted` is `true`, skip that filter.
    - `count()`: apply the same `DeletedAt` filter to keep the total consistent with `list()`.
    - `find_by_id()`: filter by `DeletedAt.is_null()` unless you have an explicit reason to include deleted records (e.g., inside `restore()`).
    - `delete()`: do **not** issue a SQL `DELETE`. Instead issue an `UPDATE` that sets `deleted_at = NOW()`. Before updating, check that `deleted_at` is currently `NULL`; if not, return `AppError::<Entity>AlreadyDeleted(id)`.
    - `restore()`: issue an `UPDATE` that sets `deleted_at = NULL`. Before updating, check that `deleted_at` is currently `Some`; if it is `NULL` already, return `AppError::<Entity>NotFound(id)`.
    - `update()`: refuse to update a soft-deleted record — return `AppError::<Entity>NotFound(id)` if `deleted_at` is `Some`.
  - **Hard delete tables** (junction tables, immutable events): Use SQL `DELETE` directly:
    - `delete()`: issue a SQL `DELETE` command. No `deleted_at` column exists.
    - No `restore()` method — hard-deleted records cannot be restored.
    - Examples: `user_roles`, `tournament_admins`, `player_registrations`, `group_members`.
  - **No delete tables** (permanent records, update only): Do not implement delete at all:
    - No `delete()` method in the repository trait.
    - No `restore()` method.
    - Corrections are made via `update()` only.
    - Examples: `matches`, `group_standings`, `second_place_rankings`.
  - **Period-locked tables** (financial transactions): Additional validation:
    - Before any INSERT, UPDATE, or soft DELETE, check if the associated ledger period is locked.
    - If period is locked (non-null `locked_at`), reject the operation with a domain error.
    - Example: `transactions` table.

**Repository Pattern for Soft-Delete Safety:**

To eliminate the risk of developers forgetting the `WHERE deleted_at IS NULL` clause, all database interactions must route through a dedicated Repository struct. This is a critical security measure:

- **No raw SQL in handlers:** Search the codebase for `sqlx::query!` macros inside `src/handlers` or `src/controllers` and move them to repository implementations. Handlers should never contain database queries.
- **Centralized soft-delete logic:** All soft-delete filtering is encapsulated within the repository layer. This ensures consistency and prevents accidental exposure of deleted records.
- **Standardized soft delete:** Ensure no repository uses `DELETE FROM` for tables that require soft deletes according to the database schema document. All deletions must be soft deletes via `UPDATE ... SET deleted_at = NOW()`.
- **Security checklist:**
  1. Verify no `sqlx::query!` macros exist in handlers or services
  2. Confirm all repository methods consistently apply `WHERE deleted_at IS NULL` for soft-delete tables
  3. Ensure `delete()` methods use `UPDATE` not `DELETE` for soft-delete tables
  4. Write integration tests verifying that deleted records are not accessible through standard queries
- For `list()`: apply case-insensitive filtering using PostgreSQL's ILIKE operator on the `title` / `name` field when `search` is `Some`. Apply `.offset()` and `.limit()` for pagination. Offset is calculated as `(page - 1) * page_size`.
- For any mutating method: validate that required string fields are not blank before hitting the database; return the appropriate typed `AppError` variant if they are.

**RBAC in `count()` — Critical Rule:**

> ⚠️ **`count()` must apply the same RBAC filter as `list()`**. Failure to do so causes `total` to reflect the global table count, not what the caller can see — producing misleading pagination metadata (e.g., an admin assigned to 1 tournament seeing `"total": 81` instead of `"total": 1`).

This bug has been observed in production. It is easy to miss because `list()` visually returns the correct filtered rows, masking the incorrect `total`.

**Pattern for tournament-scoped resources (e.g., `/tournaments/{id}/courts`):**

The repository `count()` receives `user_id` and `is_superadmin` and performs the access check before counting:

```rust
// Repository impl
async fn count(
    &self,
    search: Option<&str>,
    tournament_id: Option<Uuid>,
    user_id: Option<Uuid>,
    is_superadmin: bool,
) -> Result<u64, AppError> {
    // RBAC check: non-superadmin without access returns 0
    if !is_superadmin {
        match (user_id, tournament_id) {
            (Some(uid), Some(tid)) => {
                let has_access = self.check_tournament_access(uid, tid).await?;
                if !has_access {
                    return Ok(0);
                }
            }
            _ => return Ok(0),
        }
    }
    // ... rest of count query
}
```

The service forwards the RBAC context:

```rust
pub async fn count(
    &self,
    search: Option<String>,
    tournament_id: Option<uuid::Uuid>,
    user_id: Option<uuid::Uuid>,
    is_superadmin: bool,
) -> Result<u64, AppError> {
    self.repo.count(search.as_deref(), tournament_id, user_id, is_superadmin).await
}
```

**Pattern for the top-level tournaments list (`/tournaments`):**

Use an `INNER JOIN` on `tournament_admins` in both `list()` and `count()` — not just `list()`:

```rust
if !is_superadmin {
    if let Some(uid) = user_id {
        query = query
            .join(JoinType::InnerJoin, tournaments::Relation::TournamentAdmins.def())
            .filter(tournament_admins::Column::UserId.eq(uid));
    } else {
        query = query.filter(tournaments::Column::Id.eq(Uuid::nil()));
    }
}
```

**Handler checklist — always pass RBAC context to both `list()` and `count()`:**

```rust
let tournaments = service.list(context).await?;
let total = service.count(params.search, Some(user_id), is_superadmin).await?;
//                                        ^^^^^^^^^^^  ^^^^^^^^^^^^^^
//                                        must be present — never omit
```

Register the new module in `src/infrastructure/database/mod.rs`.

---

### Step 6 — Service Layer

Create `src/services/<entity>_service.rs`.

- The service holds `repo: Arc<dyn <Entity>Repository>`.
- Provide a `new(repo: Arc<dyn <Entity>Repository>) -> Self` constructor.
- For the `list` method, enforce the `page_size` cap of **100** here — clamp any incoming value silently. Set the default to **10** if `page_size` is 0. Pass `include_deleted` through from the caller unchanged.
- All other methods are thin delegations to the repository — no business logic duplication.

Register the module in `src/services/mod.rs`.

---

### Step 7 — API Layer

**7a. DTOs** — create `src/api/dto/<entity>_dto.rs`:

```rust
// Input
pub struct Create<Entity>Dto { /* required fields */ }
pub struct Update<Entity>Dto { /* all fields Optional<> */ }

// Query params for list endpoint
pub struct <Entity>QueryParams {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub search: Option<String>,
    pub include_deleted: Option<bool>,   // soft-delete filter
}

// Response — single item (used for both list and detail endpoints)
pub struct <Entity>Dto {
    /* all fields */
    pub deleted_at: Option<String>,      // ISO 8601, None when active
}
```

- Derive `Deserialize` on inputs and query params, `Serialize` on responses.
- Use the same `<Entity>Dto` for both list and detail endpoints (no separate ListDto/DetailDto).
- Do **not** create a separate service-level input type — pass DTOs directly into the service.

**7b. Handler** — create `src/api/handlers/<entity>_handler.rs` with these six functions:

| Function           | Method | Path                       |
| ------------------ | ------ | -------------------------- |
| `list_<entities>`  | GET    | `/<entities>`              |
| `get_<entity>`     | GET    | `/<entities>/{id}`         |
| `create_<entity>`  | POST   | `/<entities>`              |
| `update_<entity>`  | PUT    | `/<entities>/{id}`         |
| `delete_<entity>`  | DELETE | `/<entities>/{id}`         |
| `restore_<entity>` | POST   | `/<entities>/{id}/restore` |

- Import the custom extractor: `use crate::error::{AppError, JsonExtractor};`
- For POST/PUT handlers that accept JSON bodies, use `JsonExtractor(dto): JsonExtractor<CreateDto>` instead of `Json(dto): Json<CreateDto>`.
- `list_<entities>` extracts `Query<<Entity>QueryParams>`, builds a `<Entity>ListParams` (applying defaults: page defaults to 1, page_size defaults to 10, include_deleted defaults to false), calls both `service.list()` and `service.count()` concurrently with `tokio::join!`, and returns `Paginated<Entity>ResponseDto`. **Crucially: Add an inline comment in this handler warning that `service.count()` may become a performance bottleneck on large tables and might need to be cached or made optional in the future.** ⚠️ **Always pass `user_id` and `is_superadmin` to `service.count()` — identical to what you pass to `service.list()`. Never call `count()` without RBAC context on a protected resource.**
- `create_<entity>` returns `StatusCode::CREATED` on success.
- `delete_<entity>` returns `StatusCode::NO_CONTENT` on success (soft delete — record is still in DB).
- `restore_<entity>` returns the restored resource with `StatusCode::OK`.
- All handlers return `Result<_, AppError>` — never `.unwrap()`.

**7c. Router** — add routes for this entity inside `src/api/router.rs`. Do not replace existing routes — append a new `Router` and merge it with `.merge()`.

Register new DTO and handler modules in their respective `mod.rs` files.

---

### Step 8 — Wire in `main.rs`

In `src/main.rs`, after the existing dependency injection block:

1. Instantiate `Postgres<Entity>Repository { db: db.clone() }`.
2. Wrap it in `Arc::new(...)`.
3. Pass it into `Arc::new(<Entity>Service::new(repo))`.
4. Pass the service into `create_router()` (update the router signature to accept the new service).

Do not remove existing wiring — only add.

---

### Step 9 — Smoke Test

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

1. **Create — valid payload** → expect `201`, capture `id` from response JSON.
2. **Create — missing required field** → expect `400`.
3. **List — no filters** → expect `200`, assert `results` is an array and `total >= 1`.
4. **List — search filter** → `?search=<known_value>` → expect `200`, assert `results` is non-empty.
5. **List — pagination** → `?page=1&page_size=1` → expect `200`, assert `results` length equals `1`.
6. **Get by ID — existing** → expect `200`, assert `id` field matches.
7. **Get by ID — non-existent** → `id=999999` → expect `404`.
8. **Update — valid payload** → expect `200`.
9. **Update — non-existent** → expect `404`.
10. **Delete (soft)** → expect `204`, assert the row is gone from the default list.
11. **Delete — already deleted** → repeat the same id → expect `409`.
12. **List with `include_deleted=true`** → expect `200`, assert the deleted record appears with a non-null `deleted_at`.
13. **Restore** → `POST /<entities>/<id>/restore` → expect `200`, assert `deleted_at` is null.
14. **Update soft-deleted record** → expect `404`.

End the script with a summary block:

```bash
echo ""
echo "Results: $PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ] && exit 0 || exit 1
```

The smoke test is considered passing only when `exit 0` is returned.

---

### Step 10 — Generate Postman Collection

After the smoke tests pass, run the following Python script to auto-generate a Postman Collection v2.1 JSON file.

**Create `scripts/gen_postman_<entity_plural>.py`:**

```python
#!/usr/bin/env python3
"""
Generates a Postman Collection v2.1 for the <Entity> resource.
Usage: BASE_URL=http://localhost:3000 python3 scripts/gen_postman_<entity_plural>.py
Output: postman/<entity_plural>_collection.json
"""

import os
import json
from datetime import datetime

BASE_URL = os.environ.get("BASE_URL", "http://localhost:3000")
ENTITY = "<entity>"  # singular, snake_case
ENTITY_PLURAL = "<entity_plural>"  # plural, snake_case

# ── Inline example data (edit to match your actual fields) ──────────────────
CREATE_BODY_SUCCESS = {
    "title": "Example title",
    "done": False,
}

CREATE_BODY_MISSING_FIELD = {
    "done": False,  # deliberately omit `title` to trigger 400
}

UPDATE_BODY = {
    "title": "Updated title",
    "done": True,
}

# ── Response examples (copy from actual smoke test output) ──────────────────
EXAMPLE_SINGLE = {
    "id": 1,
    "title": "Example title",
    "done": False,
    "deleted_at": None,
}

EXAMPLE_LIST = {
    "results": [EXAMPLE_SINGLE],
    "page": 1,
    "page_size": 10,
    "total": 1,
}

EXAMPLE_404 = {"error": f"{ENTITY} with id 999999 not found"}
EXAMPLE_400 = {"error": "title must not be empty"}
EXAMPLE_409 = {"error": f"{ENTITY} with id 1 is already deleted"}

# ── Helpers ─────────────────────────────────────────────────────────────────
def make_request(method, path, body=None):
    req = {
        "method": method,
        "header": [
            {"key": "Content-Type", "value": "application/json"},
            {"key": "Authorization", "value": "Bearer {{token}}"}
        ],
        "url": {
            "raw": f"{{{{base_url}}}}{path}",
            "host": ["{{base_url}}"],
            "path": path.lstrip("/").split("/")
        }
    }
    if body:
        req["body"] = {"mode": "raw", "raw": json.dumps(body, indent=2)}
    return req

def item(name, request, responses=None):
    return {"name": name, "request": request, "response": responses or []}

def example_response(name, status, code, body):
    return {
        "name": name,
        "originalRequest": {},
        "status": status,
        "code": code,
        "_postman_previewlanguage": "json",
        "header": [{"key": "Content-Type", "value": "application/json"}],
        "body": json.dumps(body, indent=2)
    }

# ── Build collection ─────────────────────────────────────────────────────────
collection = {
    "info": {
        "name": f"{ENTITY_PLURAL} API",
        "description": f"Auto-generated Postman collection for the {ENTITY_PLURAL} resource.\nGenerated: {datetime.utcnow().isoformat()}Z",
        "schema": "[https://schema.getpostman.com/json/collection/v2.1.0/collection.json](https://schema.getpostman.com/json/collection/v2.1.0/collection.json)"
    },
    "variable": [
        {"key": "base_url", "value": BASE_URL, "type": "string"},
        {"key": "token", "value": "", "type": "string", "description": "Bearer token for Authorization header"}
    ],
    "item": [
        item(f"List {ENTITY_PLURAL}", make_request("GET", f"/{ENTITY_PLURAL}"), [
            example_response("200 OK — default list", "OK", 200, EXAMPLE_LIST),
            example_response("200 OK — with search", "OK", 200, EXAMPLE_LIST),
            example_response("200 OK — include deleted", "OK", 200, {
                **EXAMPLE_LIST,
                "results": [{**EXAMPLE_SINGLE, "deleted_at": "2024-01-15T10:30:00Z"}]
            }),
        ]),
        item(f"Create {ENTITY}", make_request("POST", f"/{ENTITY_PLURAL}", CREATE_BODY_SUCCESS), [
            example_response("201 Created", "Created", 201, EXAMPLE_SINGLE),
            example_response("400 Bad Request — missing field", "Bad Request", 400, EXAMPLE_400),
        ]),
        item(f"Get {ENTITY} by ID", make_request("GET", f"/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}"), [
            example_response("200 OK", "OK", 200, EXAMPLE_SINGLE),
            example_response("404 Not Found", "Not Found", 404, EXAMPLE_404),
        ]),
        item(f"Update {ENTITY}", make_request("PUT", f"/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}", UPDATE_BODY), [
            example_response("200 OK", "OK", 200, {**EXAMPLE_SINGLE, **UPDATE_BODY}),
            example_response("404 Not Found", "Not Found", 404, EXAMPLE_404),
        ]),
        item(f"Delete {ENTITY} (soft)", make_request("DELETE", f"/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}"), [
            example_response("204 No Content", "No Content", 204, None),
            example_response("404 Not Found", "Not Found", 404, EXAMPLE_404),
            example_response("409 Conflict — already deleted", "Conflict", 409, EXAMPLE_409),
        ]),
        item(f"Restore {ENTITY}", make_request("POST", f"/{ENTITY_PLURAL}/{{{{{ENTITY}_id}}}}/restore"), [
            example_response("200 OK — restored", "OK", 200, EXAMPLE_SINGLE),
            example_response("404 Not Found", "Not Found", 404, EXAMPLE_404),
        ]),
    ]
}

# ── Write output ─────────────────────────────────────────────────────────────
if __name__ == "__main__":
    out_dir = os.path.join(os.path.dirname(__file__), "..", "postman")
    os.makedirs(out_dir, exist_ok=True)
    out_file = os.path.join(out_dir, f"{ENTITY_PLURAL}_collection.json")

    with open(out_file, "w") as f:
        json.dump(collection, f, indent=2)

    print(f"✔ Postman collection written to {out_file}")
    print("  Import into Postman, then set the 'base_url' and 'token' variables.")
```

Run it with:

```bash
BASE_URL=http://localhost:3000 python3 scripts/gen_postman_<entity_plural>.py
```

The output file at `postman/<entity_plural>_collection.json` can be imported directly into Postman or Insomnia.

**Environment variables baked into the collection:**

| Variable      | Default                 | Description                               |
| ------------- | ----------------------- | ----------------------------------------- |
| `base_url`    | `http://localhost:3000` | Change per environment (dev/staging/prod) |
| `token`       | _(empty)_               | Paste your Bearer token here              |
| `<entity>_id` | _(empty)_               | Set after a successful Create call        |

**Tip:** In Postman, add a "Tests" script to the Create request to auto-capture the id:

```javascript
const json = pm.response.json();
pm.collectionVariables.set("<entity>_id", json.id);
```

---

### Constraints (must follow at all times)

- Never inject a `DatabaseConnection` directly into a handler or service. Always go through a repository.
- Never return a SeaORM entity model outside of the infrastructure layer. Always map to a domain model first.
- Never add `use` imports from `infrastructure` inside `domain`. Dependency arrow is one-way: infrastructure implements domain traits, domain never imports infrastructure.
- Never use `.unwrap()` or `.expect()` in library code. Only `.expect()` is permitted in `main.rs` during startup.
- Never add a new `AppError` variant with a bare `String` payload, except for `BadRequest(String)` which already exists for JSON deserialization errors. Always attach typed, meaningful data for new error variants.
- Never perform a hard `DELETE` — always set `deleted_at`. The only exception is a dedicated admin purge endpoint, which is out of scope here.
- When adding a `cargo add`, run it from the correct directory (`migration/` or project root) depending on which crate needs the dependency.
- Always use `JsonExtractor<T>` instead of `Json<T>` for request bodies in handlers to ensure proper JSON error responses on deserialization failure.

---

### Definition of Done

The task is complete when all of the following are satisfied:

- [ ] `cargo build` passes with no errors or warnings
- [ ] Migration ran successfully and the table exists in PostgreSQL with a `deleted_at` column
- [ ] All six endpoints respond correctly via `curl` or a REST client (including `/restore`)
- [ ] The `GET /<entities>` endpoint returns `{ results, page, page_size, total }` and correctly filters via `?search=`, paginates via `?page=&page_size=`, and supports `?include_deleted=true`
- [ ] `scripts/smoke_test_<entity_plural>.sh` exits `0` with all 14 scenarios green
- [ ] `postman/<entity_plural>_collection.json` exists, imports into Postman cleanly, and all six requests have correct success and error response examples

---

_To use this, fill in `<ENTITY_NAME>` and the field list at the top, then hand it to SWE-1.5. Everything else is self-contained._

```

```
