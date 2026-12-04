//! Login.

use crate::{
    dto::{LoginInput, LoginResponse},
    error::AppError,
    models::normalize_email,
    password,
    services::users,
    state::AppState,
};

/// A valid argon2id hash (same parameters as real ones) of a random password nobody knows.
/// When the email is unknown we still verify against it, so an unknown email takes as
/// long to answer as a wrong password: response time doesn't reveal which emails exist.
const DUMMY_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$GHeWzOOt8FcT1Mw2WY3K3G0AFHspLbSGexpmz9Bb8Ow";

pub async fn login(state: &AppState, input: LoginInput) -> Result<LoginResponse, AppError> {
    let email = normalize_email(&input.email);
    let user = state.users.find_by_email(&email).await?;

    let hash = match &user {
        Some(u) => u.password_hash.clone(),
        None => DUMMY_HASH.to_string(),
    };
    let password_ok = verify_off_thread(input.password, hash).await?;

    // `match` with a guard: only "user found AND password correct" gets through.
    let user = match user {
        Some(u) if password_ok => u,
        _ => return Err(AppError::InvalidCredentials),
    };
    if !user.is_active {
        return Err(AppError::AccountDisabled);
    }

    let (token, expires_at) = state.jwt.issue(user.id, user.role)?;
    Ok(LoginResponse {
        token,
        expires_at,
        user: users::me(state, &user).await?,
    })
}

/// Argon2 takes tens of milliseconds of pure CPU. Running it directly in an async
/// function would block one of Tokio's few worker threads, delaying every other request
/// scheduled on it. `spawn_blocking` moves it to a thread pool meant for that.
///
/// Rust note: the closure runs on another thread, possibly after this function's borrows
/// are gone, so it must own its data (`move` + owned `String`s, not `&str`).
/// `.await` gives `Result<bool, JoinError>`; a JoinError only happens if the closure panicked.
pub(crate) async fn verify_off_thread(plain: String, hash: String) -> Result<bool, AppError> {
    tokio::task::spawn_blocking(move || password::verify_password(&plain, &hash))
        .await
        .map_err(|e| AppError::Internal(format!("password check panicked: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If it didn't parse, verification would return instantly and the timing
    /// protection would silently be gone.
    #[test]
    fn dummy_hash_is_a_valid_argon2id_phc_string() {
        let parsed = argon2::PasswordHash::new(DUMMY_HASH).unwrap();
        assert_eq!(parsed.algorithm.as_str(), "argon2id");
        assert!(!password::verify_password("", DUMMY_HASH));
    }
}
