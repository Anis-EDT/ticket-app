//! Thin wrappers around Axum's `Json` and `Query` extractors whose errors use our
//! JSON error format (see `error.rs`). Use `AppJson` / `AppQuery` in handlers.
//!
//! Rust note: `#[derive(FromRequest)]` with `via(...)` generates the extractor code:
//! "run axum::Json, and if it fails convert the rejection into AppError".

use axum::extract::{FromRequest, FromRequestParts};
use axum::response::{IntoResponse, Response};

use crate::error::AppError;

#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(AppError))]
pub struct AppJson<T>(pub T);

#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(AppError))]
pub struct AppQuery<T>(pub T);

/// Lets handlers return `AppJson(value)` as a response too.
impl<T: serde::Serialize> IntoResponse for AppJson<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}
