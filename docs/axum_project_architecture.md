# Project Architecture: Rust + Axum Layered Architecture

This document outlines the architectural patterns used in this repository. It is intended to onboard new developers and provide structural context for AI coding assistants. Binding architectural decisions are recorded in the [architecture decision records](adr/README.md).

## 🏛 Core Philosophy

This application follows a strict **Layered Architecture** (often referred to as N-Tier or Clean Architecture). The primary goal is the **Separation of Concerns**. By isolating responsibilities, we ensure the application remains highly testable, easily refactorable, and agnostic to external infrastructure changes.

### The Golden Rules

1. **Downward Dependency Only:** A layer can only communicate with the layer immediately below it. The `api` layer cannot directly query the database.
2. **Domain Isolation:** The `domain` layer is pure Rust. It knows nothing about Axum, HTTP, or databases.
3. **Dependency Inversion:** The `services` layer depends on _traits_ (interfaces) defined in the `domain` layer, not on concrete implementations from the `infrastructure` layer.

---

## 📂 Directory Structure

```text
src/
├── main.rs                 # Process startup; calls application composition
├── lib.rs                  # Library module root and `build_app` re-export
├── app.rs                  # Dependency injection and router composition
├── config.rs               # Environment configuration
├── error.rs                # Centralized application errors (typed variants per layer)
├── api/                    # 1. Presentation Layer (HTTP / Axum)
│   ├── router.rs           # Route definitions and auth/RBAC layering
│   ├── middleware/         # Authentication, RBAC, and rate limiting
│   ├── handlers/           # Route controllers (e.g., user_handler.rs)
│   └── dto/                # Data Transfer Objects (HTTP boundary shapes)
├── services/               # 2. Business Logic Layer
│   └── user_service.rs     # Core business rules and orchestrations
├── domain/                 # 3. Core Domain Layer (Pure Rust)
│   ├── models/             # Core entities (e.g., User struct)
│   └── repositories/       # Traits defining data contracts
└── infrastructure/         # 4. Data Access Layer
    └── database/           # SeaORM entities and concrete repository implementations
```

---

## 🗺 Layer Hierarchy

The four layers are strictly nested — each layer may only depend on the one directly inside it. The `domain` layer sits at the center and has zero external dependencies.

```
┌─────────────────────────────────────────────────────────┐
│  1. API Layer  (src/api/)                               │
│  HTTP, routing, DTOs, Axum handlers                     │
│                                                         │
│  ┌───────────────────────────────────────────────────┐  │
│  │  2. Service Layer  (src/services/)                │  │
│  │  Business logic, orchestration                    │  │
│  │                                                   │  │
│  │  ┌─────────────────────────────────────────────┐  │  │
│  │  │  3. Domain Layer  (src/domain/)             │  │  │
│  │  │  Models + repository traits (pure Rust)     │  │  │
│  │  │                                             │  │  │
│  │  │  ┌───────────────────────────────────────┐  │  │  │
│  │  │  │  4. Infrastructure Layer              │  │  │  │
│  │  │  │  (src/infrastructure/)                │  │  │  │
│  │  │  │  Implements domain traits             │  │  │  │
│  │  │  │  (Postgres, Redis, external APIs)     │  │  │  │
│  │  │  └───────────────────────────────────────┘  │  │  │
│  │  └─────────────────────────────────────────────┘  │  │
│  └───────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────┘

  HTTP request ──▶ API ──▶ Service ──▶ Domain trait
                                           ▲
                                           │ implements
                                    Infrastructure
```

**Dependency direction:** Arrows flow inward only. The `api` layer calls `services`; `services` call `domain` traits; `infrastructure` implements those traits. No layer may skip a level or reach outward.

**Dependency inversion at the domain boundary:** `services` depend on the _trait_ defined in `domain`, not on the concrete `infrastructure` implementation. This is what allows you to swap Postgres for any other store without touching service code.

---

## 🧱 Layer Breakdown

### 1. API Layer (`src/api/`)

**Responsibility:** Handling external HTTP communication.

- Defines Axum routers and middleware.
- Extracts data from HTTP requests (JSON payloads, path parameters, headers).
- Validates incoming data shapes using Data Transfer Objects (`dto/`).
- Passes sanitized data to the Service layer.
- Formats Service layer responses (or errors) back into standard HTTP responses.
- _Constraint:_ Must contain NO business logic or database queries.

#### DTOs and Layer Boundaries

DTOs live in `api/dto/` and represent the **HTTP boundary shape** of data. For this application, which has a single HTTP entry point, passing DTOs directly into the service layer is acceptable — there is no background job, CLI, or queue consumer that would bypass HTTP and call services directly.

The rule of thumb: **keep DTOs in `api/dto/` and pass them into services as-is, until you have a concrete reason not to.** That reason is typically a second entry point (e.g., a background job or bulk import) that needs to call the same service without going through HTTP. When that moment arrives, introduce a service-level input type (sometimes called a Command or Input struct) in `services/` and map from the DTO at the handler level.

**Do not pre-emptively split DTOs and service inputs** — it adds a mapping step that buys nothing at this scale.

### 2. Service Layer (`src/services/`)

