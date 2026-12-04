//! Password hashing and rules.
//!
//! Crate choice: `argon2` (RustCrypto, pure Rust, argon2id by default) over `rust-argon2`
//! (older API, less maintained). It produces PHC strings like
//! `$argon2id$v=19$m=19456,t=2,p=1$<salt>$<hash>`: algorithm, parameters and salt are
//! stored inside the string, so verifying needs nothing else.
//!
//! Rust note: hashing is deliberately slow CPU work (tens of milliseconds). Inside an async
//! handler it would block one of Tokio's worker threads, so request handlers use the
//! `*_async` versions below, which run it through `tokio::task::spawn_blocking`.

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};

use crate::error::AppError;

pub const MIN_PASSWORD_LEN: usize = 8;

/// Hashes with argon2id and a fresh random salt (OsRng = the OS's secure generator).
pub fn hash_password(plain: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    // `Argon2::default()` = argon2id, version 0x13, OWASP-recommended parameters.
    Argon2::default()
        .hash_password(plain.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| AppError::Internal(format!("password hashing failed: {e}")))
}

/// `false` for a wrong password AND for a malformed stored hash: either way, no login.
pub fn verify_password(plain: &str, stored_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored_hash) else {
        tracing::error!("stored password hash is not a valid PHC string");
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .is_ok()
}

/// `hash_password` on Tokio's blocking thread pool, for request handlers.
///
/// Rust note: the closure runs on another thread, possibly after the caller's borrows are
/// gone, so it must own its data (`move` + an owned `String`, not a `&str`).
/// `.await` gives `Result<_, JoinError>`; a JoinError only happens if the closure panicked.
/// Here the closure itself returns a `Result`, so we get `Result<Result<String, AppError>,
/// JoinError>`: the trailing `?` handles the outer one, the inner one is returned as is.
pub async fn hash_password_async(plain: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || hash_password(&plain))
        .await
        .map_err(|e| AppError::Internal(format!("password hashing panicked: {e}")))?
}

/// `verify_password` on Tokio's blocking thread pool, for request handlers.
pub async fn verify_password_async(plain: String, stored_hash: String) -> Result<bool, AppError> {
    tokio::task::spawn_blocking(move || verify_password(&plain, &stored_hash))
        .await
        .map_err(|e| AppError::Internal(format!("password check panicked: {e}")))
}

/// Rule from the spec: 8 characters minimum. Counted in characters, not bytes
/// (`len()` on a `String` counts UTF-8 bytes: "é" is 2).
pub fn validate_new_password(plain: &str) -> Result<(), AppError> {
    if plain.chars().count() < MIN_PASSWORD_LEN {
        return Err(AppError::BadRequest(format!(
            "le mot de passe doit contenir au moins {MIN_PASSWORD_LEN} caractères"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_argon2id_salted_and_verifies() {
        let a = hash_password("motdepasse").unwrap();
        let b = hash_password("motdepasse").unwrap();
        assert!(a.starts_with("$argon2id$"));
        assert_ne!(a, b, "a new salt each time");
        assert!(verify_password("motdepasse", &a));
        assert!(!verify_password("mauvais!!", &a));
        assert!(!verify_password("motdepasse", "not-a-hash"));
    }

    #[test]
    fn minimum_length_counts_characters() {
        assert!(validate_new_password("1234567").is_err());
        assert!(validate_new_password("12345678").is_ok());
        assert!(validate_new_password("ééééééé").is_err()); // 7 chars, 14 bytes
    }
}
