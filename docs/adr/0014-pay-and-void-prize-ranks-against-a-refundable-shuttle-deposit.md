# ADR-0014: Pay and void prize ranks against a refundable shuttle deposit

## Status

accepted — 2026-12-09

## References

- GitHub issue: #32 (umbrella #4; follow-up #96)
- Pull request: implementing PR for the #32 L3 mark-as-paid, lock, and void slice
- Decision gate: DG-10, DG-18; explicitly defers DG-08, DG-09, DG-20
- Sign-off: [#32 L3 decision record](https://github.com/adzkar/badminton-tournament-api/issues/32#issuecomment-7534104563)
- Amends: [ADR-0011](0011-keep-prize-placement-manual-and-derive-prize-money.md) (void rule), [ADR-0012](0012-bound-prize-ranks-by-rank-configuration-and-recompute-prize-money-on-read.md) (deduction base)

## Context

ADR-0011 decided that "mark as paid" freezes prize money and writes ledger rows, and that a void writes offsetting rows. ADR-0012 defined the shuttle deduction as each player's billing shuttle-bucket `outstanding`, `max(shuttle_deposit + usage_cost - shuttle_paid, 0)`, and noted that the sign matrix (`ck_transaction_type_sign`) cannot express offsetting rows.

In practice the shuttle deposit is a refundable guarantee, not a fee. Players deposit different amounts and some deposit nothing, so the tournament's fixed `shuttle_deposit` misstates what a player owes for shuttles. Charging it through the prize would keep a refundable deposit.

## Decision

### Deduction base (replaces ADR-0012's "Unpaid shuttle balance")

- Per player: `max(usage_cost - shuttle_paid, 0)`. `usage_cost` and `shuttle_paid` (positive type-2 shuttle deposits plus type-5 overflow payments) are the same per-player values billing reports. The tournament's fixed `shuttle_deposit` is not used.
- Pair deduction = player 1 + player 2, capped at `gross_amount`. One partner's surplus never offsets the other partner (ADR-0004). Operating practice: record a deposit paid jointly by a pair split across both players (for example 100k as 50k + 50k).
- The prize deduction deliberately differs from billing's `required`/`outstanding` figure, which still adds the fixed tournament deposit to usage, until #96 resolves billing. Refunding an unused deposit stays manual (DG-09).

### Mark as paid

- `POST /tournaments/{tournament_id}/prize-ranks/{id}/mark-paid` with a required `payment_method` (`cash` or `transfer`). In one database transaction it locks the `prize_rank` row (`FOR UPDATE`) and the rank configuration row, then recomputes gross, deduction, and net from in-transaction reads. It freezes those values in the row and records `paid_at`/`paid_by`.
- It writes ledger rows linked through a new nullable `transaction.prize_rank_id` (same-tournament composite foreign key):
  - `prize_payout` (type 4, negative) totalling `-gross`: player 2 receives `floor(gross / 2)`, player 1 the remainder.
  - One positive type-2 row per player for that player's own deduction. When the cap applies, player 2's share is `floor(gross × d2 / (d1 + d2))` and player 1 receives the rest.
  - Zero amounts produce no row, as `ck_transaction_amount_nonzero` requires.
- Ledger cash out is therefore `gross - deduction = net`. A second mark-paid, or any concurrent one, is rejected with `409`; the row lock lets exactly one succeed.

### Locking

A paid row rejects `PUT`, `DELETE`, and restore with `409`. Reads return the frozen snapshot for paid rows, so configuration changes and new payments do not move them. Ledger rows linked to a prize rank cannot be updated, deleted, or restored individually.

### Void (replaces ADR-0011's "explicit void that writes offsetting ledger rows")

- `POST /tournaments/{tournament_id}/prize-ranks/{id}/void-payout` locks the row, soft-deletes every live ledger row linked to it, clears `paid_at`/`paid_by`, and records `voided_at`/`voided_by`. Values go live again. Billing and the running balance drop the soft-deleted rows; `include_deleted` still lists them.
- Restoring a linked row one by one is always rejected, so voided rows never count twice. Marking the rank as paid again writes fresh rows.

### Decision gates

DG-08 (type-5 normalization), DG-09 (credit settlement and deposit refunds), and DG-20 (billing due dates) are explicitly deferred: none blocks prize payouts, and their interim contracts (legacy type-5 semantics and ADR-0004) remain in force. #96 owns the billing "required deposit" question.

### ADR process

An accepted ADR replaced only in part takes the status `accepted; amended by ADR-NNNN (<section>)`. The amending ADR names each replaced section. ADR-0011 and ADR-0012 take this status.

## Consequences

Admins see the same prize deduction before and after payout, and a player who deposited more than they used keeps the surplus to be refunded manually. Billing's `required` and `outstanding` figures can still show the fixed deposit as owed after a payout; the shuttle breakdown's `usage_cost` against `paid` shows that usage is settled.

A prize rank must be voided before its placement can change. Soft-deleting payout rows departs from append-only bookkeeping, but `include_deleted` and `voided_at`/`voided_by` keep an audit trail.

## Alternatives considered

- **Offsetting void rows:** rejected; type 4 must be negative and type 2 positive, so an exact reversal needs new types or a sign-matrix change.
- **Keep ADR-0012's deposit + usage base:** rejected; it charges a refundable deposit through the prize.
- **Store transaction ids on `prize_rank`:** rejected in favour of `transaction.prize_rank_id`, which keeps voided rows linked after a new payment so the restore guard still applies.
