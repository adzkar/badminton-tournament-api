# ADR-0004: Represent billing credit in independent buckets

## Status

accepted — 2026-12-05

## References

- GitHub issue: #29
- Pull request: #68
- Decision gate: DG-09, DG-20

## Context

Billing endpoints previously disagreed about partial registration payments, allowed overpayment to become negative outstanding, presented the current date as a synthetic due date, and reused outstanding-field names in the community receipts summary for payment-count and payment-total values. Those behaviors made the public billing contract misleading even when the underlying ledger rows were correct.

DG-09 has not yet decided how credit is ultimately settled (refund, carry-forward, or application to other items), and DG-20 has not yet defined what a real due date means for outstanding billing items. The implementation still needs a conservative interim contract that reports partial payments and overpayment truthfully without silently choosing either settlement behavior or due-date semantics.

## Decision

Use one shared payment-calculation path for player outstanding, receipts, billing-summary, and community billing views. Positive `registration_fee` transactions pay the registration bucket; positive `shuttle_deposit` transactions and positive legacy `other` transactions pay the shuttle bucket. For each bucket:

```text
outstanding = max(required - paid, 0)
credit      = max(paid - required, 0)
```

Credit is represented explicitly and is never netted across the registration and shuttle buckets. Overall outstanding and overall credit are rollups of the independent bucket values, so a response can contain outstanding and credit at the same time. This is only the interim DG-09 representation: the API does not refund, carry forward, or settle credit automatically.

Outstanding item `due_date` is serialized explicitly as `null` until DG-20 defines real due-date semantics. The API must not synthesize the current date.

The community receipts response uses honest payment-specific summary fields (`players_with_payments` and `total_paid_amount`) rather than the misleading outstanding-field aliases. Removing those aliases is an intentional breaking response-field correction; HTTP status-code behavior is unchanged.

## Consequences

Clients can distinguish unpaid obligations from credit and can no longer mistake negative outstanding for a real balance or payment totals for outstanding totals. Clients that consumed the removed community receipts aliases must migrate to the payment-specific field names.

DG-09 remains open for credit-settlement behavior, and DG-20 remains open for real due-date semantics. A future change that refunds, carries forward, or applies credit, or that emits meaningful due dates, must record that product decision through the decision-gate/ADR process rather than encoding it silently in implementation.

## Alternatives considered

- **Net credit across buckets:** rejected because it would hide independent registration and shuttle obligations and would presuppose a DG-09 settlement behavior that has not been chosen.
- **Keep negative outstanding amounts:** rejected because negative outstanding hides credit inside a debt field and caused downstream paid/unpaid status ambiguity.
- **Omit `due_date` entirely:** rejected because explicit `null` preserves a stable response shape while making the absence of due-date semantics visible.
- **Retain the misleading receipts aliases:** rejected because the old names stated that payment counts and amounts were outstanding counts and amounts, which was incorrect even if some clients depended on them.
