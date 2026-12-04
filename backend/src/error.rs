//! One error type for the whole API, converted into a JSON HTTP response.
//!
//! Rust note: handlers return `Result<T, AppError>`. Because `AppError` implements
//! `IntoResponse`, Axum knows how to turn the `Err` side into an HTTP response.
//! The `?` operator converts other errors into `AppError` via the `From` impls below.

use axum::{
    extract::rejection::{JsonRejection, QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

use crate::repo::RepoError;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// No token, or a token that isn't ours / is malformed.
    #[error("authentification requise")]
    Unauthorized,
    #[error("session expirée, veuillez vous reconnecter")]
    SessionExpired,
    /// Same message whether the email is unknown or the password wrong (spec), so the
    /// login can't be used to find out which emails have an account.
    #[error("Identifiants invalides")]
    InvalidCredentials,
    /// Only returned after a CORRECT password, so it reveals nothing to a stranger.
    #[error("Ce compte est désactivé. Contactez votre administrateur.")]
    AccountDisabled,
    /// The user can see the resource but isn't allowed to do this action on it.
    #[error("{0}")]
    Forbidden(String),
    /// Spec: while `must_change_password` is true, every protected route except
    /// /auth/me and /auth/change-password answers 403 with this exact code.
    #[error("Vous devez changer votre mot de passe avant de continuer.")]
    PasswordChangeRequired,
    #[error("ressource introuvable")]
    NotFound,
    #[error("{0}")]
    BadRequest(String),
    /// Business rule refused the change (e.g. an invalid status transition).
    #[error("{0}")]
    Conflict(String),
    #[error("erreur interne")]
    Internal(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            AppError::Unauthorized | AppError::SessionExpired => {
                (StatusCode::UNAUTHORIZED, "unauthorized")
            }
            AppError::InvalidCredentials => (StatusCode::UNAUTHORIZED, "invalid_credentials"),
            AppError::AccountDisabled => (StatusCode::UNAUTHORIZED, "account_disabled"),
            AppError::Forbidden(_) => (StatusCode::FORBIDDEN, "forbidden"),
            AppError::PasswordChangeRequired => (StatusCode::FORBIDDEN, "PASSWORD_CHANGE_REQUIRED"),
            AppError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            AppError::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            AppError::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            AppError::Internal(detail) => {
                // Log the real cause, but never leak it to the client.
                tracing::error!(%detail, "internal error");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
        };
        let body = Json(json!({ "error": { "code": code, "message": self.to_string() } }));
        (status, body).into_response()
    }
}

/// Lets us write `repo.find(...).await?` inside services that return `AppError`.
impl From<RepoError> for AppError {
    fn from(err: RepoError) -> Self {
        match err {
            // The only unique index is `users.email`.
            RepoError::Duplicate => AppError::Conflict("cet email est déjà utilisé".into()),
            RepoError::Backend(detail) => AppError::Internal(detail),
        }
    }
}

/// Malformed JSON body, wrong field type, unknown enum value... -> our JSON 400
/// instead of Axum's default plain-text 400/415/422.
impl From<JsonRejection> for AppError {
    fn from(rejection: JsonRejection) -> Self {
        AppError::BadRequest(format!(
            "corps de requête invalide : {}",
            rejection.body_text()
        ))
    }
}

impl From<QueryRejection> for AppError {
    fn from(rejection: QueryRejection) -> Self {
        AppError::BadRequest(format!("paramètres invalides : {}", rejection.body_text()))
    }
}
