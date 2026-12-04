//! /api/v1/auth/*: login (public) and the current user.

use axum::extract::State;

use crate::{
    auth::CurrentUser,
    dto::{LoginInput, LoginResponse, MeDto},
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

pub async fn me(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<AppJson<MeDto>, AppError> {
    Ok(AppJson(services::users::me(&state, &user).await?))
}
