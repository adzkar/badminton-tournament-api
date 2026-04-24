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
  --with-serde both
```

Register the new entity module in `src/infrastructure/database/entities/mod.rs` if it is not already present.

---

### Step 3 — Domain Layer

**3a. Domain model** — create `src/domain/models/<entity>.rs`:

- A plain Rust struct with derived `Debug` and `Clone`.
- Include `pub deleted_at: Option<chrono::DateTime<chrono::Utc>>` in the struct.
- No imports from Axum, SeaORM, or any infrastructure crate.

**3b. Repository trait** — create `src/domain/repositories/<entity>_repository.rs`:

- Use `#[async_trait::async_trait]`.
- Declare exactly these methods:
  ```rust
  async fn list(&self, params: <Entity>ListParams) -> Result<Vec<<Entity>>, AppError>;
  async fn count(&self, search: Option<&str>) -> Result<u64, AppError>;
  async fn find_by_id(&self, id: i32) -> Result<<Entity>, AppError>;
  async fn create(&self, ...) -> Result<<Entity>, AppError>;
  async fn update(&self, id: i32, ...) -> Result<<Entity>, AppError>;
  async fn delete(&self, id: i32) -> Result<(), AppError>;      // soft delete
  async fn restore(&self, id: i32) -> Result<<Entity>, AppError>; // undo soft delete
  ```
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

Do not create a new error file. Append to the existing `AppError` enum and its `IntoResponse` impl.

---

### Step 5 — Infrastructure Layer

Create `src/infrastructure/database/<entity>_repo_impl.rs`.

- Define a struct `Postgres<Entity>Repository { pub db: DatabaseConnection }`.
- Implement the domain repository trait on it.
- Map SeaORM entity models to domain models using a private `to_domain()` function — never return raw SeaORM models up the stack.
- **Soft delete rules (apply consistently across all methods):**
  - `list()`: by default filter `.filter(<entity>::Column::DeletedAt.is_null())`. When `include_deleted` is `true`, skip that filter.
  - `count()`: apply the same `DeletedAt` filter to keep the total consistent with `list()`.
  - `find_by_id()`: filter by `DeletedAt.is_null()` unless you have an explicit reason to include deleted records (e.g., inside `restore()`).
  - `delete()`: do **not** issue a SQL `DELETE`. Instead issue an `UPDATE` that sets `deleted_at = NOW()`. Before updating, check that `deleted_at` is currently `NULL`; if not, return `AppError::<Entity>AlreadyDeleted(id)`.
  - `restore()`: issue an `UPDATE` that sets `deleted_at = NULL`. Before updating, check that `deleted_at` is currently `Some`; if it is `NULL` already, return `AppError::<Entity>NotFound(id)`.
  - `update()`: refuse to update a soft-deleted record — return `AppError::<Entity>NotFound(id)` if `deleted_at` is `Some`.
- For `list()`: apply ILIKE filtering on the `title` / `name` field when `search` is `Some`. Apply `.offset()` and `.limit()` for pagination. Offset is calculated as `(page - 1) * page_size`.
- For any mutating method: validate that required string fields are not blank before hitting the database; return the appropriate typed `AppError` variant if they are.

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

// Response — single item
pub struct <Entity>ResponseDto {
    /* all fields */
    pub deleted_at: Option<String>,      // ISO 8601, None when active
}

