use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    dto::{CreateTicketInput, Page, TicketDto, TicketListQuery, UpdateTicketInput},
    error::AppError,
    extract::{AppJson, AppQuery},
    services,
    state::AppState,
};

pub async fn list(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    AppQuery(query): AppQuery<TicketListQuery>,
) -> Result<AppJson<Page<TicketDto>>, AppError> {
    Ok(AppJson(
        services::tickets::list(&state, &user, query).await?,
    ))
}

pub async fn get_one(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<AppJson<TicketDto>, AppError> {
    Ok(AppJson(services::tickets::get(&state, &user, id).await?))
}

/// 201 Created + the new ticket.
/// Rust note: a tuple `(StatusCode, body)` is itself a valid response in Axum.
pub async fn create(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    AppJson(input): AppJson<CreateTicketInput>,
) -> Result<(StatusCode, AppJson<TicketDto>), AppError> {
    let ticket = services::tickets::create(&state, &user, input).await?;
    Ok((StatusCode::CREATED, AppJson(ticket)))
}

pub async fn update(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    AppJson(input): AppJson<UpdateTicketInput>,
) -> Result<AppJson<TicketDto>, AppError> {
    Ok(AppJson(
        services::tickets::update(&state, &user, id, input).await?,
    ))
}

/// 204 No Content on success.
pub async fn delete(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    services::tickets::delete(&state, &user, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
