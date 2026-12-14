//! Passwords of the created databases.

use dbee_core::{Error, Result};
use secrecy::{ExposeSecret, SecretString};
use uuid::Uuid;

use crate::Engine;

const MAX_LENGTH: usize = 128;

/// A random password of 32 hexadecimal digits, safe to paste anywhere.
pub fn generate_password() -> SecretString {
    // A version 4 UUID is 122 bits from the random source of the system.
    Uuid::new_v4().simple().to_string().into()
}

/// Checks a password typed by the user for a database of `engine`.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`], which does not quote the password, if it is
/// empty, too long, or has characters that are control ones or that the image of
/// `engine` cannot take.
pub fn check_password(engine: Engine, password: &SecretString) -> Result<()> {
    let password = password.expose_secret();
    let problem = if password.is_empty() {
        "a password is required"
    } else if password.len() > MAX_LENGTH {
        "the password is longer than 128 bytes"
    } else if password.chars().any(char::is_control) {
        "the password cannot have control characters"
    } else if engine == Engine::Mysql && password.contains(['\'', '"', '\\']) {
        // The official image pastes it unescaped into SQL and into a client file.
        "a MySQL password cannot have quotes or backslashes"
    } else {
        return Ok(());
    };
    Err(Error::InvalidInput {
        message: problem.into(),
    })
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::{check_password, generate_password};
    use crate::Engine;

    #[test]
    fn generated_passwords_differ_and_are_accepted() {
        let (first, second) = (generate_password(), generate_password());
        assert_ne!(first.expose_secret(), second.expose_secret());
        assert!(check_password(Engine::Mysql, &first).is_ok());
    }

    #[test]
    fn unusable_passwords_are_rejected_without_quoting_them() {
        for bad in ["", "hunter2\nx", &"hunter2".repeat(20)] {
            let error = check_password(Engine::Postgres, &bad.into()).unwrap_err();
            assert!(!error.to_string().contains("hunter2"));
        }
    }

    #[test]
    fn only_mysql_refuses_quotes_and_backslashes() {
        for password in ["a'b", "a\"b", r"a\b"] {
            assert!(check_password(Engine::Mysql, &password.into()).is_err());
            assert!(check_password(Engine::Redis, &password.into()).is_ok());
        }
    }
}
