# Badminton Tournament API

A comprehensive tournament management system built with Rust, Axum, and PostgreSQL. This API provides complete functionality for organizing badminton tournaments including player registration, match scheduling, scoring, and prize distribution.

## Features

- **Tournament Management**: Create and manage tournaments with flexible formats (group stages, playoffs, knockouts)
- **Player & Player Pair Registration**: Register individual players and player pairs for doubles competitions
- **Match Management**: Schedule matches, track scores, and manage tournament progression
- **Financial Ledger**: Signed transaction ledger with computed running balances and billing read models (some semantics are interim pending open decision gates; see the ledger semantics document)
- **User Authentication**: JWT authentication with current user/role validation and role-based access control
- **Community Management**: Organize tournaments by communities/clubs

## Tech Stack

- **Backend**: Rust + Axum (async web framework)
- **Database**: PostgreSQL 16 with Sea-ORM
- **Authentication**: JWT tokens with bcrypt password hashing and fresh per-request authorization state
- **Architecture**: Clean layered architecture with dependency injection
- **Containerization**: Docker & Docker Compose

## Prerequisites

- Rust 1.88+
- Docker Engine & Docker Compose v2 (`docker compose`)
- PostgreSQL 16 and Redis 7 (if running services locally)

## Quick Start

### 1. Clone the Repository

```bash
git clone <repository-url>
cd badminton-tournament-api
```

### 2. Environment Setup

Copy the environment template and configure your settings:

```bash
cp .env.example .env
```

Edit `.env` with your configuration:

```env
APP_ENV=development
JWT_SECRET=replace_with_a_long_random_secret

POSTGRES_USER=tournament_user
POSTGRES_PASSWORD=tournament_pass
POSTGRES_DB=tournament_db
DATABASE_URL=postgresql://tournament_user:tournament_pass@localhost:5432/tournament_db
REDIS_URL=redis://localhost:6379/0
CORS_ALLOWED_ORIGINS=http://localhost:5173
```

### 3. Start PostgreSQL and Redis

Using Docker Compose (recommended):

```bash
docker compose up -d
```

This will start PostgreSQL 16 with the required database and user plus Redis for distributed rate limiting.

### 4. Run Database Migrations

```bash
cargo run -p migration
```

The migration chain disables and anonymizes the obsolete `superadmin@test.com`, `admin@test.com`, and `viewer@test.com` accounts when they still match their original known password hashes, while preserving historical foreign-key references. If any deployed environment reused those email addresses after changing the passwords, rotate or remove those accounts operationally; do not recreate the original documented credentials.

### 5. Bootstrap the First Superadmin

Public self-registration is disabled. Create the initial superadmin explicitly with operator-chosen credentials. The seed command uses the same typed application configuration, so `APP_ENV`, a valid `JWT_SECRET`, and `REDIS_URL` must also be present in the environment:

```bash
SEED_SUPERADMIN_EMAIL=admin@example.com \
SEED_SUPERADMIN_PASSWORD='use-a-long-random-password' \
SEED_SUPERADMIN_NAME='Tournament Administrator' \
cargo run --bin seed_superadmin
```

The password must contain at least 12 characters. The command is idempotent: if the user already exists, it only ensures the superadmin role assignment and does not reset the existing password. Store the password in your secret manager; it is never printed by the command. In real environments, load it from your secret manager or a hidden shell prompt rather than preserving it in shell history.

### 6. Generate Sea-ORM Entities

```bash
sea-orm-cli generate entity -o src/infrastructure/database/entities
```

### 7. Start the API Server

```bash
cargo run
```

The server will start on `http://0.0.0.0:3000`

### Operational Health Checks

The API exposes intentionally public, lightweight health endpoints for load balancers and orchestrators:

- `GET /health` and `GET /health/live` report process liveness. They return HTTP 200 with `{"status":"ok"}` whenever the process can answer and do not depend on external services.
- `GET /health/ready` reports readiness by checking PostgreSQL connectivity. It returns HTTP 200 with `{"status":"ok"}` when the database is reachable and HTTP 503 with `{"status":"unavailable"}` when it is not. The failure body is deliberately generic and does not include database errors, hosts, credentials, connection strings, or SQL.

