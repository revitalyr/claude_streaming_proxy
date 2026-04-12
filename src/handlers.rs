use crate::{
    claude_client::Message,
    errors::{AppError, Result},
    AppState,
};
use axum::{
    extract::{Query, State},
    response::{Sse},
    Json,
};
use axum::response::sse::Event;
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;

// ── Request / Response schemas ────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub messages: Vec<Message>,
    #[serde(default)]
    pub system: Option<String>,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
}

fn default_max_tokens() -> u32 {
    1024
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub version: &'static str,
}

#[derive(Debug, Deserialize)]
pub struct ClientQuery {
    /// Optional client identifier for per-client rate limiting.
    /// Falls back to "anonymous" if not provided.
    #[serde(default = "default_client_id")]
    pub client_id: String,
}

fn default_client_id() -> String {
    "anonymous".to_string()
}

// ── Handlers ──────────────────────────────────────────────────────────────────

/// `GET /health` — liveness probe, no dependencies required.
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}

/// `POST /chat/stream` — streams Claude's response as Server-Sent Events.
///
/// Each SSE event carries one text delta. The client can render tokens
/// incrementally as they arrive without waiting for the full response.
///
/// Query param `?client_id=` is used for per-client rate limiting.
pub async fn stream_chat(
    State(state): State<AppState>,
    Query(query): Query<ClientQuery>,
    Json(req): Json<ChatRequest>,
) -> Result<Sse<impl futures::Stream<Item = std::result::Result<Event, Infallible>>>> {
    // 1. Validate input early — fail fast before touching external services.
    if req.messages.is_empty() {
        return Err(AppError::InvalidRequest(
            "messages array must not be empty".into(),
        ));
    }
    if req.max_tokens > 4096 {
        return Err(AppError::InvalidRequest(
            "max_tokens must be ≤ 4096".into(),
        ));
    }

    // 2. Check per-client rate limit.
    state.rate_limiter.check(&query.client_id)?;

    // 3. Acquire global concurrency permit (dropped when request completes).
    let _permit = state
        .rate_limiter
        .acquire_global_permit()
        .await
        .map_err(|_| AppError::StreamError("Server shutting down".into()))?;

    tracing::info!(
        client_id = %query.client_id,
        messages = req.messages.len(),
        max_tokens = req.max_tokens,
        "Starting stream"
    );

    // 4. Build the text-delta stream from Claude.
    let messages = req.messages;
    let system = req.system;
    let claude_client = state.claude_client;
    let max_tokens = req.max_tokens;
    
    // 5. Create the stream and handle errors
    let delta_stream = claude_client.clone().stream_chat(messages, system, max_tokens);
    
    // 6. Map each delta (or error) into an SSE Event and add completion event
    let sse_stream = delta_stream
        .map(|result| match result {
            Ok(text) => Event::default().data(text),
            Err(e) => {
                tracing::error!(error = %e, "Stream error");
                Event::default().event("error").data(e.to_string())
            }
        })
        .chain(stream::once(async {
            Event::default().event("done").data("[DONE]")
        }))
        .map(Ok::<Event, Infallible>);

    Ok(Sse::new(sse_stream))
}

/// `POST /chat` — non-streaming endpoint; collects full response before returning.
///
/// Useful for clients that don't support SSE (e.g., simple curl tests).
pub async fn chat(
    State(state): State<AppState>,
    Query(query): Query<ClientQuery>,
    Json(req): Json<ChatRequest>,
) -> Result<Json<serde_json::Value>> {
    if req.messages.is_empty() {
        return Err(AppError::InvalidRequest(
            "messages array must not be empty".into(),
        ));
    }

    state.rate_limiter.check(&query.client_id)?;

    let _permit = state
        .rate_limiter
        .acquire_global_permit()
        .await
        .map_err(|_| AppError::StreamError("Server shutting down".into()))?;

    // Collect all deltas into a single string.
    let mut full_text = String::new();
    let messages = req.messages;
    let system = req.system;
    let claude_client = state.claude_client;
    let max_tokens = req.max_tokens;
    
    let delta_stream = claude_client.clone().stream_chat(messages, system, max_tokens);
    
    use futures::StreamExt;
    let mut delta_stream = Box::pin(delta_stream);

    while let Some(result) = delta_stream.next().await {
        match result {
            Ok(delta) => full_text.push_str(&delta),
            Err(e) => return Err(e),
        }
    }

    Ok(Json(serde_json::json!({
        "content": full_text,
        "model": "claude-sonnet-4-20250514"
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude_client::ClaudeClient;

    #[test]
    fn default_max_tokens_is_1024() {
        assert_eq!(default_max_tokens(), 1024);
    }

    #[test]
    fn default_client_id_is_anonymous() {
        assert_eq!(default_client_id(), "anonymous");
    }

    #[tokio::test]
    async fn rejects_empty_messages() {
        use crate::rate_limiter::RateLimiter;
        use axum::extract::State;

        let state = AppState {
            claude_client: ClaudeClient::new("test-key"),
            rate_limiter: RateLimiter::new(100, 60, 10),
        };

        let req = ChatRequest {
            messages: vec![],
            system: None,
            max_tokens: 100,
        };

        let query = ClientQuery {
            client_id: "test".to_string(),
        };

        let result = stream_chat(State(state), Query(query), Json(req)).await;
        assert!(matches!(result, Err(AppError::InvalidRequest(_))));
    }

    #[tokio::test]
    async fn rejects_excessive_max_tokens() {
        use crate::rate_limiter::RateLimiter;
        use axum::extract::State;

        let state = AppState {
            claude_client: ClaudeClient::new("test-key"),
            rate_limiter: RateLimiter::new(100, 60, 10),
        };

        let req = ChatRequest {
            messages: vec![Message {
                role: "user".to_string(),
                content: "Hello".to_string(),
            }],
            system: None,
            max_tokens: 5000,
        };

        let query = ClientQuery {
            client_id: "test".to_string(),
        };

        let result = stream_chat(State(state), Query(query), Json(req)).await;
        assert!(matches!(result, Err(AppError::InvalidRequest(_))));
    }
}
