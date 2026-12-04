# ADR-0003: Use forward-only explicit production migrations

## Status

accepted — 2026-12-04

## References

- GitHub issue: #46
- Pull request: the implementing pull request for #46
- Decision gate: DG-11, DG-23

## Context

Production schema changes include constraint tightening and data remediation whose safety depends on backup, preflight evidence, write quiescing, and rollback planning. Hidden migration-on-startup behavior would make those steps easy to bypass and could apply incompatible schema changes before an operator has verified the data or captured a restorable backup.

The project also needs a consistent answer for correcting migration mistakes while databases may already exist. Editing an already merged migration makes environments non-reproducible and can conceal differences between databases that did or did not apply the original version.

## Decision

Treat merged migrations as immutable. Schema corrections, constraint changes, and data corrections are expressed as new reviewable migrations; when a correction cannot be expressed safely in a migration, the manual remediation step must be documented and approved in the operational runbook before execution.

Production migrations are an explicit deployment step, not hidden application-startup behavior. The supported rollout backs up or snapshots first, starts and waits for healthy dependencies, quiesces application writes, inspects migration status, applies migrations fail-fast, verifies the resulting status, and only then starts the API and external nginx path. Rollback is likewise explicit: use a verified backup/snapshot or a deliberately chosen reversible down migration, never an automatic rollback that may destroy data.

## Consequences

Deployment requires an operator-controlled maintenance window and fails closed when migration inspection or execution fails. Migration authors must preserve merged migration history and write forward-only corrections. Operators have a clear point at which backup, data preflight, destructive-step approval, and verification occur, but deployments require more deliberate coordination than automatic startup migration would.

## Alternatives considered

- **Run migrations automatically when the API starts:** rejected because it hides ordering and failure behavior, is unsafe for constraint/data migrations, and does not provide a backup or write-quiescing boundary.
- **Edit pre-production migrations in place:** rejected because already-applied databases would diverge from fresh installations and migration history would no longer be reproducible.
- **Automatically reverse migrations on failure:** rejected because down migrations may be destructive or unverified; rollback must be an explicit operator decision.
