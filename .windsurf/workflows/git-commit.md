---
description: Guide for making git commits following Conventional Commits specification and project-specific rules
---

# Git Commit Workflow

This workflow provides step-by-step guidance for making git commits that follow the Conventional Commits specification and project-specific rules defined in `docs/ai_git_guide.md`.

## Pre-commit Checklist

Before staging any files, you MUST:

1. **Verify the change works** - Run `cargo check` (or appropriate validation for the change type)
2. **Review staged files** - Run `git status` to ensure no secrets or generated files are being committed
3. **Confirm intentional staging** - Only stage specific files with `git add <file>`. NEVER use `git add .`

## Commit Message Format

Use the Conventional Commits format:

```
<type>(<optional scope>): <short description in lowercase>
```

### Types

| Type   | When to use                                                                    |
| ------ | ------------------------------------------------------------------------------ |
| `feat` | New file that adds behavior — model, service, handler, migration, trait        |
| `chore`| Tooling, config, deps, gitignore, docker, scaffolding with no runtime behavior |
| `refactor` | Moving or renaming code without changing behavior                              |
| `fix`  | Correcting a wrong implementation found during verification                    |
| `test` | Adding or updating tests                                                        |
| `docs` | Changes to `.md` files only                                                    |

### Scopes (optional but recommended)

| Scope         | Covers                               |
| ------------- | ------------------------------------ |
| `(migration)` | Files in `migration/src/`            |
| `(domain)`    | Files in `src/domain/`               |
| `(infra)`     | Files in `src/infrastructure/`       |
| `(service)`   | Files in `src/services/`             |
| `(api)`       | Files in `src/api/`                  |
| `(config)`    | `src/config.rs`                      |
| `(deps)`      | `Cargo.toml` dependency changes only |

### Rules

- **Description must be lowercase, imperative, no period** — `feat: add login handler` not `feat: Added Login Handler.`
- **One commit per meaningful step** — Every step that creates or modifies a file gets its own commit
- **Separate unrelated changes** — A `.gitignore` change and a `README.md` change should be two separate commits

## Validation Steps

Before committing, verify the following:

### Commit Message Format
- Follows `<type>(<scope>): <description>` pattern
- Type is one of: feat, chore, refactor, fix, test, docs
- Description is lowercase, imperative, no period

### Files to NEVER Commit
- `.env` or `.env.*` files (except `.env.example`)
- Files in `target/` or `migration/target/`
- IDE files: `.idea/`, `.vscode/`, `*.iml`
- OS files: `.DS_Store`, `Thumbs.db`
- Docker volumes: `pg_data/`
- Other local artifacts explicitly ignored by the repository, such as Python cache files under `scripts/__pycache__/`

`postman/api_collection.json` is tracked API documentation rather than an ignored artifact. Regenerate or update it deliberately and review the diff before committing it with related API documentation changes.

`src/infrastructure/database/entities/` is generated but tracked as canonical schema-derived code. Do not treat deliberate entity regeneration diffs as forbidden files; review and commit them together with the schema change that caused them.

### Build Verification
- `cargo check` must pass before committing
- Never commit a broken state

## Common Mistakes to Avoid

- **Do not use `git add .`** — Always stage specific files to prevent accidentally committing `.env`, `target/`, or ignored local artifacts
- **Do not batch unrelated changes** — Each commit should have a single, focused purpose
- **Do not amend a commit that has already been pushed** — If a fix is needed after a push, make a new `fix:` commit
- **Do not commit if `cargo check` fails** — Fix the error first, then commit
- **Do not skip the `.env.example` commit** — It is the only safe way to document required environment variables
- **Do not drop tracked entity diffs by reflex** — `src/infrastructure/database/entities/` is tracked; inspect regeneration diffs and commit intentional schema-derived changes with their migration

## Step-by-Step Process

1. **Verify the change works**
   ```bash
   cargo check
   # or appropriate validation for the change type
   ```

2. **Review files to be committed**
   ```bash
   git status
   ```

3. **Stage specific files**
   ```bash
   git add <file1> <file2>
   # NEVER use git add .
   ```

4. **Create commit with properly formatted message**
   ```bash
   git commit -m "feat(domain): add User model"
   ```

5. **Verify commit was created successfully**
   ```bash
   git log -1
   ```

## Examples

- `feat(domain): add User model`
- `chore: add gitignore and env example`
- `feat(migration): add roles table with seed data`
- `feat(api): add auth routes`
- `feat(service): implement AuthService with login and profile`
- `fix(service): correct JWT token expiration logic`
- `refactor(api): extract common validation logic`
- `chore(deps): add auth and utility dependencies`
- `docs: update API documentation`
- `test: add unit tests for UserRepository`
