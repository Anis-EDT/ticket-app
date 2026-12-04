//! Who is calling, and may they get in? Three extractors, from loosest to strictest:
//!
//! | Extractor     | Requires                                   | Used by                       |
//! |---------------|--------------------------------------------|-------------------------------|
//! | `AuthUser`    | valid token, active account                | /auth/me, /auth/change-password |
//! | `CurrentUser` | + password already changed (else 403 `PASSWORD_CHANGE_REQUIRED`) | every other protected route |
//! | `AdminUser`   | + role admin (else 403 `forbidden`)        | /users routes                 |
//!
//! A handler declares the level it needs just by its argument type, so "forgot to check"
//! means "used the wrong type", which is visible in the signature. The rules themselves
//! are in `permissions.rs`.
//!
//! `Authorization: Bearer <jwt>`: the token is verified (signature, expiry), then the user
//! is RELOADED from the database on every request, so a deactivation or a role change
//! takes effect immediately, without waiting for the token to expire.
//!
//! TEMPORARY (removed at step 5 of the auth work): requests WITHOUT an `Authorization`
//! header still fall back to the old dev header `X-User-Id`, so the current front-end
//! keeps working until it gets its login page. A request that sends a token never
//! falls back, even if the token is bad.
//!
//! Rust note: implementing `FromRequestParts` makes `CurrentUser` usable as a handler
//! argument. Axum runs this code before the handler; if it returns `Err`, the handler
//! never runs and the error becomes the response (here: 401).

use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts, HeaderValue},
};
use uuid::Uuid;

use crate::{error::AppError, jwt::TokenError, models::User, permissions, state::AppState};

pub const USER_HEADER: &str = "x-user-id";

/// Authenticated, even with a temporary password still to change.
pub struct AuthUser(pub User);

/// Authenticated AND free to use the app (no pending password change).
pub struct CurrentUser(pub User);

/// A `CurrentUser` who is also an admin.
pub struct AdminUser(pub User);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        // Reuse the looser extractor, then add one rule. `AuthUser(user)` in a `let`
        // destructures the tuple struct and moves the `User` out of it.
        let AuthUser(user) = AuthUser::from_request_parts(parts, state).await?;
        if permissions::must_change_password_first(&user) {
            return Err(AppError::PasswordChangeRequired);
        }
        Ok(CurrentUser(user))
    }
}

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let CurrentUser(user) = CurrentUser::from_request_parts(parts, state).await?;
        if !permissions::can_manage_users(&user) {
            return Err(AppError::Forbidden("réservé aux administrateurs".into()));
        }
        Ok(AdminUser(user))
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let user_id = match parts.headers.get(AUTHORIZATION) {
            Some(value) => {
                let token = bearer_token(value).ok_or(AppError::Unauthorized)?;
                let claims = state.jwt.verify(token).map_err(|e| match e {
                    TokenError::Expired => AppError::SessionExpired,
                    TokenError::Invalid => AppError::Unauthorized,
                })?;
                claims.sub
            }
            None => dev_header_user_id(parts)?,
        };

        let user = state
            .users
            .find_by_id(user_id)
            .await?
            // Deactivated (D10) or soft-deleted since the token was issued -> 401.
            .filter(|u| u.is_active)
            .ok_or(AppError::Unauthorized)?;

        Ok(AuthUser(user))
    }
}

/// `"Bearer abc.def.ghi"` -> `Some("abc.def.ghi")`. The scheme is case-insensitive (RFC 9110).
///
/// Rust note: the returned `&str` borrows from `value` (same lifetime, inferred by the
/// compiler), so no copy of the token is made.
fn bearer_token(value: &HeaderValue) -> Option<&str> {
    let (scheme, token) = value.to_str().ok()?.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

/// TEMPORARY dev fallback, see the module comment.
fn dev_header_user_id(parts: &Parts) -> Result<Uuid, AppError> {
    let raw = parts
        .headers
        .get(USER_HEADER)
        .and_then(|v| v.to_str().ok())
        .ok_or(AppError::Unauthorized)?;
    Uuid::parse_str(raw.trim()).map_err(|_| AppError::Unauthorized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_parsing() {
        let h = |s: &'static str| HeaderValue::from_static(s);
        assert_eq!(bearer_token(&h("Bearer abc")), Some("abc"));
        assert_eq!(bearer_token(&h("bearer abc")), Some("abc"));
        assert_eq!(bearer_token(&h("Basic abc")), None);
        assert_eq!(bearer_token(&h("Bearer ")), None);
        assert_eq!(bearer_token(&h("abc")), None);
    }
}
