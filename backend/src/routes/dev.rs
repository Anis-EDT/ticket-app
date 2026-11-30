use axum::{extract::State, Json};

use crate::{dto::UserDto, error::AppError, services, state::AppState};

/// DEV ONLY, no auth: feeds the user switcher in the front-end. Delete with real auth.
pub async fn users(State(state): State<AppState>) -> Result<Json<Vec<UserDto>>, AppError> {
    Ok(Json(services::users::list_for_dev(&state).await?))
}
