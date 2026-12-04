//! Library crate: everything except `main`. Integration tests in `tests/` import
//! `build_app` from here to run requests without opening a real port.

pub mod auth;
pub mod bootstrap;
pub mod dto;
pub mod error;
pub mod extract;
pub mod jwt;
pub mod models;
pub mod password;
pub mod permissions;
pub mod repo;
pub mod routes;
pub mod services;
pub mod state;

use axum::Router;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::state::AppState;

pub fn build_app(state: AppState) -> Router {
    Router::new()
        .nest("/api/v1", routes::api_router())
        // Permissive CORS is fine in dev; the Vite proxy makes it mostly unnecessary anyway.
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
