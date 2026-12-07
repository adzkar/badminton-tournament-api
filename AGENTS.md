# Repository Instructions for Agents

Use the current canonical documentation as starting context:

- [README.md](README.md) — setup, configuration, operations, and verification commands
- [docs/axum_project_architecture.md](docs/axum_project_architecture.md) — layered architecture rules
- [docs/adr/README.md](docs/adr/README.md) — architecture decision record process and index

## Architecture decision records

Before implementing or reviewing a change, consult the architectural-significance threshold in [docs/adr/README.md](docs/adr/README.md#when-an-adr-is-required). If the change crosses that threshold, the same pull request must include the ADR and index update. Never encode architectural decisions silently only in code, commits, or review comments. If unsure whether the threshold is crossed, ask rather than skipping the ADR.

## Review-driven conventions

- Participant-slot mutations that refresh denormalized match snapshots must perform the slot write and refresh in one database transaction while holding the match row lock. Reference implementations: `SeaMatchRepository::seed`, `SeaMatchRepository::unseed_slot`, and `clear_loser_from_resolved_third_place` in `src/infrastructure/database/sea_match_repository.rs`.

## Review-driven implementation conventions

- When a database mutation writes a row and then derives or denormalizes additional columns from that row, keep the row write and derivation in one caller-owned transaction, or re-read the current row inside the derivation. Do not derive from a stale in-memory row across separate auto-commit statements. Reference implementation: `SeaMatchRepository::seed` and `SeaMatchRepository::unseed_slot` in `src/infrastructure/database/sea_match_repository.rs`.
