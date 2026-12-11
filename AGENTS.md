# Repository Instructions for Agents

Use the current canonical documentation as starting context:

- [README.md](README.md) — setup, configuration, operations, and verification commands
- [docs/axum_project_architecture.md](docs/axum_project_architecture.md) — layered architecture rules
- [docs/adr/README.md](docs/adr/README.md) — architecture decision record process and index

## Architecture decision records

Before implementing or reviewing a change, consult the architectural-significance threshold in [docs/adr/README.md](docs/adr/README.md#when-an-adr-is-required). If the change crosses that threshold, the same pull request must include the ADR and index update. Never encode architectural decisions silently only in code, commits, or review comments. If unsure whether the threshold is crossed, ask rather than skipping the ADR.

## Review-driven conventions

- Participant-slot mutations that refresh denormalized match snapshots must perform the slot write and refresh in one database transaction while holding the match row lock; do not derive snapshots from a stale in-memory row across separate auto-commit statements. Reference implementations: `SeaMatchRepository::seed`, `SeaMatchRepository::unseed_slot`, and `SeaMatchRepository::reset` in `src/infrastructure/database/sea_match_repository.rs`.
- Multi-row match lifecycle writers must resolve their match-row lock set before locking and acquire those rows in ascending match-UUID order, normally through `lock_matches_in_order`; do not introduce operation-specific source-before-dependent lock ordering. Reference implementations: `persist_result_in_txn` in `src/infrastructure/database/match_lifecycle.rs`, `correct_score_inner` in `src/infrastructure/database/match_correction.rs`, and `SeaMatchRepository::reset` in `src/infrastructure/database/sea_match_repository.rs`.
- Schema documentation must use migration-owned physical table names (singular tables such as `phase`, `round`, `match`, `group_standing`, `second_place_ranking`, `player_registration`, and `prize_rank`) and attribute constraints to the enforcing object (checks versus unique indexes); do not reuse legacy plural names or assume SQL keyword/type facts without checking migrations and PostgreSQL. Reference implementation: `docs/database_schema.md` and the implementation-status sections in `docs/implementation_recap.md`.
- When the same optional request field has different validation or omission semantics across lifecycle endpoints, endpoint documentation must state those differences explicitly (whether the stored value is preserved, cleared, or defaulted). Reference implementation: the `shuttles_used` lifecycle payload entries in `docs/api_endpoints.md`.
- Decision-gate inventories and closeout summaries must enumerate the complete canonical gate set and mirror each gate's canonical status; when an ADR decides only an interim representation, the gate remains open and must still appear in recorded-gap summaries. Reference implementation: the decision-inputs table and recorded-gaps summary in `docs/regression_matrix.md`.
- Endpoint semantics that apply to both administrative and public list surfaces must be documented in the shared success-status and response-compatibility section of `docs/api_endpoints.md`, not only under one audience-specific response-shapes section. Reference implementation: the shared pagination clamp paragraph in `docs/api_endpoints.md`.
- Postman resource generators must preserve standalone append/update mode: load the existing collection when present and create the output directory plus a minimal collection skeleton when it is absent before adding variables or folders. Reference implementation: `load_or_create_collection` in `scripts/gen_postman_prize_configs.py`.
- Sea repositories that define an entity-to-domain `to_domain` helper must route every conversion for that entity through the helper instead of hand-rolling duplicate domain struct literals; adding or changing a mapped field should require updating the helper once. Reference implementation: `SeaUserRepository::to_domain` and its call sites in `src/infrastructure/database/sea_user_repository.rs`.
- Integration tests that use `TestDb` must call `test.cleanup().await` after assertions so disposable `badminton_test_*` schemas are dropped; pair every `TestDb::new*` constructor with explicit cleanup. Reference implementation: `tests/phase_second_place_slots_response.rs` and `TestDb::cleanup` in `tests/common/test_db.rs`.
