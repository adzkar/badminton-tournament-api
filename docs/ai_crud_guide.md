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
2. Open the generated file in `migration/src/`. Implement the `up` method using SeaORM's `Table::create()` builder with the fields listed above. Implement the `down` method using `Table::drop()`.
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
  async fn delete(&self, id: i32) -> Result<(), AppError>;
  ```
- Define `<Entity>ListParams` as a plain struct in the same file:
  ```rust
  pub struct <Entity>ListParams {
      pub page: u64,        // 1-based
      pub page_size: u64,   // default 10, max 100
      pub search: Option<String>,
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
```

Add the corresponding HTTP mappings inside the existing `IntoResponse` implementation:

- `NotFound` → `404`
- `EmptyRequiredField` → `400`

Do not create a new error file. Append to the existing `AppError` enum and its `IntoResponse` impl.

---

### Step 5 — Infrastructure Layer

Create `src/infrastructure/database/<entity>_repo_impl.rs`.

- Define a struct `Postgres<Entity>Repository { pub db: DatabaseConnection }`.
- Implement the domain repository trait on it.
- Map SeaORM entity models to domain models using a private `to_domain()` function — never return raw SeaORM models up the stack.
- For `list()`: apply ILIKE filtering on the `title` / `name` field (whichever is the human-readable label for this entity) when `search` is `Some`. Apply `.offset()` and `.limit()` for pagination. Offset is calculated as `(page - 1) * page_size`.
- For `count()`: apply the same ILIKE filter so the total count matches the filtered result set.
- For any mutating method: validate that required string fields are not blank before hitting the database; return the appropriate typed `AppError` variant if they are.

Register the new module in `src/infrastructure/database/mod.rs`.

---

### Step 6 — Service Layer

Create `src/services/<entity>_service.rs`.

- The service holds `repo: Arc<dyn <Entity>Repository>`.
- Provide a `new(repo: Arc<dyn <Entity>Repository>) -> Self` constructor.
- For the `list` method, enforce the `page_size` cap of **100** here — clamp any incoming value silently. Set the default to **10** if `page_size` is 0.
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
}

// Response — single item
pub struct <Entity>ResponseDto { /* all fields */ }

// Response — paginated list
pub struct Paginated<Entity>ResponseDto {
    pub results: Vec<<Entity>ResponseDto>,
    pub page: u64,
    pub page_size: u64,
}
```

- Derive `Deserialize` on inputs and query params, `Serialize` on responses.
- Implement `From<<Entity>> for <Entity>ResponseDto`.
- Do **not** create a separate service-level input type — pass DTOs directly into the service.

**7b. Handler** — create `src/api/handlers/<entity>_handler.rs` with these five functions:

| Function          | Method | Path              |
| ----------------- | ------ | ----------------- |
| `list_<entities>` | GET    | `/<entities>`     |
| `get_<entity>`    | GET    | `/<entities>/:id` |
| `create_<entity>` | POST   | `/<entities>`     |
| `update_<entity>` | PUT    | `/<entities>/:id` |
| `delete_<entity>` | DELETE | `/<entities>/:id` |

- `list_<entities>` extracts `Query<<Entity>QueryParams>`, builds a `<Entity>ListParams` (applying defaults: page defaults to 1, page_size defaults to 10), calls both `service.list()` and `service.count()` concurrently with `tokio::join!`, and returns `Paginated<Entity>ResponseDto`.
- `create_<entity>` returns `StatusCode::CREATED` on success.
- `delete_<entity>` returns `StatusCode::NO_CONTENT` on success.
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

### Constraints (must follow at all times)

- Never inject a `DatabaseConnection` directly into a handler or service. Always go through a repository.
- Never return a SeaORM entity model outside of the infrastructure layer. Always map to a domain model first.
- Never add `use` imports from `infrastructure` inside `domain`. Dependency arrow is one-way: infrastructure implements domain traits, domain never imports infrastructure.
- Never use `.unwrap()` or `.expect()` in library code. Only `.expect()` is permitted in `main.rs` during startup.
- Never add a new `AppError` variant with a bare `String` payload. Always attach typed, meaningful data.
- When adding a `cargo add`, run it from the correct directory (`migration/` or project root) depending on which crate needs the dependency.

---

### Definition of Done

The task is complete when:

- [ ] `cargo build` passes with no errors or warnings
- [ ] Migration ran successfully and the table exists in PostgreSQL
- [ ] All five endpoints respond correctly via `curl` or a REST client
- [ ] The `GET /<entities>` endpoint returns `{ results, page, page_size }` and correctly filters via `?search=` and paginates via `?page=&page_size=`

---

To use this, just fill in `<ENTITY_NAME>` and the field list at the top, then hand it to SWE-1.5. Everything else is self-contained.
