use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use thiserror::Error;

/// Domain-specific error types using thiserror for zero-boilerplate Display/Error impls.
/// Each variant maps to an HTTP status code — no string matching at the boundary.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Claude API error: {0}")]
    ClaudeApi(String),

    #[error("Rate limit exceeded for client {client_id}: retry after {retry_after_secs}s")]
    RateLimitExceeded {
        client_id: String,
        retry_after_secs: u64,
    },

    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    #[error("Stream interrupted: {0}")]
    StreamError(String),

    #[error("Upstream HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Convert AppError into an Axum HTTP response automatically.
/// This means handlers return `Result<T, AppError>` with no manual mapping.
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            AppError::ClaudeApi(msg) => (StatusCode::BAD_GATEWAY, msg.clone()),
            AppError::RateLimitExceeded {
                client_id,
                retry_after_secs,
            } => (
                StatusCode::TOO_MANY_REQUESTS,
                format!(
                    "Rate limit exceeded for {client_id}. Retry after {retry_after_secs}s"
                ),
            ),
            AppError::InvalidRequest(msg) => (StatusCode::UNPROCESSABLE_ENTITY, msg.clone()),
            AppError::StreamError(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg.clone()),
            AppError::Http(e) => (StatusCode::BAD_GATEWAY, e.to_string()),
            AppError::Json(e) => (StatusCode::BAD_REQUEST, e.to_string()),
            AppError::Io(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        };

        tracing::error!(error = %self, status = %status, "Request failed");

        (status, Json(json!({ "error": message }))).into_response()
    }
}

/// Type alias so handlers don't repeat the error type.
pub type Result<T> = std::result::Result<T, AppError>;
