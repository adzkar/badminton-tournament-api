# AI Git Guide

## Conventional Commits — Tournament Management System

> **Purpose:** This is a companion to `ai_init_guide.md`. It tells the AI coding assistant (SWE-1.5) exactly when to commit, what `.gitignore` must contain, and what commit message to use after each step. Read this before starting the init guide.

---

## Commit Rules (Non-Negotiable)

1. **One commit per meaningful step.** Every step that creates or modifies a file gets its own commit the moment that step succeeds. Do not batch multiple steps into one commit.
2. **Separate unrelated changes.** If you have changes to different files that are not part of the same logical step, commit them separately. For example, a `.gitignore` change and a `README.md` documentation change should be two separate commits with their own commit messages.
3. **Verify before committing.** Only commit after the step's own success condition is met (file exists, `cargo check` passes, migration applies, etc.). Never commit a broken state.
4. **Never commit secrets.** `.env` is always in `.gitignore`. Never stage it under any circumstance.
5. **Never commit build artifacts or secrets.** `target/`, DB volumes, and `.env` files are always ignored. SeaORM entities under `src/infrastructure/database/entities/` are generated but intentionally tracked as canonical schema-derived code.
6. **Commit message format — Conventional Commits:**

```
<type>(<optional scope>): <short description in lowercase>

# Types:
# feat     — new file or feature (handler, service, migration, config)
# chore    — tooling, setup, config, dependencies, gitignore, docker
# refactor — restructuring existing code without behavior change
# fix      — correcting a bug or wrong implementation
# test     — adding or updating tests
# docs     — documentation only
```

6. **Scope is optional but recommended** for precision. Use the layer or module name: `(migration)`, `(domain)`, `(infra)`, `(api)`, `(service)`, `(config)`.
7. **Description must be lowercase, imperative, no period.** — `feat: add login handler` not `feat: Added Login Handler.`

---

## Step 0 — Before Any Commit: Initialize Git & `.gitignore`

This must be done before the first commit of Phase 0.

### 0a — Initialize the repo

If the repo is not yet initialized:

```bash
git init
git branch -M main
```

### 0b — Create `.gitignore`

Create `.gitignore` at the project root with exactly this content:

```gitignore
# ── Rust build artifacts ──────────────────────────────────────────
/target/
migration/target/

# ── Dependency lock (keep Cargo.lock for binaries) ────────────────
# Cargo.lock is intentionally tracked for binary crates.
# Do NOT add Cargo.lock here.

# ── Environment & secrets ─────────────────────────────────────────
.env
.env.*
!.env.example

# ── SeaORM generated entities ─────────────────────────────────────
# Generated entities are tracked in this repository as canonical schema-derived code.
# Do not add src/infrastructure/database/entities/ to .gitignore.

# ── IDE & editor ──────────────────────────────────────────────────
.idea/
.vscode/
*.iml

# ── OS ────────────────────────────────────────────────────────────
.DS_Store
Thumbs.db

# ── Docker volumes (if bound locally) ────────────────────────────
pg_data/
```

> **`.env.example` is NOT ignored.** After creating `.gitignore`, create an `.env.example` file with placeholder values so other developers know what variables are required:
>
> ```env
> DATABASE_URL=postgres://tournament_user:tournament_pass@localhost:5432/tournament_db
> JWT_SECRET=replace_with_a_long_random_secret
> ```

### 0c — Commit the gitignore

```bash
git add .gitignore .env.example
git commit -m "chore: add gitignore and env example"
```

---

## Commit Map — Step by Step

After each step succeeds, run the exact `git` commands shown. Do not reword the commit message. Do not combine steps into a single commit.

---

### Phase 0 — Docker Compose

| Step                       | Success Condition                                                                            | Commit                                                                                  |
| -------------------------- | -------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| 0.1 — `docker-compose.yml` | File exists at project root                                                                  | `git add docker-compose.yml` → `git commit -m "chore: add docker compose for postgres"` |
| 0.2 — `.env` created       | File exists and is gitignored — confirm with `git status` that it does **not** appear staged | _(no commit — `.env` is gitignored)_                                                    |
| 0.3 — Container running    | `docker compose ps` shows `db` as running                                                    | _(no commit — runtime state, not a file change)_                                        |

---

