use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PrizeRank {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub rank: i32,
    pub pair_id: Uuid,
    pub gross_amount: i32,
    pub shuttle_deduction: i32,
    pub net_amount: i32,
    pub created_at: DateTime<Utc>,
    // TODO: Field is used in infrastructure layer mapping (sea_prize_rank_repository.rs) but not directly in domain model
    #[allow(dead_code)]
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// System-calculated prize money for one pair (ADR-0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrizeAmounts {
    pub gross_amount: i32,
    pub shuttle_deduction: i32,
    pub net_amount: i32,
}

impl PrizeAmounts {
    /// Derive prize money from the configured rank amount and the pair's
    /// unpaid shuttle balance (sum of both players' shuttle-bucket outstanding).
    ///
    /// The deduction is capped at the gross amount, so every component is
    /// non-negative and `net = gross - deduction` always holds.
    pub fn calculate(configured_amount: i32, pair_shuttle_outstanding: i64) -> Self {
        let gross_amount = configured_amount.max(0);
        let shuttle_deduction = pair_shuttle_outstanding.clamp(0, i64::from(gross_amount)) as i32;
        Self {
            gross_amount,
            shuttle_deduction,
            net_amount: gross_amount - shuttle_deduction,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PrizeAmounts;

    #[test]
    fn deduction_is_unpaid_shuttle_balance_below_gross() {
        let amounts = PrizeAmounts::calculate(500_000, 30_000);
        assert_eq!(
            amounts,
            PrizeAmounts {
                gross_amount: 500_000,
                shuttle_deduction: 30_000,
                net_amount: 470_000,
            }
        );
    }

    #[test]
    fn deduction_is_capped_at_gross() {
        let amounts = PrizeAmounts::calculate(100_000, 250_000);
        assert_eq!(amounts.shuttle_deduction, 100_000);
        assert_eq!(amounts.net_amount, 0);
    }

    #[test]
    fn no_outstanding_means_no_deduction() {
        let amounts = PrizeAmounts::calculate(100_000, 0);
        assert_eq!(amounts.shuttle_deduction, 0);
        assert_eq!(amounts.net_amount, 100_000);
    }
}
