//! Login and password change.

use chrono::Utc;

use crate::{
    dto::{ChangePasswordInput, LoginInput, LoginResponse, MeDto},
    error::AppError,
    models::{normalize_email, User},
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
    let password_ok = password::verify_password_async(input.password, hash).await?;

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

/// Works with a temporary password too (that's the point). On success the user is free
/// to use the app: `must_change_password` goes back to false.
///
/// Rust note: `user` is taken by value (`User`, not `&User`): we modify it and save it,
/// and the caller has no further use for the old version.
pub async fn change_password(
    state: &AppState,
    mut user: User,
    input: ChangePasswordInput,
) -> Result<MeDto, AppError> {
    // Not a 401: the front logs out on any 401, and a typo shouldn't cost a re-login.
    let current_ok =
        password::verify_password_async(input.current_password.clone(), user.password_hash.clone())
            .await?;
    if !current_ok {
        return Err(AppError::BadRequest(
            "le mot de passe actuel est incorrect".into(),
        ));
    }
    password::validate_new_password(&input.new_password)?;
    if input.new_password == input.current_password {
        return Err(AppError::BadRequest(
            "le nouveau mot de passe doit être différent de l'actuel".into(),
        ));
    }

    user.password_hash = password::hash_password_async(input.new_password).await?;
    user.must_change_password = false;
    user.updated_at = Utc::now();
    if !state.users.update(&user).await? {
        // Deleted between the token check and now.
        return Err(AppError::Unauthorized);
    }
    users::me(state, &user).await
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