Redis is not part of the readiness result; Redis-backed rate limiting has its own fail-closed behavior for the limited authentication and public mutation endpoints documented in [docs/api_endpoints.md](docs/api_endpoints.md).

## Architecture

This project follows a strict **Layered Architecture** pattern:

```
src/
├── main.rs                 # Entry point, dependency injection
├── config.rs               # Environment configuration
├── error.rs                # Centralized error handling
├── lib.rs                  # Library module exports
├── api/                    # Presentation Layer (HTTP)
│   ├── handlers/           # Route controllers
│   ├── dto/                # Data Transfer Objects
│   ├── middleware/         # HTTP middleware
│   └── router.rs           # Route configuration
├── services/               # Business Logic Layer
├── domain/                 # Core Domain Layer (Pure Rust)
│   ├── models/             # Business entities
│   └── repositories/       # Data contracts (traits)
└── infrastructure/         # Data Access Layer
    └── database/           # Database implementations
        └── entities/       # Tracked Sea-ORM generated entities
```

### Key Principles

- **Downward Dependency Only**: Each layer only depends on the layer below it
- **Domain Isolation**: The domain layer has no external dependencies
- **Dependency Inversion**: Services depend on traits, not concrete implementations

## Database Schema

The database uses a comprehensive normalized schema with the following key features:

