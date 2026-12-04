//! Current-user extractor.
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

use crate::{error::AppError, jwt::TokenError, models::User, state::AppState};

pub const USER_HEADER: &str = "x-user-id";

pub struct CurrentUser(pub User);

impl FromRequestParts<AppState> for CurrentUser {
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

        Ok(CurrentUser(user))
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
