use axum::{extract::State, Json};

use crate::{auth::CurrentUser, dto::DashboardStats, error::AppError, services, state::AppState};

/// Requires a logged-in user, but the result is the same for everyone.
/// `_user` is unused: having the extractor in the signature is what enforces auth.
pub async fn stats(
    State(state): State<AppState>,
    _user: CurrentUser,
) -> Result<Json<DashboardStats>, AppError> {
    Ok(Json(services::dashboard::stats(&state).await?))
}