**Responsibility:** The "Brain" of the application.

- Enforces business rules and logic (e.g., "A user must be 18 to register," "Check if email is already taken").
- Orchestrates data by calling the appropriate repository methods.
- _Constraint:_ Operates independently of HTTP context or specific database technologies.

### 3. Domain Layer (`src/domain/`)

**Responsibility:** The fundamental building blocks.

- **Models:** Pure Rust structs representing core concepts (e.g., `User`, `Transaction`).
- **Repositories:** Rust `traits` that define the contract for data access (e.g., `UserRepository` trait with a `find_by_id` method).
- _Constraint:_ The most isolated layer. Has zero external dependencies.

### 4. Infrastructure Layer (`src/infrastructure/`)

**Responsibility:** Interacting with the outside world.

- Contains the actual SQL queries, ORM calls, or third-party API integrations.
- Implements the traits defined in the `domain` layer.
- _Example:_ A `SeaUserRepository` struct that implements the `UserRepository` trait.

---

## ⚠️ Error Handling (`src/error.rs`)

A single `error.rs` file is used for centralized error handling. This is intentional and appropriate at this scale — the goal is **not** to keep errors in one file for simplicity's sake, but to keep them **structured with typed variants** so they remain meaningful and maintainable.

### The Rule: Typed Variants, Not a Catch-All

```rust
// ✅ CORRECT — typed, domain-language errors
pub enum AppError {
    // Domain / business rule violations
    UserNotFound(uuid::Uuid),
    TournamentNotFound(uuid::Uuid),
    PlayerPairAlreadyExists,
    TransactionAmountZero,

    // Infrastructure failures use a deliberately opaque external representation.
    // Detailed SeaORM diagnostics may be logged/redacted internally, but are not
    // carried into the client response.
    Database,
}

// ❌ WRONG — vague, stringly-typed catch-all
pub enum AppError {
    DatabaseError(String),
    BadRequest(String),
    InternalError(String),
    SomethingWentWrong,
}
```

### HTTP Mapping via `IntoResponse`

The translation from domain errors to HTTP status codes belongs in a single `IntoResponse` implementation — not scattered across handlers.

```rust
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::UserNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TournamentNotFound(_) => StatusCode::NOT_FOUND,
            AppError::PlayerPairAlreadyExists => StatusCode::CONFLICT,
            AppError::TransactionAmountZero => StatusCode::BAD_REQUEST,
            AppError::Database => StatusCode::INTERNAL_SERVER_ERROR,
        }
        .into_response()
    }
}
```

### When to Split `error.rs`

Split into per-layer error files only when the single file becomes genuinely hard to navigate (roughly 200+ lines, 8+ distinct domains). At that point, introduce layered errors that map into each other:

```text
src/
├── error.rs              # Top-level AppError wrapping sub-errors
├── domain/error.rs       # DomainError variants
└── infrastructure/error.rs  # InfraError variants
```

Until that threshold is reached, keep errors in one file with typed variants.

---

## 🔄 Data Flow Example: Creating a User

When a `POST /users` request is received, the data follows this precise path:

1. **API (`api/handlers/user_handler.rs`):**
   - Receives a JSON payload mapped to a `CreateUserDto`.
   - Calls `app_state.user_service.create_user(dto)`.
2. **Service (`services/user_service.rs`):**
   - Checks business rules (e.g., hashes the password, ensures the email is valid).
   - Calls the repository trait method: `self.repository.create(new_user)`.
3. **Infrastructure (`infrastructure/database/sea_user_repository.rs`):**
   - Executes the corresponding SeaORM insert operation against the database.
   - Returns a `User` domain model back up the chain.
4. **API (`api/handlers/user_handler.rs`):**
   - Maps the returned `User` model to a `UserDto`.
   - Returns HTTP 200 with the `UserDto` in the standard success-envelope `data` field, following [ADR-0005](adr/0005-preserve-http-200-success-compatibility.md).

---

## 🤖 Instructions for AI Assistants

When generating code or refactoring this repository, you **must** adhere to the following rules:

- **Do not bypass layers:** Never inject a database pool directly into an Axum handler. Always route through a Service.
- **Use DTOs for borders:** Do not leak database models directly to the HTTP response. Always map Domain Models to DTOs in the API layer.
- **Do not pre-split DTOs:** Do not create separate service-level input types (Commands/Inputs) unless a second non-HTTP entry point exists that needs to call the same service. Premature splitting adds boilerplate with no payoff.
- **Use typed error variants:** When adding new errors to `error.rs`, always use descriptive typed variants with relevant data attached. Never add vague string-based variants like `InternalError(String)`.
- **Respect Traits:** When creating new data access functions, define the signature in a `domain/repositories/` trait first, then implement it in `infrastructure/`.
- **State Management:** Services and repositories are initialized in the application composition layer (currently `src/app.rs`, with process startup in `src/main.rs`) and passed to Axum handlers via `axum::extract::State`. Use `Arc` to share state safely across threads.
- **Async traits:** Repository traits are async. Use the `async_trait` crate or RPITIT (`-> impl Future`) — do not define async methods on traits without one of these approaches, as the compiler will reject it.
