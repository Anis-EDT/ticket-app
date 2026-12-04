//! /api/v1/auth/*: login (public) and the current user.

use axum::extract::State;

use crate::{
    auth::AuthUser,
    dto::{ChangePasswordInput, LoginInput, LoginResponse, MeDto},
    error::AppError,
    extract::AppJson,
    services,
    state::AppState,
};

/// Public: the only route that works without a token.
pub async fn login(
    State(state): State<AppState>,
    AppJson(input): AppJson<LoginInput>,
) -> Result<AppJson<LoginResponse>, AppError> {
    Ok(AppJson(services::auth::login(&state, input).await?))
}

/// `AuthUser`, not `CurrentUser`: allowed while a password change is pending, so the
/// front can see `must_change_password: true` and show the change form.
pub async fn me(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<AppJson<MeDto>, AppError> {
    Ok(AppJson(services::users::me(&state, &user).await?))
}

/// Returns the updated user (`must_change_password: false`). The token stays valid.
pub async fn change_password(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppJson(input): AppJson<ChangePasswordInput>,
) -> Result<AppJson<MeDto>, AppError> {
    Ok(AppJson(
        services::auth::change_password(&state, user, input).await?,
    ))
}
