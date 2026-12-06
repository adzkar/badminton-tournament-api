# ADR-0008: Bound transaction dates to server UTC

## Status

accepted — 2026-12-06

## References

- GitHub issue: #27
- Pull request: to be linked from the implementing pull request
- Decision gate: none

## Context

Transaction writes previously accepted arbitrary `transacted_at` dates. Because ledger ordering and running balances depend on that date, far-future rows can distort the ledger audit trail and are difficult to distinguish from data-entry mistakes.

A date-only API also crosses calendar boundaries before the server does for operators whose local time zone is ahead of UTC. Rejecting every future UTC date could therefore reject a legitimate local-current-date entry, while a one-calendar-day allowance separates that boundary case from far-future mistakes.

Tournament `started_at` and `ended_at` cannot define the validation window for this slice: registration and payment can legitimately happen before tournament start, and those tournament fields are nullable.

## Decision

Interpret `transacted_at` as a calendar date compared with the server's current UTC date. Accept any past or current date and at most the next calendar day. Reject dates two or more calendar days in the future with HTTP 400 and the domain error `TRANSACTION_INVALID_DATE`.

Create validates the submitted date. Update validates the effective date after applying the partial patch: when `transacted_at` is omitted, the stored date is part of the effective state and must also satisfy the rule. A pre-existing row with an invalid far-future date must correct `transacted_at` in the same update before any other field can be changed.

This rule does not enforce tournament `started_at`/`ended_at`, does not change DG-08 transaction-type semantics, and does not perform migration or data remediation.

## Consequences

Clients receive consistent HTTP 400 rejection for far-future transaction dates on create and update. Operators correcting affected legacy rows can still update them, but must include a valid `transacted_at` in that correction. Future tightening, loosening, or tournament-window validation is a separate public-contract decision.

## Alternatives considered

- **Reject every future date:** rejected because it would reject legitimate local-current-date entries for operators whose time zone is ahead of UTC.
- **Validate against the tournament window:** rejected because pre-tournament registration and payment are legitimate and the tournament date fields are nullable.
- **Validate only explicitly supplied update fields:** rejected because partial updates could indefinitely preserve invalid far-future effective dates.
