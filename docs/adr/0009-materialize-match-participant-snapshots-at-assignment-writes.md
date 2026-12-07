# ADR-0009: Materialize match participant snapshots at assignment writes

## Status

accepted — 2026-12-06

## References

- GitHub issue: #26
- Pull request: implementing PR for the #26 denormalized-response slice
- Decision gate: —

## Context

The `match` table stores player and community IDs for both participant slots so common match filters avoid joining through `player_pairs` and `players`. Before this decision, the columns were neither clearly immutable historical snapshots nor consistently derived values. They were refreshed after some participant writes, mutation responses could return the pre-refresh row, and a later refresh silently wrote nulls when the assigned pair or player had been soft-deleted.

Pair composition can change independently of a match. Recomputing these columns on every read would make them live derived values and would erase evidence of who was assigned to a completed match. Never refreshing them would leave bracket advancement and correction writes stale. The system therefore needs an explicit materialization boundary.

## Decision

Treat match player/community denormalized columns as materialized assignment snapshots, not live derived values.

The snapshots are refreshed as a write side effect when a participant slot is written: match creation with initial pairs, seeding or reseeding, unseeding, winner advancement into a downstream slot, third-place routing or clearing, and correction-driven reversal/reapplication. Refreshing one slot may rewrite the row's other snapshot columns to the current stored pair/player rows because refresh is row-local. Starting or completing a match does not itself refresh snapshots because it does not change participant slots.

The snapshots are not recomputed on reads and are not automatically recomputed when pair composition or related player/community rows change independently. Soft-deleting a pair or player does not erase an existing assignment snapshot; refresh intentionally reads the stored pair/player rows regardless of their soft-delete markers. Clearing a participant slot is the operation that clears that slot's snapshot columns.

Mutation paths that change participant slots must build their returned match from the post-refresh row rather than a row captured before the refresh.

## Consequences

Match filtering remains inexpensive and API mutation responses reflect persisted participant state. Historical assignment evidence survives later soft deletes, while independent pair-composition edits do not silently rewrite existing match rows. Those edits become visible in a match's snapshots only after a later participant-write refresh; operators must reseed or otherwise correct the match when they need an immediate update.

The row-local refresh is intentionally conservative and simple. It does not attempt to version pair composition or prove which assignment write first produced a snapshot. If immutable point-in-time participant versions are needed later, that requires explicit versioning schema and a superseding ADR.

## Alternatives considered

- **Treat the columns as live derived values:** rejected because independent pair/player changes would rewrite the meaning of existing matches and because soft deletion could erase useful historical filtering evidence.
- **Never refresh after initial seeding:** rejected because bracket advancement, unseeding, and correction reversal would leave persisted slots and filter columns inconsistent.
- **Version participant assignments immutably:** rejected as unnecessary schema complexity for this correctness slice.
