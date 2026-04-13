use crate::{
    errors::{AppError, Result},
    traits::{Message, PluginContext, ProviderError, StreamChunk},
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
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub top_p: Option<f32>,
    #[serde(default)]
    pub top_k: Option<i32>,
    #[serde(default)]
    pub stop_sequences: Option<Vec<String>>,
}

impl ChatRequest {
    /// Validates the request parameters according to provider constraints and business logic.
    pub fn validate(&self) -> Result<()> {
        if self.messages.is_empty() {
            return Err(AppError::InvalidRequest("messages array must not be empty".into()));
        }
        if self.max_tokens > 4096 {
            return Err(AppError::InvalidRequest("max_tokens must be ≤ 4096".into()));
        }
        if let Some(temp) = self.temperature {
            if !(0.0..=2.0).contains(&temp) {
                return Err(AppError::InvalidRequest("temperature must be between 0.0 and 2.0".into()));
            }
        }
        if let Some(top_p) = self.top_p {
            if !(0.0..=1.0).contains(&top_p) {
                return Err(AppError::InvalidRequest("top_p must be between 0.0 and 1.0".into()));
            }
        }
        if let Some(top_k) = self.top_k {
            if top_k < 0 {
                return Err(AppError::InvalidRequest("top_k must be non-negative".into()));
            }
        }
        Ok(())
    }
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
    // 1. Validate input early.
    req.validate()?;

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

    // 4. Prepare context and parameters
    let mut metadata = serde_json::Map::new();
    metadata.insert("max_tokens".to_string(), serde_json::json!(req.max_tokens));
    if let Some(v) = req.temperature { metadata.insert("temperature".to_string(), serde_json::json!(v)); }
    if let Some(v) = req.top_p { metadata.insert("top_p".to_string(), serde_json::json!(v)); }
    if let Some(v) = req.top_k { metadata.insert("top_k".to_string(), serde_json::json!(v)); }
    if let Some(v) = req.stop_sequences { metadata.insert("stop_sequences".to_string(), serde_json::json!(v)); }

    let mut messages = req.messages;
    if let Some(system_content) = req.system {
        messages.insert(0, Message {
            role: "system".to_string(),
            content: system_content,
        });
    }

    let context = PluginContext {
        request_id: uuid::Uuid::new_v4().to_string(),
        client_id: query.client_id.clone(),
        metadata: serde_json::Value::Object(metadata),
    };
    
    // 5. Create the stream via the provider
    let delta_stream = state.provider.stream_chat(&messages, &context)
        .await
        .map_err(|e| AppError::ClaudeApi(e.to_string()))?;
    
    // 6. Map each delta (or error) into an SSE Event and add completion event
    let sse_stream = delta_stream
        .map(|result: std::result::Result<StreamChunk, ProviderError>| match result {
            Ok(chunk) => Event::default().data(chunk.content),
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
    req.validate()?;

    state.rate_limiter.check(&query.client_id)?;

    let _permit = state
        .rate_limiter
        .acquire_global_permit()
        .await
        .map_err(|_| AppError::StreamError("Server shutting down".into()))?;

    // Collect all deltas into a single string.
    let mut full_text = String::new();
    
    let mut metadata = serde_json::Map::new();
    metadata.insert("max_tokens".to_string(), serde_json::json!(req.max_tokens));
    if let Some(v) = req.temperature { metadata.insert("temperature".to_string(), serde_json::json!(v)); }
    if let Some(v) = req.top_p { metadata.insert("top_p".to_string(), serde_json::json!(v)); }
    if let Some(v) = req.top_k { metadata.insert("top_k".to_string(), serde_json::json!(v)); }
    if let Some(v) = req.stop_sequences { metadata.insert("stop_sequences".to_string(), serde_json::json!(v)); }

    let mut messages = req.messages;
    if let Some(system_content) = req.system {
        messages.insert(0, Message {
            role: "system".to_string(),
            content: system_content,
        });
    }

    let context = PluginContext {
        request_id: uuid::Uuid::new_v4().to_string(),
        client_id: query.client_id.clone(),
        metadata: serde_json::Value::Object(metadata),
    };
    
    let delta_stream = state.provider.stream_chat(&messages, &context)
        .await
        .map_err(|e| AppError::ClaudeApi(e.to_string()))?;
    
    let mut delta_stream = Box::pin(delta_stream);

    while let Some(result) = delta_stream.next().await {
        match result {
            Ok(chunk) => full_text.push_str(&chunk.content),
            Err(e) => return Err(AppError::ClaudeApi(e.to_string())),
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
    use std::sync::Arc;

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
        use crate::providers::ProviderFactory;
        use crate::providers::ProviderFactory;
        use axum::extract::State;

        let state = AppState {
            provider: ProviderFactory::create_claude("test-key".into(), "model".into()), // Use ProviderFactory
            rate_limiter: RateLimiter::new(100, 60, 10),
        };

        let req = ChatRequest {
            messages: vec![],
            system: None,
            max_tokens: 100,
            temperature: None,
            top_p: None,
            top_k: None,
            stop_sequences: None,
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
        use crate::providers::ProviderFactory;
        use crate::providers::ProviderFactory;
        use axum::extract::State;

        let state = AppState {
            provider: ProviderFactory::create_claude("test-key".into(), "model".into()), // Use ProviderFactory
            rate_limiter: RateLimiter::new(100, 60, 10),
        };

        let req = ChatRequest {
            messages: vec![Message {
                role: "user".to_string(),
                content: "Hello".to_string(),
            }],
            system: None,
            max_tokens: 5000,
            temperature: None,
            top_p: None,
            top_k: None,
            stop_sequences: None,
        };

        let query = ClientQuery {
            client_id: "test".to_string(),
        };

        let result = stream_chat(State(state), Query(query), Json(req)).await;
        assert!(matches!(result, Err(AppError::InvalidRequest(_))));
    }

    #[test]
    fn validate_rejects_invalid_temperature() {
        let req = ChatRequest {
            messages: vec![Message { role: "user".into(), content: "hi".into() }],
            system: None,
            max_tokens: 100,
            temperature: Some(2.5), // Out of bounds
            top_p: None,
            top_k: None,
            stop_sequences: None,
        };
        assert!(req.validate().is_err());
    }

    #[test]
    fn validate_rejects_invalid_top_p() {
        let req = ChatRequest {
            messages: vec![Message { role: "user".into(), content: "hi".into() }],
            system: None,
            max_tokens: 100,
            temperature: None,
            top_p: Some(1.1), // Out of bounds
            top_k: None,
            stop_sequences: None,
        };
        assert!(req.validate().is_err());
    }

    #[test]
    fn validate_rejects_negative_top_k() {
        let req = ChatRequest {
            messages: vec![Message { role: "user".into(), content: "hi".into() }],
            system: None,
            max_tokens: 100,
            temperature: None,
            top_p: None,
            top_k: Some(-5),
            stop_sequences: None,
        };
        assert!(req.validate().is_err());
    }

    #[test]
    fn validate_accepts_valid_params() {
        let req = ChatRequest {
            messages: vec![Message { role: "user".into(), content: "hi".into() }],
            system: Some("system prompt".into()),
            max_tokens: 2048,
            temperature: Some(0.7),
            top_p: Some(0.95),
            top_k: Some(40),
            stop_sequences: Some(vec!["\n".into()]),
        };
        assert!(req.validate().is_ok());
    }
}
