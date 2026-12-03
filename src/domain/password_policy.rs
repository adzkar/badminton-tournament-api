use crate::error::AppError;

/// Minimum number of Unicode characters required for newly set passwords.
pub const MIN_PASSWORD_LENGTH_CHARS: usize = 12;

/// Return whether a candidate password satisfies the baseline password policy.
///
/// Spaces are valid password characters, but a password made only of whitespace is not valid.
pub fn password_meets_minimum_policy(password: &str) -> bool {
    !password.trim().is_empty() && password.chars().count() >= MIN_PASSWORD_LENGTH_CHARS
}

/// Validate the baseline password policy without echoing the supplied password in errors.
pub fn validate_password_strength(password: &str) -> Result<(), AppError> {
    if !password_meets_minimum_policy(password) {
        return Err(AppError::BadRequest(format!(
            "Password must contain at least {MIN_PASSWORD_LENGTH_CHARS} characters and must not be whitespace-only"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_policy_enforces_character_minimum_and_rejects_whitespace() {
        assert!(validate_password_strength("12345678901").is_err());
        assert!(validate_password_strength("123456789012").is_ok());
        assert!(validate_password_strength("            ").is_err());
        assert!(validate_password_strength("").is_err());
        assert!(validate_password_strength("correct horse").is_ok());
    }

    #[test]
    fn password_policy_counts_unicode_characters() {
        assert!(validate_password_strength(&"é".repeat(12)).is_ok());
        assert!(validate_password_strength(&"é".repeat(11)).is_err());
    }
}