// Response — paginated list
pub struct Paginated<Entity>ResponseDto {
    pub results: Vec<<Entity>ResponseDto>,
    pub page: u64,
    pub page_size: u64,
    pub total: u64,
}
```

- Derive `Deserialize` on inputs and query params, `Serialize` on responses.
- Implement `From<<Entity>> for <Entity>ResponseDto`.
- Do **not** create a separate service-level input type — pass DTOs directly into the service.

**7b. Handler** — create `src/api/handlers/<entity>_handler.rs` with these six functions:

| Function           | Method | Path                      |
| ------------------ | ------ | ------------------------- |
| `list_<entities>`  | GET    | `/<entities>`             |
| `get_<entity>`     | GET    | `/<entities>/:id`         |
| `create_<entity>`  | POST   | `/<entities>`             |
| `update_<entity>`  | PUT    | `/<entities>/:id`         |
| `delete_<entity>`  | DELETE | `/<entities>/:id`         |
| `restore_<entity>` | POST   | `/<entities>/:id/restore` |

- `list_<entities>` extracts `Query<<Entity>QueryParams>`, builds a `<Entity>ListParams` (applying defaults: page defaults to 1, page_size defaults to 10, include_deleted defaults to false), calls both `service.list()` and `service.count()` concurrently with `tokio::join!`, and returns `Paginated<Entity>ResponseDto`.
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

After the smoke tests pass, run the following Node.js script to auto-generate a Postman Collection v2.1 JSON file.

**Create `scripts/gen_postman_<entity_plural>.js`:**

```javascript
#!/usr/bin/env node
/**
 * Generates a Postman Collection v2.1 for the <Entity> resource.
 * Usage: BASE_URL=http://localhost:3000 node scripts/gen_postman_<entity_plural>.js
 * Output: postman/<entity_plural>_collection.json
 */

const fs = require("fs");
const path = require("path");

const BASE_URL = process.env.BASE_URL || "http://localhost:3000";
const ENTITY = "<entity>"; // singular, snake_case
const ENTITY_PLURAL = "<entity_plural>"; // plural, snake_case

// ── Inline example data (edit to match your actual fields) ──────────────────
const CREATE_BODY_SUCCESS = {
  title: "Example title",
  done: false,
};

const CREATE_BODY_MISSING_FIELD = {
  // deliberately omit `title` to trigger 400
  done: false,
};

const UPDATE_BODY = {
  title: "Updated title",
  done: true,
};

// ── Response examples (copy from actual smoke test output) ──────────────────
const EXAMPLE_SINGLE = {
  id: 1,
  title: "Example title",
  done: false,
  deleted_at: null,
};

const EXAMPLE_LIST = {
  results: [EXAMPLE_SINGLE],
  page: 1,
  page_size: 10,
  total: 1,
};

const EXAMPLE_404 = { error: `${ENTITY} with id 999999 not found` };
const EXAMPLE_400 = { error: "title must not be empty" };
const EXAMPLE_409 = { error: `${ENTITY} with id 1 is already deleted` };

