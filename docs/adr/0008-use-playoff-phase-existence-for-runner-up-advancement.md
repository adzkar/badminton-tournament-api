# ADR-0008: Use playoff phase existence for runner-up advancement

## Status

accepted — 2026-12-06

## References

- GitHub issue: #25
- Pull request: implementing PR for #25
- Decision gate: —

## Context

Second-place ranking generation ranks group runner-ups and records how each runner-up advances. The knockout phase stores `second_place_slots`, which is the number of runner-ups advancing directly to knockout. The schema and API also support a separate `playoff` phase, and tournament documentation describes the applicable phase rows as the tournament format declaration.

Before this decision, generation assigned only `direct_knockout` or `eliminated` even though `playoff` was an allowed persisted value. The schema has no `playoff_slots` count, no validated playoff bracket capacity, and no automatic linkage between ranking rows and concrete playoff match slots. Deriving a numeric cutoff from generated playoff matches would be unreliable because playoff seeding is manual, bracket shape validation is limited, and rankings may be generated before the playoff bracket is fully seeded.

## Decision

Use the existence of at least one active playoff phase as the boolean declaration that the tournament has a runner-up playoff pathway.

For each generated second-place ranking:

- ranks up to and including the knockout phase's `second_place_slots` are `direct_knockout`;
- when an active playoff phase exists, every lower-ranked runner-up is `playoff`;
- when no active playoff phase exists, every lower-ranked runner-up is `eliminated`.

`playoff` means eligibility for the playoff pathway. It does not mean that the pair has already been assigned to a concrete playoff match slot; playoff seeding remains manual. Multiple active playoff phases do not change the boolean decision, and validating that malformed tournament format is outside this decision.

## Consequences

Second-place generation is deterministic and uses all persisted advancement values without adding schema surface area. Tournaments without a playoff phase retain the existing direct-versus-eliminated behavior. In tournaments with a playoff phase, runner-ups are not marked `eliminated` merely because they rank below the direct-cutoff line; if a future format needs only some of those runner-ups to enter playoff, an explicit numeric playoff-slot model and a superseding ADR are required.

Operators must treat creating an active playoff phase as a tournament-format declaration. Because advancement is not concrete match allocation, bracket generation and seeding remain responsible for placing eligible pairs consistently with the generated rankings.

## Alternatives considered

- **Add an explicit `playoff_slots` count now:** rejected for this correctness slice because it requires new schema semantics, API input, validation, and migration design beyond the existing data model.
- **Derive playoff capacity from generated playoff matches:** rejected because bracket capacity is not a reliable semantic boundary under manual seeding, possible byes, and incomplete bracket setup.
- **Keep `playoff` reserved and never emitted:** rejected because it leaves an allowed persisted/domain value permanently unusable even when the tournament format explicitly includes a playoff phase.
