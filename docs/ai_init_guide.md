# AI Project Initialization Guide

## Rust + Axum + SeaORM + JWT Auth — Tournament Management System

> **Purpose:** This document is a step-by-step instruction set for an AI coding assistant (e.g. SWE-1.5). Follow every step in order. Do not skip phases. Do not pre-emptively add code that is not instructed. Adhere strictly to the layered architecture rules defined in `axum_project_architecture.md` and the schema rules in `database_schema.md`.

---

## Architecture Rules (Non-Negotiable)

Before generating any code, internalize these constraints:

1. **Downward dependency only.** `api` → `services` → `domain traits` ← `infrastructure`. No layer skips another.
2. **Domain is pure Rust.** No Axum, no SeaORM, no HTTP types in `src/domain/`.
3. **Services depend on traits, not implementations.** Never import a concrete repository struct inside a service.
4. **DTOs stay in `api/dto/`.** Pass them directly into services — do not create duplicate service-level input types unless a second non-HTTP entry point exists.
5. **Typed error variants only.** Never add `SomethingFailed(String)` to `AppError`. Every variant carries meaningful typed data.
6. **UUIDs are app-generated.** Never use `gen_random_uuid()` as a DB default. Always generate in the service layer using the `uuid` crate.
7. **All soft-deletable queries must filter `WHERE deleted_at IS NULL`** unless explicitly fetching deleted records.
8. **All timestamps are `TIMESTAMPTZ`.** Never use `TIMESTAMP WITHOUT TIME ZONE`.
9. **Money is `INTEGER` in IDR.** Never use `DECIMAL` or `FLOAT`.
10. **State is initialized in the application-composition layer (`src/app.rs`)** and passed to handlers via `axum::extract::State` wrapped in `Arc`; `src/main.rs` is process startup only.

---

## Phase 0 — Docker Compose

### Step 0.1 — Create `docker-compose.yml`

Create `docker-compose.yml` at the project root with the following spec:

- **Service name:** `db`
- **Image:** `postgres:16`
- **Container name:** `tournament_db`
- **Restart policy:** `unless-stopped`
- **Environment variables:**
  - `POSTGRES_USER=tournament_user`
  - `POSTGRES_PASSWORD=tournament_pass`
  - `POSTGRES_DB=tournament_db`
- **Port mapping:** `5432:5432`
- **Named volume:** `pg_data` mounted to `/var/lib/postgresql/data`

```yaml
version: "3.9"

services:
  db:
    image: postgres:16
    container_name: tournament_db
    restart: unless-stopped
    environment:
      POSTGRES_USER: tournament_user
      POSTGRES_PASSWORD: tournament_pass
      POSTGRES_DB: tournament_db
    ports:
      - "5432:5432"
    volumes:
      - pg_data:/var/lib/postgresql/data

volumes:
  pg_data:
```

### Step 0.2 — Create `.env`

Create `.env` at the project root:

```env
POSTGRES_USER=tournament_user
POSTGRES_PASSWORD=tournament_pass
POSTGRES_DB=tournament_db
JWT_SECRET=change_this_to_a_long_random_secret_in_production
```

### Step 0.3 — Start the container

```bash
docker compose up -d
```

Verify it is healthy:

```bash
docker compose ps
```

---

## Phase 1 — Rust Project & Dependencies

### Step 1.1 — Init the project (if not already done)

```bash
cargo new tournament-api
cd tournament-api
```

### Step 1.2 — `Cargo.toml` (root workspace member)

The root `Cargo.toml` is a workspace that includes the `migration` crate. Use the exact versions below — do not upgrade or change features without a specific reason.

