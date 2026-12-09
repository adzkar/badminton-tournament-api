# ADR-0011: Keep prize placement manual and derive prize money and shuttle cost

## Status

accepted — 2026-12-07; amended by [ADR-0014](0014-pay-and-void-prize-ranks-against-a-refundable-shuttle-deposit.md) — 2026-12-09 (DG-10 void rule: "Undoing a payout requires an explicit void that writes offsetting ledger rows")

## References

- GitHub issue: #26 (money automation: #32)
- Pull request: implementing PR for the #26 walkover and prize-review slice
- Decision gate: DG-10, DG-18
- Sign-off: [DG-10/DG-18 decision record](https://github.com/adzkar/badminton-tournament-api/issues/26#issuecomment-7487350007)

## Context

The documentation promised that final winners were written to prize ranks, but no code did so. Prize amounts and shuttle deductions were client input with no link to shuttle billing or the ledger, and walkovers hard-coded `shuttles_used = 0`.

## Decision

### DG-10: prize ranks

- Placement is manual: the admin chooses rank and pair. Completing a final or third-place match creates no prize rank.
- Prize amounts are configured per tournament per rank. The rank count varies by tournament, and a rank may hold more than one pair (joint third); each pair receives the full rank amount.
- `gross_amount` is calculated by the system from that configuration and is not admin-editable.
- `shuttle_deduction` is calculated by the system as the pair's unpaid shuttle balance from billing (sum over both players), capped at `gross_amount`. Raw usage is never used, because the shuttle deposit already pays for usage. It is not admin-editable.
- `net_amount = gross_amount - shuttle_deduction`.
- Unpaid prize ranks show live calculated values. A manual "mark as paid" action freezes them and, in one transaction, creates the ledger rows: a `prize_payout` of minus gross split between the two players, plus a shuttle payment of plus deduction against each player's own shuttle debt.
- Paid rows cannot be updated or deleted. Undoing a payout requires an explicit void that writes offsetting ledger rows.
- Correcting a final or third-place result does not change prize ranks. The manual prize-review signal is logged and returned in the correction response.

### DG-18: shuttle usage

- The walkover request accepts an optional non-negative `shuttles_used`. When omitted, the stored value is kept. Completion and correction also reject negative values.
- Shuttle usage cost stays derived: `SUM(shuttles_used) x shuttle_price` over `completed` and `walkover` matches. No usage ledger rows are created automatically, so corrections change billing on the next read.
- `shuttle_price` is the price per player per shuttle.
- Doubles only. Singles is deferred to a future issue.

### API compatibility (ADR-0005)

`POST` and `PUT /prize-ranks` will stop accepting client `gross_amount` and `shuttle_deduction`. This is a breaking request change in the unversioned API, recorded here as [ADR-0005](0005-preserve-http-200-success-compatibility.md) requires.

## Consequences

The money automation (per-rank configuration, calculated gross and deduction, mark as paid, locking, and void) and the request-contract change are implemented by #32. Until it lands, prize ranks keep today's manual `gross_amount` and `shuttle_deduction` input and are not linked to the ledger. This is interim behavior.

A walkover with no supplied and no stored count now has `shuttles_used = null` instead of `0`; billing treats both as zero. Admins must review prize ranks by hand when a correction asks for it.

## Alternatives considered

- **Automatic placement on final completion:** rejected in favor of admin choice, which also covers joint ranks and varying rank counts.
- **Automatic shuttle-usage ledger rows:** rejected; derived cost stays correct after corrections without reversal rows.
