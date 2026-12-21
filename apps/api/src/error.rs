//! One error type for the whole API, and one JSON shape for every error response:
//!   { "error": "code", "message": "..." }
//!   { "error": "invalid_input", "issues": [{ "path": "username", "message": "..." }] }
//!
//! Handlers return `Result<T, AppError>`; the `?` operator turns database errors into AppError
//! automatically (thanks to `#[from]`), and axum turns AppError into a response (IntoResponse).

use axum::{
    Json,
    extract::{FromRequest, Request, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;

#[derive(Debug, Clone, Serialize, PartialEq, utoipa::ToSchema)]
pub struct Issue {
    pub path: String,
    pub message: String,
}

/// (Docs only.) The error shape: `{ "error": "code", "message": "..." }`.
#[derive(Serialize, utoipa::ToSchema)]
pub struct ErrorBody {
    #[schema(example = "unauthorized")]
    pub error: String,
    #[schema(example = "Sign in first")]
    pub message: String,
}

/// (Docs only.) The validation error shape: `{ "error": "invalid_input", "issues": [...] }`.
#[derive(Serialize, utoipa::ToSchema)]
pub struct InvalidBody {
    #[schema(example = "invalid_input")]
    pub error: String,
    pub issues: Vec<Issue>,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// A deliberate answer: 401, 404, 409... with a short machine-readable code.
    #[error("{code}: {message}")]
    Http { status: StatusCode, code: &'static str, message: String },

    /// The request body failed validation (400).
    #[error("invalid input")]
    Invalid(Vec<Issue>),

    /// Anything the database threw that we didn't handle (500).
    #[error(transparent)]
    Db(#[from] sqlx::Error),

    /// Any other unexpected failure (500).
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn http(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        AppError::Http { status, code, message: message.into() }
    }
    pub fn unauthorized() -> Self {
        Self::http(StatusCode::UNAUTHORIZED, "unauthorized", "Sign in first")
    }
    pub fn not_found() -> Self {
        Self::http(StatusCode::NOT_FOUND, "not_found", "Not found")
    }
    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::http(StatusCode::CONFLICT, code, message)
    }
    /// One validation problem with one field.
    pub fn invalid(path: &str, message: &str) -> Self {
        AppError::Invalid(vec![Issue { path: path.into(), message: message.into() }])
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::Http { status, code, message } => (status, Json(json!({ "error": code, "message": message }))).into_response(),
            AppError::Invalid(issues) => {
                (StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid_input", "issues": issues }))).into_response()
            }
            AppError::Db(err) => {
                tracing::error!(error = %err, "database error");
                (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "server_error" }))).into_response()
            }
            AppError::Internal(msg) => {
                tracing::error!(error = %msg, "internal error");
                (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "server_error" }))).into_response()
            }
        }
    }
}

/// Use `JsonBody<T>` instead of axum's `Json<T>` for request bodies: same thing, but a malformed body
/// or a missing field answers 400 invalid_input in our error shape instead of axum's plain-text 422.
pub struct JsonBody<T>(pub T);

impl<S, T> FromRequest<S> for JsonBody<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(JsonBody(value)),
            Err(rejection) => Err(AppError::Invalid(vec![Issue { path: "body".into(), message: rejection_message(&rejection) }])),
        }
    }
}

fn rejection_message(r: &JsonRejection) -> String {
    r.body_text()
}
