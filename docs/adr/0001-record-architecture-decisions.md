# ADR-0001: Record architecture decisions

## Status

accepted — 2026-12-04

## References

- GitHub issue: #60
- Pull request: the implementing pull request for #60
- Decision gate: none

## Context

The production-readiness workstream defines numbered decision gates whose resolutions must be explicit rather than silently encoded in implementation details. Before this ADR framework, the only durable record of such a resolution was discussion text in a GitHub issue. That text is not versioned with the code it affects, is difficult to discover after the issue closes, and is not naturally visible to contributors or AI coding agents working in the repository.

The project needed a lightweight, reviewable mechanism that preserves decision rationale beside the code without moving design discussion or approval out of GitHub.

## Decision

Adopt lightweight Nygard-style architecture decision records (ADRs) in `docs/adr/`: one numbered Markdown file per decision, using the status/references/context/decision/consequences format and conventions defined in [the ADR index](README.md). GitHub issues remain the venue for discussion and sign-off; the committed ADR is the binding, versioned resolution and is linked back to the governing issue or decision gate. Changes that meet the architectural-significance threshold defined in the index must include the corresponding ADR in the same pull request.

This framework records only decisions made from this point forward unless a future issue explicitly backfills earlier decisions.

## Consequences

Decision rationale becomes versioned, reviewable, and discoverable from the repository and agent instruction surfaces. Pull requests that cross the ADR threshold carry a small additional documentation cost, and reviewers must check numbering, status, and index consistency because validation automation is deliberately deferred.

Future work may backfill earlier decision gates or add ADR validation automation, but neither is required for this framework to be useful.

## Alternatives considered

- **GitHub issues alone:** rejected because closed issue text is not versioned with the code and is not reliably visible while editing.
- **Large design documents:** rejected as too heavyweight for the small, frequent decisions this project needs to capture.
