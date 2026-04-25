# Badminton Tournament API

A comprehensive tournament management system built with Rust, Axum, and PostgreSQL. This API provides complete functionality for organizing badminton tournaments including player registration, match scheduling, scoring, and prize distribution.

## Features

- **Tournament Management**: Create and manage tournaments with flexible formats (group stages, playoffs, knockouts)
- **Player & Pair Registration**: Register individual players and pairs for doubles competitions
- **Match Management**: Schedule matches, track scores, and manage tournament progression
- **Financial Ledger**: Complete prize money and transaction tracking
- **User Authentication**: JWT-based authentication with role-based access control
- **Community Management**: Organize tournaments by communities/clubs

## Tech Stack

- **Backend**: Rust + Axum (async web framework)
- **Database**: PostgreSQL 16 with Sea-ORM
- **Authentication**: JWT tokens with bcrypt password hashing
- **Architecture**: Clean layered architecture with dependency injection
- **Containerization**: Docker & Docker Compose

## Prerequisites

- Rust 1.70+
- Docker & Docker Compose
- PostgreSQL 16 (if running locally)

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
POSTGRES_USER=tournament_user
POSTGRES_PASSWORD=tournament_pass
POSTGRES_DB=tournament_db
JWT_SECRET=replace_with_a_long_random_secret
```

### 3. Start Database

Using Docker Compose (recommended):

```bash
docker-compose up -d
```

This will start PostgreSQL 16 with the required database and user.

### 4. Run Database Migrations

```bash
cargo run --bin migration
```

### 5. Generate Sea-ORM Entities

```bash
sea-orm-cli generate entity -o src/entities
```

### 6. Start the API Server

```bash
cargo run
```

The server will start on `http://0.0.0.0:3000`

## Architecture

This project follows a strict **Layered Architecture** pattern:

```
src/
├── main.rs                 # Entry point, dependency injection
├── config.rs               # Environment configuration
├── error.rs                # Centralized error handling
├── api/                    # Presentation Layer (HTTP)
│   ├── handlers/           # Route controllers
│   └── dto/                # Data Transfer Objects
├── services/               # Business Logic Layer
├── domain/                 # Core Domain Layer (Pure Rust)
│   ├── models/             # Business entities
│   └── repositories/       # Data contracts (traits)
└── infrastructure/         # Data Access Layer
    └── database/           # Database implementations
```

### Key Principles

- **Downward Dependency Only**: Each layer only depends on the layer below it
- **Domain Isolation**: The domain layer has no external dependencies
- **Dependency Inversion**: Services depend on traits, not concrete implementations

## Database Schema

The database uses a comprehensive normalized schema with the following key features:

- **UUID Primary Keys**: Application-generated for distributed safety
- **Soft Deletes**: Most tables use `deleted_at` for soft deletion
- **Immutable Match Records**: Match scores are permanent (updates only)
- **Financial Ledger**: Complete audit trail for all monetary transactions
- **Timezone-aware Timestamps**: All timestamps use `TIMESTAMPTZ`

For detailed schema information, see [docs/database_schema.md](docs/database_schema.md)

## API Endpoints

### Authentication

- `POST /auth/login` - User login
- `POST /auth/register` - User registration
- `POST /auth/logout` - User logout
- `GET /auth/profile` - Get user profile (authenticated)

### Users

- `GET /users` - List users (authenticated)
- `GET /users/:id` - Get user by ID (authenticated)
- `PUT /users/:id` - Update user (authenticated, admin+)
- `DELETE /users/:id` - Soft delete user (authenticated, admin+)
- `POST /users/:id/restore` - Restore deleted user (authenticated, admin+)

### Roles

- `GET /roles` - List roles (authenticated)

### Tournaments

- `GET /tournaments` - List tournaments (authenticated, superadmin only)
- `GET /tournaments/:id` - Get tournament by ID (authenticated, superadmin only)
- `POST /tournaments` - Create tournament (authenticated, superadmin only)
- `PUT /tournaments/:id` - Update tournament (authenticated, superadmin only)
- `DELETE /tournaments/:id` - Soft delete tournament (authenticated, superadmin only)
- `POST /tournaments/:id/restore` - Restore tournament (authenticated, superadmin only)

### Health Check

- `GET /` - API root message

## Documentation

- [Database Schema](docs/database_schema.md) - Complete database design
- [Project Architecture](docs/axum_project_architecture.md) - Architecture patterns
- [AI Development Guide](docs/ai_init_guide.md) - AI assistant development guidelines
- [CRUD Operations Guide](docs/ai_crud_guide.md) - Database operation patterns
- [Postman Collection Generator](docs/ai_postman_generator.md) - API documentation generation
- [Git Commit Guide](docs/ai_git_guide.md) - Commit conventions and workflow

## Role-Based Access Control (RBAC)

The API implements a three-tier role-based permission system:

### Roles

- **superadmin**: Full access to all endpoints including tournaments
- **admin**: Access to all endpoints except tournaments
- **viewer**: Read-only access (GET requests only) to non-tournament endpoints

### Permission Matrix

| Endpoint             | Method | superadmin | admin | viewer |
| -------------------- | ------ | ---------- | ----- | ------ |
| `/auth/*`            | All    | ✓          | ✓     | ✓      |
| `/users`             | GET    | ✓          | ✓     | ✓      |
| `/users/:id`         | GET    | ✓          | ✓     | ✓      |
| `/users/:id`         | PUT    | ✓          | ✓     | ✗      |
| `/users/:id`         | DELETE | ✓          | ✓     | ✗      |
| `/users/:id/restore` | POST   | ✓          | ✓     | ✗      |
| `/roles`             | GET    | ✓          | ✓     | ✓      |
| `/tournaments/*`     | All    | ✓          | ✗     | ✗      |

### Implementation

The RBAC system is implemented through:

- JWT tokens containing user roles in the `claims.roles` field
- Authorization middleware that validates roles before allowing access
- Route-specific middleware layers in `src/api/router.rs`

## Development

### Running Tests

```bash
cargo test
```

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
cargo run --bin migration
```

## Configuration

### Environment Variables

| Variable            | Description                  | Default  |
| ------------------- | ---------------------------- | -------- |
| `POSTGRES_USER`     | PostgreSQL username          | Required |
| `POSTGRES_PASSWORD` | PostgreSQL password          | Required |
| `POSTGRES_DB`       | PostgreSQL database name     | Required |
| `JWT_SECRET`        | Secret for JWT token signing | Required |

### Docker Configuration

The `docker-compose.yml` provides:

- PostgreSQL 16 database
- Persistent data volume
- Pre-configured user and database

## Project Structure

```
badminton-tournament-api/
├── src/                    # Source code
│   ├── api/               # HTTP handlers and routing
│   ├── domain/            # Business logic and models
│   ├── infrastructure/    # Database and external services
│   └── services/          # Application services
├── migration/             # Database migrations
├── docs/                  # Project documentation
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
docker-compose ps
```

Check database logs:

```bash
docker-compose logs db
```

### Migration Issues

If migrations fail, check:

- Database connection string in `.env`
- Database exists and user has permissions
- Migration files are in correct format

### Port Conflicts

Default port is 3000. If occupied, modify in `src/main.rs`:

```rust
let listener = tokio::net::TcpListener::bind("0.0.0.0:3001").await?;
```
