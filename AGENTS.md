# Repository Instructions for Agents

Use the current canonical documentation as starting context:

- [README.md](README.md) — setup, configuration, operations, and verification commands
- [docs/axum_project_architecture.md](docs/axum_project_architecture.md) — layered architecture rules
- [docs/adr/README.md](docs/adr/README.md) — architecture decision record process and index

## Architecture decision records

Before implementing or reviewing a change, consult the architectural-significance threshold in [docs/adr/README.md](docs/adr/README.md#when-an-adr-is-required). If the change crosses that threshold, the same pull request must include the ADR and index update. Never encode architectural decisions silently only in code, commits, or review comments. If unsure whether the threshold is crossed, ask rather than skipping the ADR.
