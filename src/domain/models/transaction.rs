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

#[cfg(test)]
mod tests {
    use super::transaction_amount_sign_valid;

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
}
