# ADR-0012: Bound prize ranks by rank configuration and recompute prize money on read

## Status

accepted — 2026-12-07; amended by [ADR-0014](0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) — 2026-12-09 ("Unpaid shuttle balance" deduction base)

## References

- GitHub issue: #32
- Pull request: implementing PR for the #32 prize configuration and calculation slice
- Decision gate: DG-10, DG-18 (implements [ADR-0011](0011-keep-prize-placement-manual-and-derive-prize-money.md))

## Context

[ADR-0011](0011-keep-prize-placement-manual-and-derive-prize-money.md) decided that prize money is system-calculated: gross from a per-tournament, per-rank configuration, and the shuttle deduction from the pair's unpaid shuttle balance, capped at gross. A rank may hold more than one pair (joint third). It did not fix the configuration's shape, how the per-rank pair limit is enforced under concurrency, what "unpaid shuttle balance" means in billing terms, or whether calculated values are stored or recomputed.

## Decision

- **Configuration table.** `tournament_prize(tournament_id, rank, amount, max_pairs)` holds one live row per `(tournament_id, rank)` (`uq_tournament_prize_live_tournament_rank`), with checks `rank >= 1`, `amount >= 0`, `max_pairs >= 1`, plus the usual timestamps and soft delete. `max_pairs` defaults to `1`. Rank is the row's identity and cannot be updated: delete and recreate the row to move it. There is no upper bound on rank.
- **Rank bound under a lock.** `prize_rank.rank` stays non-unique. Prize-rank create, update, and restore take `SELECT ... FOR UPDATE` on the live configuration row for the target rank, then count live prize ranks at that rank and reject the write when the count already equals `max_pairs`. A rank without a live configuration is rejected. Configuration update and delete take the same row lock: lowering `max_pairs` below the live count, or deleting a rank that live prize ranks still hold, is rejected. Pair uniqueness stays enforced by `uq_prize_rank_live_tournament_pair`.
- **Unpaid shuttle balance.** The deduction base is the sum of both players' shuttle-bucket `outstanding` as billing computes it under [ADR-0004](0004-represent-billing-credit-in-independent-buckets.md): `max(shuttle_deposit + usage_cost - shuttle_paid, 0)` per player. Prize ranks call the same billing calculation; they do not reimplement it. One player's credit does not offset the partner's outstanding, consistent with ADR-0004's no-netting rule. The deduction is `min(that sum, gross)`.
- **Recompute on read.** Responses show live values for every row whose rank has a live configuration: the current configured amount and the current unpaid shuttle balance. The stored `gross_amount`, `shuttle_deduction`, and `net_amount` columns are a snapshot refreshed on every create, update, and restore. They always satisfy the existing amount checks. A row whose rank has no live configuration (legacy data, or a soft-deleted row) returns its stored snapshot.
- **Request contract.** `POST` and `PUT /prize-ranks` accept only `rank` and `pair_id`. Unknown fields, including `gross_amount` and `shuttle_deduction`, are rejected with `400` rather than ignored, so a client still sending amounts learns that they no longer apply.

## Consequences

Admins must configure a rank before placing a pair in it. A configured amount change, a shuttle payment, or a corrected `shuttles_used` changes the displayed prize money on the next read without touching `prize_rank` rows. Until the payout step exists, the stored snapshot can lag the displayed values. Nothing reads the snapshot for money decisions yet; the payout step must recompute under its own lock before freezing values.

Mark as paid, payout locking, and void (the rest of #32) are not part of this decision. The current transaction sign matrix (`ck_transaction_type_sign`: types 1 and 2 positive, types 3 and 4 negative) and the positive-only billing rule leave no way to express ADR-0011's "void writes offsetting ledger rows" without a schema-semantics decision. That step needs its own ADR.

## Alternatives considered

- **Database-only rank bound (trigger or exclusion constraint):** rejected. A configured, mutable limit per rank needs a cross-table check. A row lock on the configuration is simpler and serializes exactly the writers that matter.
- **Store-only values, refreshed on write:** rejected. Values would go stale whenever a payment or match correction changed the shuttle balance, which contradicts ADR-0011's "unpaid ranks show live values".
- **Silently ignore client amounts:** rejected. Old clients would believe their amounts were applied.