```toml
[workspace]
members = [".", "migration"]

[dependencies]
async-trait = "0.1.89"
axum = "0.8.9"
axum-extra = { version = "0.9", features = ["typed-header"] }   # ← add this for JWT Bearer extraction
dotenvy = "0.15.7"
migration = { version = "0.1.0", path = "migration" }
sea-orm = { version = "1.1.20", features = ["sqlx-postgres", "runtime-tokio-rustls", "macros"] }
serde = { version = "1.0.228", features = ["derive"] }
serde_json = "1.0.149"
thiserror = "2.0.18"
tokio = { version = "1.52.1", features = ["full"] }
tower-http = { version = "0.6.8", features = ["cors", "trace"] }
tracing = "0.1.44"
tracing-subscriber = { version = "0.3.23", features = ["env-filter"] }

# Add these — not in the original but required for auth
jsonwebtoken = "9"
bcrypt = "0.15"
uuid = { version = "1", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
```

> **Note:** `axum-extra` with the `typed-header` feature is the only new crate not already in your `Cargo.toml`. Everything else is either already present or a direct auth requirement (`jsonwebtoken`, `bcrypt`, `uuid`, `chrono`). Do not add `tower`, `sea-orm-migration` (standalone), or any other crate — the migration runner is handled via the `migration` workspace member.

### Step 1.3 — `migration/Cargo.toml` (do not modify)

This file is already correct as-is. Shown here for reference only:

```toml
[lib]
name = "migration"
path = "src/lib.rs"

[dependencies]
async-std = { version = "1", features = ["attributes", "tokio1"] }

[dependencies.sea-orm-migration]
version = "1.1.0"
features = ["runtime-tokio-rustls", "sqlx-postgres"]
```

> The migration crate uses `async-std` as its runtime bridge — this is the standard SeaORM migration setup. Do not swap it for `tokio` here.

---

## Phase 2 — Project Directory Structure

### Step 2.1 — Create the directory layout

Create the following empty directories and placeholder `mod.rs` files. Do not put any logic in them yet — only declare the module tree.

```
src/
├── main.rs
├── lib.rs
├── app.rs
├── config.rs
├── error.rs
├── api/
│   ├── mod.rs
│   ├── router.rs
│   ├── middleware/
│   │   ├── mod.rs
│   │   └── auth.rs
│   ├── handlers/
│   │   ├── mod.rs
│   │   └── auth_handler.rs
│   └── dto/
│       ├── mod.rs
│       └── auth_dto.rs
├── services/
│   ├── mod.rs
│   └── auth_service.rs
├── domain/
│   ├── mod.rs
│   ├── models/
│   │   ├── mod.rs
│   │   └── user.rs
│   └── repositories/
│       ├── mod.rs
│       └── user_repository.rs
└── infrastructure/
    ├── mod.rs
    └── database/
        ├── mod.rs
        ├── entities/         ← SeaORM auto-generated, do not manually edit
        │   └── (generated by sea-orm-cli)
        └── sea_user_repository.rs
```

---

## Phase 3 — Database Migration

### Step 3.1 — Install `sea-orm-cli`

```bash
cargo install sea-orm-cli
```

### Step 3.2 — Migration workspace (already initialized)

The `migration/` workspace member is already present in your project. Do **not** run `sea-orm-cli migrate init` — it would overwrite the existing `migration/src/lib.rs`. Skip directly to creating migration files.

### Step 3.3 — Create migration: `roles` table

Create a new migration file:

```bash
sea-orm-cli migrate generate create_roles_table
```

In the generated file, implement `up` and `down` with the following spec:

**`roles` table:**

| Column | Type        | Constraints      |
| ------ | ----------- | ---------------- |
| `id`   | SMALL_INT   | Primary Key      |
| `name` | VARCHAR(50) | NOT NULL, UNIQUE |

After creating the table in `up`, insert the three seed rows in the **same migration** (seeds are permanent and must be co-located with the schema):

```sql
INSERT INTO roles (id, name) VALUES (1, 'superadmin'), (2, 'admin'), (3, 'viewer');
```

The `down` function must `DROP TABLE roles CASCADE`.

> **Rule:** `roles` is a seed-only table. Never generate DELETE queries for it anywhere in the codebase.

### Step 3.4 — Create migration: `users` table

```bash
sea-orm-cli migrate generate create_users_table
```

**`users` table spec:**

