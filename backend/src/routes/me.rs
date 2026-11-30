use axum::{extract::State, Json};

use crate::{auth::CurrentUser, dto::MeDto, error::AppError, services, state::AppState};

pub async fn me(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<MeDto>, AppError> {
    Ok(Json(services::users::me(&state, &user).await?))
}
