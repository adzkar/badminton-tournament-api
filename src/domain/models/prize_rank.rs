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
    pub paid_at: Option<DateTime<Utc>>,
    pub paid_by: Option<Uuid>,
    pub voided_at: Option<DateTime<Utc>>,
    pub voided_by: Option<Uuid>,
}

impl PrizeRank {
    /// A paid row is locked: its stored amounts are the frozen payout.
    pub fn is_paid(&self) -> bool {
        self.paid_at.is_some()
    }

    pub fn stored_amounts(&self) -> PrizeAmounts {
        PrizeAmounts {
            gross_amount: self.gross_amount,
            shuttle_deduction: self.shuttle_deduction,
            net_amount: self.net_amount,
        }
    }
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
    /// unsettled shuttle usage (sum of both players' `max(usage - paid, 0)`,
    /// ADR-0014).
    ///
    /// The deduction is capped at the gross amount, so every component is
    /// non-negative and `net = gross - deduction` always holds.
    pub fn calculate(configured_amount: i32, pair_unsettled_usage: i64) -> Self {
        let gross_amount = configured_amount.max(0);
        let shuttle_deduction = pair_unsettled_usage.clamp(0, i64::from(gross_amount)) as i32;
        Self {
            gross_amount,
            shuttle_deduction,
            net_amount: gross_amount - shuttle_deduction,
        }
    }
}

/// Ledger rows of one prize payout, per player of the pair (ADR-0014).
///
/// `payout` amounts are positive here and written as negative `prize_payout`
/// rows; `deduction` amounts are written as positive shuttle-deposit rows.
/// Zero amounts produce no row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrizePayoutPlan {
    pub amounts: PrizeAmounts,
    pub player1_payout: i32,
    pub player2_payout: i32,
    pub player1_deduction: i32,
    pub player2_deduction: i32,
}

impl PrizePayoutPlan {
    /// Split gross across the pair (player 2 gets the floor half, player 1 the
    /// remainder) and charge each player their own unsettled usage. When the
    /// pair's usage exceeds gross, the capped deduction is split in proportion
    /// to each player's usage: player 2 gets the floor share, player 1 the rest.
    pub fn new(configured_amount: i32, player1_unsettled: i64, player2_unsettled: i64) -> Self {
        let player1_unsettled = player1_unsettled.max(0);
        let player2_unsettled = player2_unsettled.max(0);
        let amounts =
            PrizeAmounts::calculate(configured_amount, player1_unsettled + player2_unsettled);
        let gross = amounts.gross_amount;
        let player2_payout = gross / 2;
        let deduction = i64::from(amounts.shuttle_deduction);
        let total_unsettled = player1_unsettled + player2_unsettled;
        let player2_deduction = if total_unsettled <= deduction {
            player2_unsettled
        } else {
            (i128::from(deduction) * i128::from(player2_unsettled) / i128::from(total_unsettled))
                as i64
        } as i32;
        Self {
            amounts,
            player1_payout: gross - player2_payout,
            player2_payout,
            player1_deduction: amounts.shuttle_deduction - player2_deduction,
            player2_deduction,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PrizeAmounts, PrizePayoutPlan};

    #[test]
    fn payout_splits_gross_with_the_remainder_to_player1() {
        let plan = PrizePayoutPlan::new(100_001, 0, 0);
        assert_eq!((50_001, 50_000), (plan.player1_payout, plan.player2_payout));
        assert_eq!((0, 0), (plan.player1_deduction, plan.player2_deduction));
    }

    #[test]
    fn each_player_is_charged_only_their_own_usage() {
        let plan = PrizePayoutPlan::new(100_000, 0, 30_000);
        assert_eq!(
            (0, 30_000),
            (plan.player1_deduction, plan.player2_deduction)
        );
        assert_eq!(70_000, plan.amounts.net_amount);
    }

    #[test]
    fn capped_deduction_is_split_in_proportion_with_the_remainder_to_player1() {
        let plan = PrizePayoutPlan::new(10_000, 10_000, 20_001);
        assert_eq!(10_000, plan.amounts.shuttle_deduction);
        assert_eq!(6_666, plan.player2_deduction);
        assert_eq!(3_334, plan.player1_deduction);
        assert_eq!(0, plan.amounts.net_amount);
    }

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