// ── Helpers ─────────────────────────────────────────────────────────────────
function makeRequest(method, path, body = null) {
  const req = {
    method,
    header: [
      { key: "Content-Type", value: "application/json" },
      { key: "Authorization", value: "Bearer {{token}}" },
    ],
    url: {
      raw: `{{base_url}}${path}`,
      host: ["{{base_url}}"],
      path: path.replace(/^\//, "").split("/"),
    },
  };
  if (body) req.body = { mode: "raw", raw: JSON.stringify(body, null, 2) };
  return req;
}

function item(name, request, responses = []) {
  return { name, request, response: responses };
}

function exampleResponse(name, status, code, body) {
  return {
    name,
    originalRequest: {},
    status,
    code,
    _postman_previewlanguage: "json",
    header: [{ key: "Content-Type", value: "application/json" }],
    body: JSON.stringify(body, null, 2),
  };
}

// ── Build collection ─────────────────────────────────────────────────────────
const collection = {
  info: {
    name: `${ENTITY_PLURAL} API`,
    description: `Auto-generated Postman collection for the ${ENTITY_PLURAL} resource.\nGenerated: ${new Date().toISOString()}`,
    schema:
      "https://schema.getpostman.com/json/collection/v2.1.0/collection.json",
  },
  variable: [
    { key: "base_url", value: BASE_URL, type: "string" },
    {
      key: "token",
      value: "",
      type: "string",
      description: "Bearer token for Authorization header",
    },
  ],
  item: [
    // ── List ──────────────────────────────────────────────────────────────
    item(`List ${ENTITY_PLURAL}`, makeRequest("GET", `/${ENTITY_PLURAL}`), [
      exampleResponse("200 OK — default list", "OK", 200, EXAMPLE_LIST),
      exampleResponse("200 OK — with search", "OK", 200, { ...EXAMPLE_LIST }),
      exampleResponse("200 OK — include deleted", "OK", 200, {
        ...EXAMPLE_LIST,
        results: [{ ...EXAMPLE_SINGLE, deleted_at: "2024-01-15T10:30:00Z" }],
      }),
    ]),

    // ── Create ────────────────────────────────────────────────────────────
    item(
      `Create ${ENTITY}`,
      makeRequest("POST", `/${ENTITY_PLURAL}`, CREATE_BODY_SUCCESS),
      [
        exampleResponse("201 Created", "Created", 201, EXAMPLE_SINGLE),
        exampleResponse(
          "400 Bad Request — missing field",
          "Bad Request",
          400,
          EXAMPLE_400,
        ),
      ],
    ),

    // ── Get by ID ─────────────────────────────────────────────────────────
    item(
      `Get ${ENTITY} by ID`,
      makeRequest("GET", `/${ENTITY_PLURAL}/{{${ENTITY}_id}}`),
      [
        exampleResponse("200 OK", "OK", 200, EXAMPLE_SINGLE),
        exampleResponse("404 Not Found", "Not Found", 404, EXAMPLE_404),
      ],
    ),

    // ── Update ────────────────────────────────────────────────────────────
    item(
      `Update ${ENTITY}`,
      makeRequest("PUT", `/${ENTITY_PLURAL}/{{${ENTITY}_id}}`, UPDATE_BODY),
      [
        exampleResponse("200 OK", "OK", 200, {
          ...EXAMPLE_SINGLE,
          ...UPDATE_BODY,
        }),
        exampleResponse("404 Not Found", "Not Found", 404, EXAMPLE_404),
      ],
    ),

    // ── Soft Delete ───────────────────────────────────────────────────────
    item(
      `Delete ${ENTITY} (soft)`,
      makeRequest("DELETE", `/${ENTITY_PLURAL}/{{${ENTITY}_id}}`),
      [
        exampleResponse("204 No Content", "No Content", 204, null),
        exampleResponse("404 Not Found", "Not Found", 404, EXAMPLE_404),
        exampleResponse(
          "409 Conflict — already deleted",
          "Conflict",
          409,
          EXAMPLE_409,
        ),
      ],
    ),

    // ── Restore ───────────────────────────────────────────────────────────
    item(
      `Restore ${ENTITY}`,
      makeRequest("POST", `/${ENTITY_PLURAL}/{{${ENTITY}_id}}/restore`),
      [
        exampleResponse("200 OK — restored", "OK", 200, EXAMPLE_SINGLE),
        exampleResponse("404 Not Found", "Not Found", 404, EXAMPLE_404),
      ],
    ),
  ],
};

// ── Write output ─────────────────────────────────────────────────────────────
const outDir = path.join(__dirname, "..", "postman");
const outFile = path.join(outDir, `${ENTITY_PLURAL}_collection.json`);
fs.mkdirSync(outDir, { recursive: true });
fs.writeFileSync(outFile, JSON.stringify(collection, null, 2));
console.log(`✔ Postman collection written to ${outFile}`);
console.log(
  `  Import into Postman, then set the 'base_url' and 'token' variables.`,
);
```

Run it with:

```bash
BASE_URL=http://localhost:3000 node scripts/gen_postman_<entity_plural>.js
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
- Never add a new `AppError` variant with a bare `String` payload. Always attach typed, meaningful data.
- Never perform a hard `DELETE` — always set `deleted_at`. The only exception is a dedicated admin purge endpoint, which is out of scope here.
- When adding a `cargo add`, run it from the correct directory (`migration/` or project root) depending on which crate needs the dependency.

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