| Column          | Type         | Constraints             | Notes                         |
| --------------- | ------------ | ----------------------- | ----------------------------- |
| `id`            | UUID         | Primary Key             | App-generated — no DB default |
| `name`          | VARCHAR(100) | NOT NULL                |                               |
| `email`         | VARCHAR(255) | NOT NULL, UNIQUE        | Login identifier              |
| `password_hash` | VARCHAR(255) | NOT NULL                | bcrypt hash, never plaintext  |
| `created_at`    | TIMESTAMPTZ  | NOT NULL, DEFAULT now() |                               |
| `updated_at`    | TIMESTAMPTZ  | NOT NULL, DEFAULT now() |                               |
| `deleted_at`    | TIMESTAMPTZ  | NULL                    | Soft delete — NULL = active   |

- Use `TIMESTAMPTZ` (timezone-aware). Never use `TIMESTAMP`.
- Do **not** add `gen_random_uuid()` as a default on `id`. The UUID is always provided by the application layer.
- `down` must `DROP TABLE users CASCADE`.

### Step 3.5 — Create migration: `user_roles` junction table

```bash
sea-orm-cli migrate generate create_user_roles_table
```

**`user_roles` table spec:**

| Column    | Type     | Constraints                       |
| --------- | -------- | --------------------------------- |
| `user_id` | UUID     | FK → `users.id` ON DELETE CASCADE |
| `role_id` | SMALLINT | FK → `roles.id`                   |

- Composite primary key: `(user_id, role_id)`.
- This table uses **hard delete only** — no `deleted_at` column.
- `down` must `DROP TABLE user_roles CASCADE`.

### Step 3.6 — Run migrations

```bash
sea-orm-cli migrate up
```

Verify all three migrations applied cleanly:

```bash
sea-orm-cli migrate status
```

### Step 3.7 — Generate SeaORM entities from the database

```bash
sea-orm-cli generate entity \
  -u postgres://tournament_user:tournament_pass@localhost:5432/tournament_db \
  -o src/infrastructure/database/entities \
  --date-time-crate chrono
```

This populates `src/infrastructure/database/entities/` with entity files. **Do not manually edit these files.** If the schema changes, re-run this command.

> **Note:** The `src/infrastructure/database/entities/` directory is tracked in git even though it is generated. Regenerate it deliberately after schema changes and commit the resulting diff so builds and reviews use the same canonical entity definitions.

---

## Phase 4 — Configuration (`src/config.rs`)

### Step 4.1 — Implement `AppConfig`

Create `src/config.rs`. It must read all config from environment variables using `dotenvy`. The database URL is built from individual PostgreSQL environment variables. Panic with a clear message if any required variable is missing.

```rust
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
}

impl AppConfig {
    pub fn from_env() -> Self {
        dotenvy::dotenv().ok();
        let postgres_user = std::env::var("POSTGRES_USER").expect("POSTGRES_USER must be set");
        let postgres_password = std::env::var("POSTGRES_PASSWORD").expect("POSTGRES_PASSWORD must be set");
        let postgres_db = std::env::var("POSTGRES_DB").expect("POSTGRES_DB must be set");
        let database_url = format!(
            "postgres://{}:{}@localhost:5432/{}",
            postgres_user, postgres_password, postgres_db
        );
        Self {
            database_url,
            jwt_secret: std::env::var("JWT_SECRET").expect("JWT_SECRET must be set"),
        }
    }
}
```

---

## Phase 5 — Error Handling (`src/error.rs`)

### Step 5.1 — Define `AppError` with typed variants

Implement `src/error.rs` with the following variants. Every variant must be typed — no `String` catch-all variants.

