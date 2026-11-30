//! Current-user extractor.
//!
//! PHASE 1 (dev only): the user is identified by the `X-User-Id` header.
//! There is no password and no session. Phase 3 replaces the body of
//! `from_request_parts` with a session lookup; handlers keep taking `CurrentUser`
//! and won't change.
//!
//! Rust note: implementing `FromRequestParts` makes `CurrentUser` usable as a handler
//! argument. Axum runs this code before the handler; if it returns `Err`, the handler
//! never runs and the error becomes the response (here: 401).

use axum::{extract::FromRequestParts, http::request::Parts};
use uuid::Uuid;

use crate::{error::AppError, models::User, state::AppState};

pub const USER_HEADER: &str = "x-user-id";

pub struct CurrentUser(pub User);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let raw = parts
            .headers
            .get(USER_HEADER)
            .and_then(|v| v.to_str().ok())
            .ok_or(AppError::Unauthorized)?;

        let id = Uuid::parse_str(raw.trim()).map_err(|_| AppError::Unauthorized)?;

        let user = state
            .users
            .find_by_id(id)
            .await?
            .filter(|u| u.is_active) // deactivated accounts can't use the app
            .ok_or(AppError::Unauthorized)?;

        Ok(CurrentUser(user))
    }
}