### Phase 1 — Rust Project & Dependencies

| Step                            | Success Condition                    | Commit                                                                                  |
| ------------------------------- | ------------------------------------ | --------------------------------------------------------------------------------------- |
| 1.1 — Project init              | `src/main.rs` and `Cargo.toml` exist | `git add Cargo.toml src/main.rs` → `git commit -m "chore: init rust project"`           |
| 1.2 — Root `Cargo.toml` updated | `cargo check` passes                 | `git add Cargo.toml` → `git commit -m "chore(deps): add auth and utility dependencies"` |

> Step 1.3 (`migration/Cargo.toml`) is reference-only — do not modify it, do not commit it.

---

### Phase 2 — Project Directory Structure

| Step                                  | Success Condition                                 | Commit                                                                      |
| ------------------------------------- | ------------------------------------------------- | --------------------------------------------------------------------------- |
| 2.1 — Directory tree + `mod.rs` files | All placeholder files exist, `cargo check` passes | `git add src/` → `git commit -m "chore: scaffold project module structure"` |

---

### Phase 3 — Database Migrations

Each migration file gets its own commit when the file is created. The `migrate up` run and entity generation do not produce commits.

| Step                                      | Success Condition                                         | Commit                                                                                   |
| ----------------------------------------- | --------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| 3.1 — `sea-orm-cli` installed             | `sea-orm-cli --version` prints a version                  | _(no commit — global tool install)_                                                      |
| 3.3 — `roles` migration file created      | File exists in `migration/src/`                           | `git add migration/` → `git commit -m "feat(migration): add roles table with seed data"` |
| 3.4 — `users` migration file created      | File exists in `migration/src/`                           | `git add migration/` → `git commit -m "feat(migration): add users table"`                |
| 3.5 — `user_roles` migration file created | File exists in `migration/src/`                           | `git add migration/` → `git commit -m "feat(migration): add user_roles junction table"`  |
| 3.6 — Migrations run                      | `sea-orm-cli migrate status` shows all three as `Applied` | _(no commit — DB state, not a file change)_                                              |
| 3.7 — Entities generated                  | `src/infrastructure/database/entities/` populated         | `git add src/infrastructure/database/entities/` → `git commit -m "feat(infra): generate initial seaorm entities"` |

> **Why entities are committed:** They are generated artifacts, but this repository tracks them as canonical schema-derived code so builds and reviews use identical entity definitions. Regenerate them deliberately after schema changes instead of editing them by hand.

---

### Phase 4 — Configuration

| Step                  | Success Condition    | Commit                                                                                             |
| --------------------- | -------------------- | -------------------------------------------------------------------------------------------------- |
| 4.1 — `src/config.rs` | `cargo check` passes | `git add src/config.rs` → `git commit -m "feat(config): add AppConfig from environment variables"` |

---

### Phase 5 — Error Handling

| Step                 | Success Condition    | Commit                                                                                        |
| -------------------- | -------------------- | --------------------------------------------------------------------------------------------- |
| 5.1 — `src/error.rs` | `cargo check` passes | `git add src/error.rs` → `git commit -m "feat: add centralized AppError with typed variants"` |

---

### Phase 6 — Domain Layer

Each domain file is its own commit — the domain layer is the most stable layer and its history should be granular.

| Step                                               | Success Condition    | Commit                                                                                                        |
| -------------------------------------------------- | -------------------- | ------------------------------------------------------------------------------------------------------------- |
| 6.1 — `src/domain/models/user.rs`                  | `cargo check` passes | `git add src/domain/models/user.rs src/domain/models/mod.rs` → `git commit -m "feat(domain): add User model"` |
| 6.2 — `src/domain/models/role.rs`                  | `cargo check` passes | `git add src/domain/models/role.rs` → `git commit -m "feat(domain): add Role model"`                          |
| 6.3 — `src/domain/repositories/user_repository.rs` | `cargo check` passes | `git add src/domain/repositories/` → `git commit -m "feat(domain): add UserRepository trait"`                 |

---

### Phase 7 — Infrastructure Layer

| Step                                                       | Success Condition    | Commit                                                                                     |
| ---------------------------------------------------------- | -------------------- | ------------------------------------------------------------------------------------------ |
| 7.1 — `src/infrastructure/database/sea_user_repository.rs` | `cargo check` passes | `git add src/infrastructure/` → `git commit -m "feat(infra): implement SeaUserRepository"` |