```rust
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use thiserror::Error;

use crate::api::dto::response_dto::ErrorResponse;

#[derive(Debug, Error)]
pub enum AppError {
    // Auth domain errors
    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("Token creation failed")]
    TokenCreation,

    #[error("Unauthorized")]
    Unauthorized,

    #[error("Forbidden")]
    Forbidden,

    // User domain errors
    #[error("User not found: {0}")]
    UserNotFound(uuid::Uuid),

    #[error("Email already taken: {0}")]
    EmailAlreadyTaken(String),

    #[error("User already deleted: {0}")]
    UserAlreadyDeleted(uuid::Uuid),

    // Tournament domain errors
    #[error("Tournament not found: {0}")]
    TournamentNotFound(uuid::Uuid),

    #[error("Tournament empty required field: {0}")]
    TournamentEmptyRequiredField(&'static str),

    #[error("Tournament already deleted: {0}")]
    TournamentAlreadyDeleted(uuid::Uuid),

    // Infrastructure errors
    #[error("Database error: {0}")]
    Database(String),

    #[error("Password hashing error")]
    PasswordHash,

    #[error("Invalid request: {0}")]
    BadRequest(String),
}

impl AppError {
    /// Converts sea_orm::DbErr to AppError with human-friendly messages
    pub fn from_db_err(err: sea_orm::DbErr) -> Self {
        let err_msg = err.to_string();

        // Parse database constraint violations and return friendly messages
        if err_msg.contains("duplicate key value violates unique constraint") {
            if err_msg.contains("users_email_key") {
                return AppError::EmailAlreadyTaken("email".to_string());
            }
            if err_msg.contains("users_pkey") {
                return AppError::BadRequest("Invalid user ID".to_string());
            }
            // Generic duplicate key error
            return AppError::BadRequest("A record with this value already exists".to_string());
        }

        if err_msg.contains("violates foreign key constraint") {
            if err_msg.contains("user_role_assignments_role_id_fkey") {
                return AppError::BadRequest("Invalid role ID".to_string());
            }
            if err_msg.contains("user_role_assignments_user_id_fkey") {
                return AppError::UserNotFound(uuid::Uuid::nil());
            }
            if err_msg.contains("tournament_admins_tournament_id_fkey") {
                return AppError::TournamentNotFound(uuid::Uuid::nil());
            }
            if err_msg.contains("tournament_admins_user_id_fkey") {
                return AppError::UserNotFound(uuid::Uuid::nil());
            }
            // Generic foreign key error
            return AppError::BadRequest("Referenced record does not exist".to_string());
        }

        if err_msg.contains("violates not null constraint") {
            return AppError::BadRequest("Required field cannot be empty".to_string());
        }

        // Default: return the original error message
        AppError::Database(format!("Database operation failed: {}", err_msg))
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match &self {
            AppError::InvalidCredentials => StatusCode::UNAUTHORIZED,
            AppError::Unauthorized => StatusCode::UNAUTHORIZED,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::TokenCreation => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::UserNotFound(_) => StatusCode::NOT_FOUND,
            AppError::EmailAlreadyTaken(_) => StatusCode::CONFLICT,
            AppError::UserAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::TournamentNotFound(_) => StatusCode::NOT_FOUND,
            AppError::TournamentEmptyRequiredField(_) => StatusCode::BAD_REQUEST,
            AppError::TournamentAlreadyDeleted(_) => StatusCode::CONFLICT,
            AppError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::PasswordHash => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
        };

        let error_response = ErrorResponse::new(self.to_string(), serde_json::json!({}));

        (status, Json(error_response)).into_response()
    }
}
```

> **Rule:** When adding new errors in future phases, always add a typed variant here. Use `AppError::from_db_err()` to convert database errors to friendly messages in repository implementations.

---

## Phase 6 — Domain Layer (`src/domain/`)

> This layer must remain pure Rust. No Axum imports. No SeaORM imports. No HTTP types.

### Step 6.1 — User model (`src/domain/models/user.rs`)