- **UUID Primary Keys**: Application-generated for distributed safety
- **Soft Deletes**: Most tables use `deleted_at` for soft deletion; visibility and restore rules are in [docs/soft_delete_visibility.md](docs/soft_delete_visibility.md)
- **Permanent Match Records**: Match rows are never deleted; results change only through the transactional correction workflow
- **Financial Ledger**: Signed ledger rows with soft delete and restore; semantics in [docs/features/api_financial_ledger.md](docs/features/api_financial_ledger.md#ledger-semantics)
- **Timezone-aware Timestamps**: All timestamps use `TIMESTAMPTZ`

For detailed schema information, see [docs/database_schema.md](docs/database_schema.md)

## Documentation

- [API Endpoints](docs/api_endpoints.md) - Complete API reference
- [Endpoint Policy Matrix](docs/endpoint_policy_matrix.md) - Canonical route authentication, authorization, public exposure, and rate-limit inventory
- [Database Schema](docs/database_schema.md) - Complete database design
- [Match State Machine](docs/match_state_machine.md) - Match lifecycle states, transitions, validation, and decision gates
- [Database Integrity Preflight](docs/database_integrity_preflight.md) - Constraint preflight and migration-safety procedure
- [Database Constraint Inventory](docs/database_constraint_inventory.md) - Constraint decisions, implementation status, and gate-pending rows
- [Soft-Delete Visibility Rules](docs/soft_delete_visibility.md) - Per-resource list/detail/count/enrichment, restore, parent/child, and uniqueness behavior for soft-deleted rows
- [Financial Ledger Semantics](docs/features/api_financial_ledger.md#ledger-semantics) - Canonical transaction types, sign matrix, payment/refund/credit semantics, running-balance ordering, and shuttle/prize interactions
- [Deployment and Migration Runbook](docs/deployment_runbook.md) - Container rollout, migration, backup, rollback, and verification procedure
- [Project Architecture](docs/axum_project_architecture.md) - Architecture patterns
- [Architecture Decision Records](docs/adr/README.md) - Decision index, process, and ADR template
- [Regression Matrix](docs/regression_matrix.md) - Milestone closeout map from each critical scenario to its test, decision record, or recorded gap with owner
- [RBAC System](docs/rbac_system.md) - Role-based access control implementation
- [AI Development Guide](docs/ai_init_guide.md) - AI assistant development guidelines
- [CRUD Operations Guide](docs/ai_crud_guide.md) - Database operation patterns
- [Postman Collection Generator](docs/ai_postman_generator.md) - API documentation generation
- [Git Commit Guide](docs/ai_git_guide.md) - Commit conventions and workflow
- [Implementation Recap](docs/implementation_recap.md) - Implementation status and progress tracking
- [Warning Handling Guide](docs/ai_warning_handling.md) - Rust compiler warning handling

### Feature Documentation

- [Player Registration](docs/features/player_registration.md) - Player and pair registration workflow
- [Groups Module](docs/features/groups_module.md) - Tournament group management
- [API Bracket Standings](docs/features/api_bracket_standings.md) - Tournament bracket calculations
- [Financial Ledger](docs/features/api_financial_ledger.md) - Transaction endpoints and canonical ledger semantics
- [Player Billing](docs/features/api_player_billing.md) - Outstanding, receipts, and billing summaries
- [Prize Ranks](docs/features/prize_ranks_module.md) - Manual prize-rank workflow

## Development

### Running Tests

Unit tests can run without a database. Integration tests require `TEST_DATABASE_URL` pointing to a PostgreSQL database dedicated to testing. The test account must be allowed to create and drop schemas in that database. Each integration test creates a unique `badminton_test_*` schema, runs the real migrations in that schema, and drops the schema after the test.

The development Compose setup creates `tournament_test_db` automatically when it initializes a fresh database volume. If the volume already existed before that provisioning was added, create the database once with:

```bash
docker compose exec -T db sh -c 'psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB"' <<'SQL'
SELECT format('CREATE DATABASE tournament_test_db OWNER %I', current_user)
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'tournament_test_db')\gexec
SQL
```

```bash
TEST_DATABASE_URL=postgresql://tournament_user:tournament_pass@localhost:5432/tournament_test_db cargo test --workspace
```

If a test panics before its cleanup runs, purge leaked disposable schemas with:

```bash
docker compose exec -T db sh -c 'psql -U "$POSTGRES_USER" -d tournament_test_db' <<'SQL'
SELECT format('DROP SCHEMA %I CASCADE', schema_name)
FROM information_schema.schemata
WHERE starts_with(schema_name, 'badminton_test_')\gexec
SQL
```

Never point `TEST_DATABASE_URL` at production data or at a database containing data you need to keep.

### Development Server

```bash
cargo run
```

### Database Migrations

Create new migrations:

```bash
sea-orm-cli migrate generate create_new_table
```

Run migrations:

```bash
cargo run -p migration
```

Regenerate entities after schema changes:

```bash
sea-orm-cli generate entity -o src/infrastructure/database/entities
```

## Configuration

### Environment Variables

| Variable            | Description                                                   | Default                          |
| ------------------- | ------------------------------------------------------------- | -------------------------------- |
| `DATABASE_URL`      | PostgreSQL connection string; takes precedence when set       | Unset                            |
| `POSTGRES_USER`     | PostgreSQL username                                           | Required when `DATABASE_URL` unset |
| `POSTGRES_PASSWORD` | PostgreSQL password                                           | Required when `DATABASE_URL` unset |
| `POSTGRES_DB`       | PostgreSQL database name                                      | Required when `DATABASE_URL` unset |
| `POSTGRES_HOST`     | PostgreSQL host used with component variables                 | `localhost`                      |
| `POSTGRES_PORT`     | PostgreSQL port used with component variables                 | `5432`                           |
| `HOST`              | HTTP server bind host                                         | `0.0.0.0`                        |
| `PORT`              | HTTP server bind port                                         | `3000`                           |
| `APP_ENV`           | Deployment mode: `development`, `test`, or `production`        | Required                         |
| `JWT_SECRET`        | Secret for JWT token signing                                  | Required                         |
| `REDIS_URL`         | Redis/Valkey URL for distributed rate limiting (`redis` or `rediss`) | Required                    |
| `CORS_ALLOWED_ORIGINS` | Comma-separated exact browser origins; `*` only outside production | Unset (deny all)           |
| `RATE_LIMIT_LOGIN_EMAIL_IP_PER_MINUTE` | Login attempts per email+IP pair          | `5`                              |
| `RATE_LIMIT_LOGIN_IP_PER_MINUTE` | Login attempts per client IP                       | `30`                             |
| `RATE_LIMIT_LOGOUT_IP_PER_MINUTE` | Logout requests per client IP                      | `60`                             |
| `RATE_LIMIT_REGISTRATION_IP_PER_MINUTE` | Disabled registration endpoint requests per client IP | `10`                    |
| `RATE_LIMIT_QR_PLAYER_IP_PER_MINUTE` | QR registrations per player+IP pair              | `10`                             |
| `RATE_LIMIT_QR_IP_PER_MINUTE` | QR registrations per client IP                            | `60`                             |
| `RATE_LIMIT_KEY_PREFIX` | Redis key namespace                                               | `badminton-tournament-api`       |
| `RATE_LIMIT_TRUST_PROXY_HEADERS` | Trust `X-Forwarded-For` for rate-limit client IPs      | `false`                          |
| `RUST_LOG`          | Optional tracing filter                                        | `badminton_tournament_api=info,tower_http=info` |

`DATABASE_URL` is the preferred database configuration form and takes precedence when both configuration styles are present. When it is unset, the application constructs a PostgreSQL URL from the `POSTGRES_*` component variables. The migration CLI and application both honor `DATABASE_URL`, so the same documented environment points both tools at the same database, including non-localhost database hosts. Unix-socket PostgreSQL URLs are supported when they explicitly include a `host` query parameter, such as `postgres:///tournament_db?host=/var/run/postgresql`.

When running the application directly, `HOST` and `PORT` control the bind address. In the production Compose topology, the API's internal container bind address is pinned to `0.0.0.0:3000` because nginx proxies to `api:3000`; change the nginx host port mapping rather than overriding the API container `HOST` or `PORT`.

`APP_ENV` is required and has no implicit default. Use `APP_ENV=production` deliberately for deployed environments. `JWT_SECRET` must contain at least 32 bytes in every environment; production additionally rejects the `.env.example` placeholder, values containing obvious weak words such as `password`, `secret`, or `changeme`, trivial repeated or ordered sequences, and low-entropy values. Generate production secrets with a command such as `openssl rand -base64 48`, store them in the deployment secret manager, and never commit or log them.

`CORS_ALLOWED_ORIGINS` controls browser cross-origin access. When it is unset, the API emits no approving CORS headers for any origin. Use exact `http` or `https` origins such as `https://viewer.example.com` or `http://localhost:5173`; paths, credentials, query strings, and fragments are rejected. `*` is rejected in production and may be used only as an explicit local development/test convenience. Credentialed browser requests are not enabled.

Rate limiting is backed by Redis or a Redis-compatible server such as Valkey. `REDIS_URL` is required because limits are shared across application instances; `rediss://` is supported for TLS-enabled Redis endpoints. The limiter uses atomic sliding-window counters. Emails, client IPs, and player identifiers are written only as keyed HMAC-SHA256 values; the HMAC key is derived from the deployment JWT secret with HKDF and rate-limit-specific domain separation. Limited requests receive a generic HTTP 429 response with `Retry-After`; the response does not reveal whether an account, player, or tournament exists. If Redis cannot be reached at startup or while evaluating one of these endpoints, the endpoint fails closed with a generic HTTP 503 and a short `Retry-After`. The multi-key atomic script expects a single logical Redis endpoint rather than cluster-sharded keys.

Default limits are per minute: login 5 per email+IP and 30 per IP, logout 60 per IP, the disabled user-registration endpoint 10 per IP, and QR registration 10 per player+IP and 60 per IP. All six values can be overridden with the `RATE_LIMIT_*` variables and must be positive integers. Client IPs normally come from the direct socket peer. Set `RATE_LIMIT_TRUST_PROXY_HEADERS=true` only when every request passes through a trusted reverse proxy that overwrites client-supplied `X-Forwarded-For` values; otherwise clients can spoof their rate-limit identity. The reference nginx ingress is that trusted edge and intentionally discards any upstream forwarding chain. If a CDN or additional load balancer is placed in front of nginx, revisit the edge rewrite and trusted-IP configuration before enabling proxy trust; otherwise clients may share the intermediary's address or inherit unintended forwarding semantics. Integration tests use `TEST_REDIS_URL` (or fall back to `REDIS_URL`/localhost) and isolate counters with per-test key prefixes. Rotating `JWT_SECRET` also rotates the derived rate-limit hash key, so active one-minute buckets are reset; perform rare secret rotations during a controlled window.

### Authentication Token Lifecycle

Access tokens expire 24 hours after login. For every protected request, the authentication middleware validates the token signature and expiry, then loads the current non-soft-deleted user and current role assignments from PostgreSQL. Embedded token email/role claims are treated as stale snapshots and replaced before authorization checks. This means user deletion, demotion, and promotion take effect on the next request at the cost of indexed database lookups on protected requests.

`POST /auth/logout` remains a semantic client contract only: clients must discard the token, but logout does not cryptographically revoke that token. A copied token can remain usable until its 24-hour expiry. This is the accepted DG-12 tradeoff for the current stateless JWT design; deletion or demotion still takes effect immediately because current user/role state is checked on every protected request.

New passwords set through superadmin user creation or the superadmin bootstrap must contain at least 12 characters and must not be whitespace-only. Login returns the same generic invalid-credentials response for unknown emails and wrong passwords, and performs dummy bcrypt verification for unknown emails to reduce timing differences. Bcrypt hashing and verification are offloaded with `tokio::task::spawn_blocking` so credential checks do not starve Tokio async workers.

Unexpected database errors are returned to clients only as the generic `Database operation failed` message. Detailed diagnostics are written to structured server-side logs without database credentials, tokens, passwords, complete DSNs, or sensitive parameter values. Production logs use JSON format; local development uses human-readable output. Set `RUST_LOG` to override the default tracing filter.

### Production Docker Compose

`docker-compose.prod.yml` is the supported single-host Docker deployment path for the API. It runs the API with PostgreSQL, Redis, and nginx. Redis is required because distributed rate limiting fails closed when its store is unavailable. The API container is intentionally not published directly to the host; external HTTP traffic enters through nginx, which overwrites `X-Forwarded-For` with the direct client address. The compose default `RATE_LIMIT_TRUST_PROXY_HEADERS=true` is safe only for that nginx-fronted topology—override it to `false` if you expose the API directly or use a different proxy that does not overwrite forwarding headers. In the production `.env`, use service-host networking values such as `DATABASE_URL=postgresql://tournament_user:tournament_pass@db:5432/tournament_db` and `REDIS_URL=redis://redis:6379/0`; externally managed service endpoints are an operator-owned adaptation outside the validated reference topology. Set `APP_ENV=production`, a strong unique `JWT_SECRET`, and an exact production `CORS_ALLOWED_ORIGINS` allowlist before deployment.

Production migrations are explicit deployment steps rather than hidden application-startup behavior. Run `bash scripts/deploy.sh` only after completing the backup and migration preflight in [docs/deployment_runbook.md](docs/deployment_runbook.md). The script waits for database health, fails fast if migrations fail, starts the API only after migration succeeds, and verifies `/health/ready` through nginx before reporting success.

### Docker Configuration

The `docker-compose.yml` is a local development convenience, not a production deployment definition. It provides:

- PostgreSQL 16 database
- Redis 7 distributed rate-limit store
- Persistent data volumes
- Loopback-only host port bindings
- Pre-configured PostgreSQL user and database

## Project Structure

```
badminton-tournament-api/
├── src/                    # Source code
│   ├── api/               # HTTP handlers and routing
│   ├── domain/            # Business logic and models
│   ├── infrastructure/database/entities/ # Sea-ORM generated entities
│   ├── infrastructure/    # Database and external services
│   └── services/          # Application services
├── migration/             # Database migrations
├── docs/                  # Project documentation
│   ├── adr/               # Architecture decision records
│   ├── features/          # Feature-specific documentation
│   └── scenarios/         # Use case scenarios
├── postman/               # Generated API collections
├── scripts/               # Utility scripts
├── .windsurf/             # AI assistant configuration
│   ├── skills/            # AI skill definitions
│   └── workflows/         # AI workflow definitions
├── docker-compose.yml     # Docker configuration
├── Cargo.toml            # Rust dependencies
└── README.md             # This file
```

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests if applicable
5. Submit a pull request

## License

This project is licensed under the MIT License.

## Troubleshooting

### Database Connection Issues

Ensure PostgreSQL is running and accessible:

```bash
docker compose ps
```

Check database logs:

```bash
docker compose logs db
```

### Migration Issues

If migrations fail, check:

- Database connection string in `.env`
- Database exists and user has permissions
- Migration files are in correct format

### Port Conflicts

Default port is 3000. If occupied, set `PORT` in `.env` or the process environment:

```bash
PORT=3001 cargo run
```
