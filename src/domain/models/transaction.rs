use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Transaction {
    pub id: Uuid,
    pub tournament_id: Uuid,
    pub player_id: Uuid,
    pub transaction_type: i16,
    pub payment_method: String,
    pub amount: i32,
    pub notes: Option<String>,
    pub transacted_at: NaiveDate,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    /// Prize rank whose payout created this row (ADR-0014). Such rows are
    /// written and removed only by mark-as-paid and void.
    pub prize_rank_id: Option<Uuid>,
}

/// Return whether a non-zero ledger amount uses the documented sign for its transaction type.
///
/// Registration fees and shuttle deposits are money-in, refunds and prize payouts are
/// money-out, and legacy `other` rows may use either sign while DG-08 remains open.
pub fn transaction_amount_sign_valid(transaction_type: i16, amount: i32) -> bool {
    match transaction_type {
        1 | 2 => amount > 0,
        3 | 4 => amount < 0,
        5 => amount != 0,
        _ => false,
    }
}

/// Return whether a ledger date is no more than one calendar day after the server UTC date.
pub fn transaction_date_valid(transacted_at: NaiveDate, current_utc_date: NaiveDate) -> bool {
    transacted_at
        .signed_duration_since(current_utc_date)
        .num_days()
        <= 1
}

#[cfg(test)]
mod tests {
    use super::{transaction_amount_sign_valid, transaction_date_valid};
    use chrono::{Duration, NaiveDate};

    #[test]
    fn transaction_sign_rules_follow_the_legacy_type_semantics() {
        assert!(transaction_amount_sign_valid(1, 100));
        assert!(transaction_amount_sign_valid(2, 100));
        assert!(transaction_amount_sign_valid(3, -100));
        assert!(transaction_amount_sign_valid(4, -100));
        assert!(transaction_amount_sign_valid(5, 100));
        assert!(transaction_amount_sign_valid(5, -100));

        assert!(!transaction_amount_sign_valid(1, -100));
        assert!(!transaction_amount_sign_valid(2, -100));
        assert!(!transaction_amount_sign_valid(3, 100));
        assert!(!transaction_amount_sign_valid(4, 100));
        assert!(!transaction_amount_sign_valid(5, 0));
        assert!(!transaction_amount_sign_valid(99, 100));
    }

    #[test]
    fn transaction_date_rule_accepts_past_current_and_next_day_dates() {
        let current = NaiveDate::from_ymd_opt(2026, 1, 31).expect("valid date");

        assert!(transaction_date_valid(
            current - Duration::days(30),
            current
        ));
        assert!(transaction_date_valid(current, current));
        assert!(transaction_date_valid(current + Duration::days(1), current));
    }

    #[test]
    fn transaction_date_rule_rejects_dates_two_or_more_days_in_the_future() {
        let current = NaiveDate::from_ymd_opt(2026, 1, 31).expect("valid date");

        assert!(!transaction_date_valid(
            current + Duration::days(2),
            current
        ));
        assert!(!transaction_date_valid(
            current + Duration::days(30),
            current
        ));
    }
}
