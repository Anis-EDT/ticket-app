use axum::{
    extract::{Path, State},
    Json,
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    dto::{TeamDto, UserDto},
    error::AppError,
    services,
    state::AppState,
};

pub async fn get_one(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<TeamDto>, AppError> {
    Ok(Json(services::teams::get(&state, &user, id).await?))
}

pub async fn members(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<UserDto>>, AppError> {
    Ok(Json(services::teams::members(&state, &user, id).await?))
}
