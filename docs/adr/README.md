# Architecture Decision Records

This directory is the durable, versioned home for architectural decisions in this repository. GitHub issues remain the venue for discussion, review, and sign-off; the binding resolution is the ADR committed with the implementing change and linked back from the issue.

## Index

Update this table in the same pull request as any new ADR or ADR status change.

| ADR | Title | Status | Date | Related issue/gate |
| --- | --- | --- | --- | --- |
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | accepted | 2026-12-04 | #60 / — |
| [0002](0002-support-single-host-docker-deployment.md) | Support single-host Docker deployment | accepted | 2026-12-04 | #46 / DG-21 |
| [0003](0003-use-forward-only-explicit-production-migrations.md) | Use forward-only explicit production migrations | accepted | 2026-12-04 | #46 / DG-11, DG-23 |
| [0004](0004-represent-billing-credit-in-independent-buckets.md) | Represent billing credit in independent buckets | accepted | 2026-12-05 | #29 / DG-09, DG-20 |
| [0005](0005-preserve-http-200-success-compatibility.md) | Preserve HTTP 200 success compatibility in the unversioned API | accepted | 2026-12-05 | #45 / DG-22 |
| [0006](0006-use-stateless-jwts-with-fresh-authorization-state.md) | Use stateless JWTs with fresh per-request authorization state | accepted | 2026-12-06 | #1 / DG-12 |
| [0007](0007-rate-limit-auth-and-public-mutations.md) | Rate-limit authentication and public mutation endpoints with Redis | accepted | 2026-12-06 | #1, #44 / DG-13 |
| [0008](0008-bound-transaction-dates-to-server-utc.md) | Bound transaction dates to server UTC | accepted | 2026-12-06 | #27 / — |
| [0009](0009-use-playoff-phase-existence-for-runner-up-advancement.md) | Use playoff phase existence for runner-up advancement | accepted | 2026-12-06 | #25 / — |
| [0010](0010-materialize-match-participant-snapshots-at-assignment-writes.md) | Materialize match participant snapshots at assignment writes | accepted | 2026-12-06 | #26 / — |
| [0011](0011-keep-prize-placement-manual-and-derive-prize-money.md) | Keep prize placement manual and derive prize money and shuttle cost | accepted; amended by [ADR-0014](0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) (void rule) | 2026-12-07 | #26, #32 / DG-10, DG-18 |
| [0012](0012-bound-prize-ranks-by-rank-configuration-and-recompute-prize-money-on-read.md) | Bound prize ranks by rank configuration and recompute prize money on read | accepted; amended by [ADR-0014](0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) (deduction base) | 2026-12-07 | #32 / DG-10, DG-18 |
| [0013](0013-record-registration-public-surface-and-access-error-decisions.md) | Record registration, public-surface, and access-error decisions | accepted | 2026-12-09 | #1, #6 / DG-01, DG-02, DG-03 |
| [0014](0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) | Pay and void prize ranks against a refundable shuttle deposit | accepted | 2026-12-09 | #32 / DG-10, DG-18 |

## When an ADR is required

A change requires an ADR in the same pull request when it does any of the following:

- resolves or changes the interim invariant of a numbered decision gate (`DG-01` through `DG-23` or successors);
- introduces or makes breaking/policy-level changes to public API contracts: authentication/authorization or public-exposure rules, status-code or error-shape conventions, or breaking route/request/response changes (as opposed to routine bug fixes or additive fields following existing conventions);
- changes schema semantics (as opposed to additive schema mechanics): meaning of columns, constraints, or status/state-machine values;
- introduces or removes a runtime/infrastructure dependency, external service boundary, or integration (as opposed to minor dev/test utility crates);
- establishes a cross-cutting convention future code must follow.

If it is unclear whether a change crosses this threshold, ask in the issue or pull request rather than skipping the ADR.

## Conventions

### Files and numbering

- Copy [template.md](template.md) to `docs/adr/NNNN-kebab-case-title.md`, using the next unused sequential number and the heading `# ADR-NNNN: <Title>`.
- Numbers are permanently reserved once merged to `master`. Never reuse or renumber a merged ADR, even if it is later superseded, deprecated, or withdrawn.
- If two parallel open pull requests choose the same number, the later-merging pull request renumbers before merge.
- Keep records concise, typically under one page.

### Status lifecycle

- `proposed` — a standalone pre-implementation or RFC record still awaiting approval to implement.
- `accepted` — the decision is approved and binding. ADRs shipped with the implementing pull request use this status when merged.
- `superseded by ADR-NNNN` — the record is replaced by a newer ADR, which must also link back to the record it supersedes.
- `accepted; amended by ADR-NNNN (<section>)` — the record stays binding except for the named section, which a newer ADR replaces. The amending ADR names each replaced section and links back. Use it when only part of an accepted record changes.
- `deprecated` — the decision is no longer relevant and has no direct replacement, or a `proposed` record was withdrawn before acceptance.

### Immutability

Once an ADR is accepted, its decision body and rationale are immutable. Do not rewrite `Context`, `Decision`, `Consequences`, or `Alternatives considered` to change the historical decision. Correct or replace decisions through a new superseding ADR. Only `Status` metadata, bidirectional superseding or amending links, and this index may be updated in place for an accepted record.

### GitHub issue handoff

Decision-gate discussion and sign-off remain in the GitHub issue. When the implementing pull request is opened, link the ADR in the pull request; when the decision resolves a numbered gate or issue requirement, link the merged ADR back from the issue. Never encode a decision silently only in code, commit messages, or review comments.

### Writing a new ADR

1. Confirm the change crosses the threshold above.
2. Copy [template.md](template.md) using the next available number.
3. Fill in status, date, issue/PR references, and any applicable `DG-xx` gate.
4. Update the index table in the same pull request.
5. Link the ADR from the implementing pull request and, after merge, from the governing issue or gate.

ADR hygiene is currently review-enforced rather than CI-enforced. Automation for numbering, status values, or index synchronization is deliberately deferred until the record count grows.