```rust
use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone)]
pub struct User {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

### Step 6.2 — Role model (`src/domain/models/role.rs`)

```rust
#[derive(Debug, Clone)]
pub struct Role {
    pub id: i16,
    pub name: String,
}
```

### Step 6.3 — UserRepository trait (`src/domain/repositories/user_repository.rs`)

Define the data contract here. The service layer will depend on this trait, never on a concrete implementation.

```rust
use async_trait::async_trait;
use uuid::Uuid;
use crate::domain::models::user::User;
use crate::domain::models::role::Role;
use crate::error::AppError;

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, AppError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, AppError>;
    async fn find_roles_by_user_id(&self, user_id: Uuid) -> Result<Vec<Role>, AppError>;
}
```

---

## Phase 7 — Infrastructure Layer (`src/infrastructure/database/sea_user_repository.rs`)

> Repository implementations are the only modules that import SeaORM entities. The service layer must never import from `src/infrastructure/database/entities/`.

### Step 7.1 — Implement `SeaUserRepository`

```rust
use async_trait::async_trait;
use sea_orm::{DatabaseConnection, EntityTrait, ColumnTrait, QueryFilter};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::models::user::User;
use crate::domain::models::role::Role;
use crate::domain::repositories::user_repository::UserRepository;
use crate::error::AppError;
use crate::infrastructure::database::entities::{roles, user_roles, users};

pub struct SeaUserRepository {
    db: Arc<DatabaseConnection>,
}