---

### Phase 8 — Service Layer

| Step                            | Success Condition    | Commit                                                                                                                 |
| ------------------------------- | -------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| 8.1 — JWT Claims struct added   | `cargo check` passes | `git add src/services/auth_service.rs src/services/mod.rs` → `git commit -m "feat(service): add JWT Claims struct"`    |
| 8.2 — `AuthService` implemented | `cargo check` passes | `git add src/services/auth_service.rs` → `git commit -m "feat(service): implement AuthService with login and profile"` |

---

### Phase 9 — API Layer

| Step                                     | Success Condition    | Commit                                                                                           |
| ---------------------------------------- | -------------------- | ------------------------------------------------------------------------------------------------ |
| 9.1 — `src/api/dto/auth_dto.rs`          | `cargo check` passes | `git add src/api/dto/` → `git commit -m "feat(api): add auth DTOs"`                              |
| 9.2 — `src/api/middleware/auth.rs`       | `cargo check` passes | `git add src/api/middleware/` → `git commit -m "feat(api): add JWT authentication middleware"`   |
| 9.3 — `src/api/handlers/auth_handler.rs` | `cargo check` passes | `git add src/api/handlers/` → `git commit -m "feat(api): add login logout and profile handlers"` |
| 9.4 — `src/api/router.rs`                | `cargo check` passes | `git add src/api/router.rs src/api/mod.rs` → `git commit -m "feat(api): add auth routes"`        |

---

### Phase 10 — Application composition and startup

| Step                                      | Success Condition                     | Commit                                                                                     |
| ----------------------------------------- | ------------------------------------- | ------------------------------------------------------------------------------------------ |
| 10.1 — `src/app.rs` composition wired     | `cargo check` passes                  | `git add src/app.rs` → `git commit -m "feat: wire application dependency composition"`     |
| 10.2 — `src/main.rs` process startup wired | `cargo build` succeeds with no errors | `git add src/main.rs` → `git commit -m "feat: add application process startup"`            |

---

### Phase 11 — Verification

| Step                 | Success Condition                              | Action                                                                              |
| -------------------- | ---------------------------------------------- | ----------------------------------------------------------------------------------- |
| All smoke tests pass | All four curl checks return expected responses | `git tag -a v0.1.0 -m "auth endpoints complete"` then `git push origin main --tags` |

---

## Quick Reference — Types & Scopes

**Types:**

| Type       | When to use                                                                    |
| ---------- | ------------------------------------------------------------------------------ |
| `feat`     | New file that adds behavior — model, service, handler, migration, trait        |
| `chore`    | Tooling, config, deps, gitignore, docker, scaffolding with no runtime behavior |
| `fix`      | Correcting a wrong implementation found during verification                    |
| `refactor` | Moving or renaming code without changing behavior                              |
| `docs`     | Changes to `.md` files only                                                    |

**Scopes:**

| Scope         | Covers                               |
| ------------- | ------------------------------------ |
| `(migration)` | Files in `migration/src/`            |
| `(domain)`    | Files in `src/domain/`               |
| `(infra)`     | Files in `src/infrastructure/`       |
| `(service)`   | Files in `src/services/`             |
| `(api)`       | Files in `src/api/`                  |
| `(config)`    | `src/config.rs`                      |
| `(deps)`      | `Cargo.toml` dependency changes only |

---

## Common Mistakes to Avoid

- **Do not `git add .`** — always stage specific files. This prevents accidentally committing `.env`, `target/`, or generated entities.
- **Do not batch unrelated changes.** A `.gitignore` change and a `README.md` change are two separate commits. Each commit should have a single, focused purpose.
- **Do not amend a commit that has already been pushed.** If a fix is needed after a push, make a new `fix:` commit.
- **Do not commit if `cargo check` fails.** Fix the error first, then commit.
- **Do not skip the `.env.example` commit.** It is the only safe way to document required environment variables without exposing secrets.
- **Do commit deliberate entity regeneration diffs.** `src/infrastructure/database/entities/` is tracked canonical schema-derived code; do not hand-edit it, but do include regenerated output with the corresponding schema change.
