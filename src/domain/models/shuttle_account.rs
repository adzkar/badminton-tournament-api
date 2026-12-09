use std::collections::HashMap;

/// Ledger type of shuttle deposits (money in).
pub const SHUTTLE_DEPOSIT_TYPE: i16 = 2;
/// Ledger type `other`; positive rows count as shuttle overflow payments.
pub const OVERFLOW_PAYMENT_TYPE: i16 = 5;

/// One player's shuttle position as billing reports it (ADR-0004).
///
/// Billing and the prize payout (ADR-0014) build it from the same live ledger
/// totals and billable shuttle counts, so both see the same `paid` and
/// `usage_cost`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShuttleAccount {
    pub deposit_paid: i64,
    pub overflow_payment: i64,
    pub usage_cost: i64,
}

impl ShuttleAccount {
    /// Build from positive live ledger totals by transaction type and the
    /// player's billable shuttle count (DG-18b: `shuttles × shuttle_price`).
    pub fn from_type_totals(
        type_totals: Option<&HashMap<i16, i64>>,
        shuttles_used: i64,
        shuttle_price: i64,
    ) -> Self {
        let amount_of = |transaction_type| {
            type_totals
                .and_then(|totals| totals.get(&transaction_type))
                .copied()
                .unwrap_or(0)
        };
        Self {
            deposit_paid: amount_of(SHUTTLE_DEPOSIT_TYPE),
            overflow_payment: amount_of(OVERFLOW_PAYMENT_TYPE),
            usage_cost: shuttles_used * shuttle_price,
        }
    }

    /// Shuttle money the player actually paid: deposits plus overflow payments.
    pub fn paid(self) -> i64 {
        self.deposit_paid + self.overflow_payment
    }

    /// Usage not yet covered by what the player paid. The deposit is
    /// refundable, so the tournament's fixed deposit is not part of it
    /// (ADR-0014).
    pub fn unsettled_usage(self) -> i64 {
        (self.usage_cost - self.paid()).max(0)
    }
}

#[cfg(test)]
mod tests {
    use super::ShuttleAccount;
    use std::collections::HashMap;

    #[test]
    fn paid_more_than_usage_leaves_nothing_unsettled() {
        let totals = HashMap::from([(2, 100_000)]);
        let account = ShuttleAccount::from_type_totals(Some(&totals), 4, 5_000);
        assert_eq!(20_000, account.usage_cost);
        assert_eq!(0, account.unsettled_usage());
    }

    #[test]
    fn paid_nothing_leaves_full_usage_unsettled() {
        let account = ShuttleAccount::from_type_totals(None, 6, 5_000);
        assert_eq!(30_000, account.unsettled_usage());
    }

    #[test]
    fn overflow_payments_count_as_paid_and_other_types_do_not() {
        let totals = HashMap::from([(1, 50_000), (2, 10_000), (5, 5_000)]);
        let account = ShuttleAccount::from_type_totals(Some(&totals), 6, 5_000);
        assert_eq!(15_000, account.paid());
        assert_eq!(15_000, account.unsettled_usage());
    }
}