impl SeaUserRepository {
    pub fn new(db: Arc<DatabaseConnection>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl UserRepository for SeaUserRepository {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, AppError> {
        let result = users::Entity::find()
            .filter(users::Column::Email.eq(email))
            .filter(users::Column::DeletedAt.is_null())  // soft delete filter — always required
            .one(self.db.as_ref())
            .await?;

        Ok(result.map(|m| User {
            id: m.id,
            name: m.name,
            email: m.email,
            password_hash: m.password_hash,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, AppError> {
        let result = users::Entity::find_by_id(id)
            .filter(users::Column::DeletedAt.is_null())  // soft delete filter — always required
            .one(self.db.as_ref())
            .await?;

        Ok(result.map(|m| User {
            id: m.id,
            name: m.name,
            email: m.email,
            password_hash: m.password_hash,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_roles_by_user_id(&self, user_id: Uuid) -> Result<Vec<Role>, AppError> {
        let user_role_rows = user_roles::Entity::find()
            .filter(user_roles::Column::UserId.eq(user_id))
            .all(self.db.as_ref())
            .await?;

        let role_ids: Vec<i16> = user_role_rows.iter().map(|r| r.role_id).collect();

        let role_rows = roles::Entity::find()
            .filter(roles::Column::Id.is_in(role_ids))
            .all(self.db.as_ref())
            .await?;

        Ok(role_rows.into_iter().map(|r| Role {
            id: r.id,
            name: r.name,
        }).collect())
    }
}
```

> **Rule:** Every query on `users` must include `.filter(users::Column::DeletedAt.is_null())`. Never omit this filter.

---

## Phase 8 — Service Layer (`src/services/auth_service.rs`)

> No Axum imports. No SeaORM imports. Depends on `UserRepository` trait only.

### Step 8.1 — Define JWT Claims

```rust
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,       // user UUID as string
    pub email: String,
    pub roles: Vec<String>,
    pub exp: usize,        // Unix timestamp expiry
}
```

### Step 8.2 — Implement `AuthService`

```rust
use std::sync::Arc;
use jsonwebtoken::{encode, Header, EncodingKey};
use uuid::Uuid;
use chrono::Utc;

use crate::api::dto::auth_dto::{LoginDto, LoginResponseDto, UserProfileDto};
use crate::domain::repositories::user_repository::UserRepository;
use crate::error::AppError;
use crate::services::password_service::verify_password;

// Well-formed cost-12 bcrypt hash used only to equalize unknown-email login work.
const DUMMY_PASSWORD_HASH: &str = "$2b$12$SYe8opF5bsojRo9V42SWieg7pagLcCZinUhR3Ra50Y6ob/6qGQRam";

pub struct AuthService {
    user_repo: Arc<dyn UserRepository>,
    jwt_secret: String,
}

impl AuthService {
    pub fn new(user_repo: Arc<dyn UserRepository>, jwt_secret: String) -> Self {
        Self { user_repo, jwt_secret }
    }

    pub async fn login(&self, dto: LoginDto) -> Result<LoginResponseDto, AppError> {
        // 1. Look up user by email. Do not return before verification when the
        // email is unknown; that creates a login timing oracle.
        let user = self.user_repo.find_by_email(&dto.email).await?;

        // 2. Verify against the real hash or a well-formed dummy hash. The helper
        // uses tokio::task::spawn_blocking so bcrypt does not block async workers.
        let password_hash = user
            .as_ref()
            .map(|user| user.password_hash.clone())
            .unwrap_or_else(|| DUMMY_PASSWORD_HASH.to_string());
        let valid = verify_password(dto.password, password_hash).await?;

        if !valid {
            return Err(AppError::InvalidCredentials);
        }
        let user = user.ok_or(AppError::InvalidCredentials)?;

        // 3. Fetch user roles
        let roles = self.user_repo.find_roles_by_user_id(user.id).await?;
        let role_names: Vec<String> = roles.iter().map(|r| r.name.clone()).collect();

        // 4. Mint JWT — 24 hour expiry
        let exp = (Utc::now() + chrono::Duration::hours(24)).timestamp() as usize;

        let claims = Claims {
            sub: user.id.to_string(),
            email: user.email.clone(),
            roles: role_names.clone(),
            exp,
        };

        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.jwt_secret.as_bytes()),
        ).map_err(|_| AppError::TokenCreation)?;

        // 5. Return token + user info in one response
        Ok(LoginResponseDto {
            token,
            user: UserProfileDto {
                id: user.id,
                name: user.name,
                email: user.email,
                roles: role_names,
                created_at: user.created_at,
                updated_at: user.updated_at,
            },
        })
    }

    pub async fn get_profile(&self, user_id: Uuid) -> Result<UserProfileDto, AppError> {
        let user = self.user_repo
            .find_by_id(user_id)
            .await?
            .ok_or(AppError::UserNotFound(user_id))?;

        let roles = self.user_repo.find_roles_by_user_id(user.id).await?;
        let role_names: Vec<String> = roles.iter().map(|r| r.name.clone()).collect();

        Ok(UserProfileDto {
            id: user.id,
            name: user.name,
            email: user.email,
            roles: role_names,
            created_at: user.created_at,
            updated_at: user.updated_at,
        })
    }
}
```

> **Security note:** This guide is a structural walkthrough, not a copy-paste source of truth. The current `src/services/auth_service.rs` additionally validates fresh user/role state on every protected request. Never reintroduce synchronous bcrypt calls or early unknown-email returns when adapting these examples.

> **Logout note:** JWT is stateless. Logout is handled entirely on the client by discarding the token. The server has no session to invalidate. Do not implement a logout endpoint that touches the database unless a token blocklist is explicitly requested in a future phase.

---

## Phase 9 — API Layer

### Step 9.1 — DTOs (`src/api/dto/auth_dto.rs`)

DTOs define the HTTP boundary shape. They live in `api/dto/` and are passed directly into services.

```rust
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};

// --- Request DTOs ---

#[derive(Deserialize)]
pub struct LoginDto {
    pub email: String,
    pub password: String,
}

// --- Response DTOs ---

#[derive(Serialize)]
pub struct UserProfileDto {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub roles: Vec<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct LoginResponseDto {
    pub token: String,
    pub user: UserProfileDto,
}
```

### Step 9.2 — JWT middleware (`src/api/middleware/auth.rs`)

The current implementation uses router middleware rather than a per-handler extractor. It validates the Bearer token, reloads fresh user and role state through `AuthService::authenticate_token`, and inserts database-fresh `Claims` into request extensions. A missing or invalid token returns `401 Unauthorized` before the handler runs.

```rust
use crate::error::AppError;
use crate::services::auth_service::AuthService;
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use std::sync::Arc;

pub async fn auth_middleware(
    State(auth_service): State<Arc<AuthService>>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let auth_header = request
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .ok_or(AppError::Unauthorized)?;

    let fresh_claims = auth_service.authenticate_token(auth_header).await?;
    request.extensions_mut().insert(fresh_claims);

    Ok(next.run(request).await)
}
```

### Step 9.3 — Handlers (`src/api/handlers/auth_handler.rs`)

Handlers must contain no business logic. They extract input, call the service, and map the response to HTTP.

```rust
use axum::{extract::State, Extension, Json};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::dto::auth_dto::{LoginDto, LoginResponseDto, UserProfileDto};
use crate::api::dto::response_dto::SuccessResponse;
use crate::error::{AppError, JsonExtractor};
use crate::services::auth_service::{AuthService, Claims};

/// POST /auth/login
/// Returns JWT token + user info in the standard success envelope.
pub async fn login(
    State(auth_service): State<Arc<AuthService>>,
    JsonExtractor(dto): JsonExtractor<LoginDto>,
) -> Result<Json<SuccessResponse<LoginResponseDto>>, AppError> {
    let response = auth_service.login(dto).await?;
    Ok(Json(SuccessResponse::new("Login successful", response)))
}

/// POST /auth/register
/// Public self-registration is disabled; superadmins create accounts through `/users`.
pub async fn register() -> Result<(), AppError> {
    Err(AppError::Forbidden)
}

/// POST /auth/logout
/// JWT is stateless — logout is a client-side operation (discard token).
/// This endpoint exists as a semantic contract for clients; it always returns 200.
pub async fn logout() -> Json<SuccessResponse<serde_json::Value>> {
    Json(SuccessResponse::new(
        "Logged out successfully",
        serde_json::json!({}),
    ))
}

/// GET /auth/profile
/// Protected — requires valid Bearer token.
pub async fn profile(
    State(auth_service): State<Arc<AuthService>>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<SuccessResponse<UserProfileDto>>, AppError> {
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)?;

    let profile = auth_service.get_profile(user_id).await?;
    Ok(Json(SuccessResponse::new(
        "Profile retrieved successfully",
        profile,
    )))
}
```

### Step 9.4 — Router (`src/api/router.rs`)

```rust
use axum::{routing::{get, post}, Router};
use std::sync::Arc;
use crate::services::auth_service::AuthService;
use super::handlers::auth_handler;
use super::middleware::auth::auth_middleware;

pub fn auth_routes(auth_service: Arc<AuthService>) -> Router {
    let public_routes = Router::new()
        .route(
            "/",
            get(|| async {
                axum::Json(serde_json::json!({ "message": "Badminton Tournament API" }))
            }),
        )
        .route("/auth/login", post(auth_handler::login))
        .route("/auth/register", post(auth_handler::register))
        .route("/auth/logout", post(auth_handler::logout))
        .with_state(auth_service.clone());

    let protected_routes = Router::new()
        .route("/auth/profile", get(auth_handler::profile))
        .route_layer(axum::middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ))
        .with_state(auth_service);

    public_routes.merge(protected_routes)
}
```

---

## Phase 10 — Application composition and startup

Keep dependency construction in `src/app.rs`, not `src/main.rs`. `src/app.rs` owns the bottom-up dependency graph and router composition; `src/main.rs` owns only process startup concerns such as loading configuration, connecting to PostgreSQL/Redis, initializing tracing, binding the listener, and calling the composition layer.

Illustrative composition shape:

```rust
// src/app.rs
use axum::Router;
use sea_orm::DatabaseConnection;
use std::sync::Arc;

use crate::api::middleware::rate_limit::distributed_rate_limit_middleware;
use crate::api::router::auth_routes;
use crate::config::AppConfig;
use crate::infrastructure::database::sea_user_repository::SeaUserRepository;
use crate::infrastructure::redis_rate_limiter::RedisRateLimiter;
use crate::services::auth_service::AuthService;

pub fn build_app(
    db: DatabaseConnection,
    config: AppConfig,
    rate_limiter: RedisRateLimiter,
) -> Router {
    let db = Arc::new(db);
    let user_repo = Arc::new(SeaUserRepository::new(db));
    let auth_service = Arc::new(AuthService::new(
        user_repo,
        config.jwt_secret.clone(),
    ));

    // Merge additional resource routers and add CORS here as they are implemented.
    // The real composition in this repository wires every module explicitly.
    Router::new()
        .merge(auth_routes(auth_service))
        .layer(axum::middleware::from_fn_with_state(
            rate_limiter,
            distributed_rate_limit_middleware,
        ))
}
```

Illustrative startup shape:

```rust
// src/main.rs
use badminton_tournament_api::{
    build_app,
    config::AppConfig,
    infrastructure::redis_rate_limiter::RedisRateLimiter,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = AppConfig::from_env()?;
    // initialize tracing here

    let db = sea_orm::Database::connect(&config.database_url).await?;
    db.ping().await?;

    let rate_limiter = RedisRateLimiter::connect(&config.rate_limit, &config.jwt_secret).await?;
    let app = build_app(db, config, rate_limiter);

    let bind_address = format!("{}:{}", config.host, config.port);
    let listener = tokio::net::TcpListener::bind(&bind_address).await?;
    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}
```

The exact current startup also uses `into_make_service_with_connect_info::<SocketAddr>()` so rate limiting can observe peer addresses. Do not move repository/service construction back into `main.rs`; extend `src/app.rs` instead.

> **Migration note:** Migrations are run via the `migration` workspace crate, not `sea-orm-cli` at runtime. To run them programmatically on startup (optional), add this before the DB connection step:
>
> ```rust
> use migration::{Migrator, MigratorTrait};
> // after Database::connect:
> Migrator::up(&db, None).await.expect("Migration failed");
> ```
>
> Or keep running them manually via `sea-orm-cli migrate up` during development.

---

## Phase 11 — Verification Checklist

Run through this checklist after completing all phases. Do not mark the task done until all items pass.

### Build

```bash
cargo build
```

Expected: no errors, no warnings about unused imports.

### Database

```bash
sea-orm-cli migrate status
```

Expected: all three migrations show `Applied`.

### Smoke Test — Login

```bash
export TEST_LOGIN_EMAIL='your-local-user@example.com'
export TEST_LOGIN_PASSWORD='your-operator-chosen-password'

curl -s -X POST http://localhost:3000/auth/login \
  -H "Content-Type: application/json" \
  -d "$(jq -n --arg email "$TEST_LOGIN_EMAIL" --arg password "$TEST_LOGIN_PASSWORD" \
    '{email: $email, password: $password}')" | jq
```

Expected response shape:

```json
{
  "message": "Login successful",
  "data": {
    "token": "<jwt_string>",
    "user": {
      "id": "<uuid>",
      "name": "Test User",
      "email": "test@example.com",
      "roles": ["admin"],
      "created_at": "<iso8601>"
    }
  }
}
```

### Smoke Test — Profile (authenticated)

```bash
curl -s http://localhost:3000/auth/profile \
  -H "Authorization: Bearer <token_from_login>" | jq
```

Expected: the same `UserProfileDto` shape inside `data` of the standard success envelope.

### Smoke Test — Profile (unauthenticated)

```bash
curl -s http://localhost:3000/auth/profile | jq
```

Expected: `401 Unauthorized`.

### Smoke Test — Logout

```bash
curl -s -X POST http://localhost:3000/auth/logout | jq
```

Expected: `{ "message": "Logged out successfully", "data": {} }`.

---

## Appendix — Endpoint Reference

| Method | Path            | Auth Required | Description                           |
| ------ | --------------- | ------------- | ------------------------------------- |
| POST   | `/auth/login`    | No            | Returns JWT token + user info in the success envelope |
| POST   | `/auth/register` | No            | Mounted for compatibility but always returns 403 because self-registration is disabled |
| POST   | `/auth/logout`   | No            | Semantic logout (client discards JWT)                 |
| GET    | `/auth/profile`  | Yes           | Returns authenticated user's profile                  |

---

## Appendix — Key Schema Constraints (Auth-Relevant)

From `database_schema.md`, these rules affect every query in this module:

- `users` supports **soft delete** via `deleted_at TIMESTAMPTZ NULL`. All queries must filter `WHERE deleted_at IS NULL`.
- `user_roles` supports **hard delete only** — no `deleted_at` column.
- `roles` is **seed-only** — never DELETE from this table.
- `users.id` is UUID, **app-generated**. Never use `gen_random_uuid()` as a DB default.
- `users.password_hash` stores a bcrypt hash. Never store or log plaintext passwords.
