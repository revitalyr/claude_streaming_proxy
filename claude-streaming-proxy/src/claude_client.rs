use crate::errors::{AppError, Result};
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio_stream::Stream;

const CLAUDE_API_URL: &str = "https://api.anthropic.com/v1/messages";
const ANTHROPIC_VERSION: &str = "2023-06-01";
const DEFAULT_MODEL: &str = "claude-sonnet-4-20250514";

// ── Request / Response types ──────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
struct ClaudeRequest<'a> {
    model: &'a str,
    max_tokens: u32,
    stream: bool,
    messages: &'a [Message],
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<&'a str>,
}

/// A single parsed SSE chunk from Claude's streaming API.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    MessageStart {
        message: MessageStartData,
    },
    ContentBlockDelta {
        delta: DeltaContent,
    },
    MessageDelta {
        usage: Option<UsageData>,
    },
    MessageStop,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Deserialize)]
pub struct MessageStartData {
    pub id: String,
    pub model: String,
}

#[derive(Debug, Deserialize)]
pub struct DeltaContent {
    #[serde(rename = "type")]
    pub delta_type: String,
    pub text: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UsageData {
    pub output_tokens: u32,
}

// ── Client ────────────────────────────────────────────────────────────────────

/// Thin async wrapper around the Anthropic HTTP API.
///
/// Owns a `reqwest::Client` (connection-pool included) and the API key.
/// Clone is cheap — the inner `Client` is `Arc`-backed.
#[derive(Clone, Debug)]
pub struct ClaudeClient {
    http: Client,
    api_key: String,
    model: String,
}

impl ClaudeClient {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            http: Client::new(),
            api_key: api_key.into(),
            model: DEFAULT_MODEL.to_string(),
        }
    }

    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }

    /// Send a streaming chat request and return an async `Stream` of text deltas.
    ///
    /// The stream yields `Result<String>` — each `Ok` item is an incremental text
    /// chunk ready to be forwarded to the client via SSE.
    pub fn stream_chat<'a>(
        &'a self,
        messages: &'a [Message],
        system: Option<&'a str>,
        max_tokens: u32,
    ) -> impl Stream<Item = Result<String>> + 'a {
        async_stream::try_stream! {
            let body = ClaudeRequest {
                model: &self.model,
                max_tokens,
                stream: true,
                messages,
                system,
            };

            let response = self
                .http
                .post(CLAUDE_API_URL)
                .header("x-api-key", &self.api_key)
                .header("anthropic-version", ANTHROPIC_VERSION)
                .header("content-type", "application/json")
                .json(&body)
                .send()
                .await?;

            if !response.status().is_success() {
                let status = response.status();
                let text = response.text().await.unwrap_or_default();
                Err(AppError::ClaudeApi(format!("HTTP {status}: {text}")))?;
                return;
            }

            let mut byte_stream = response.bytes_stream();
            let mut buffer = String::new();

            // SSE arrives as a raw byte stream. We accumulate until we see a
            // complete `data: {...}\n\n` frame, then parse and yield the delta.
            while let Some(chunk) = byte_stream.next().await {
                let chunk = chunk.map_err(|e| AppError::StreamError(e.to_string()))?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));

                // Process all complete SSE lines in the buffer.
                while let Some(newline_pos) = buffer.find('\n') {
                    let line = buffer[..newline_pos].trim().to_string();
                    buffer.drain(..=newline_pos);

                    if let Some(json_str) = line.strip_prefix("data: ") {
                        if json_str == "[DONE]" {
                            return;
                        }

                        match serde_json::from_str::<StreamEvent>(json_str) {
                            Ok(StreamEvent::ContentBlockDelta { delta }) => {
                                if let Some(text) = delta.text {
                                    if !text.is_empty() {
                                        yield text;
                                    }
                                }
                            }
                            Ok(_) => {} // MessageStart, MessageStop, etc. — not forwarded
                            Err(e) => {
                                tracing::warn!(raw = json_str, error = %e, "Failed to parse SSE event");
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_content_block_delta() {
        let raw = r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello"}}"#;
        let event: StreamEvent = serde_json::from_str(raw).unwrap();
        match event {
            StreamEvent::ContentBlockDelta { delta } => {
                assert_eq!(delta.text.unwrap(), "Hello");
            }
            other => panic!("Unexpected variant: {other:?}"),
        }
    }

    #[test]
    fn deserializes_message_stop() {
        let raw = r#"{"type":"message_stop"}"#;
        let event: StreamEvent = serde_json::from_str(raw).unwrap();
        assert!(matches!(event, StreamEvent::MessageStop));
    }

    #[test]
    fn unknown_event_type_does_not_panic() {
        let raw = r#"{"type":"ping"}"#;
        let event: StreamEvent = serde_json::from_str(raw).unwrap();
        assert!(matches!(event, StreamEvent::Unknown));
    }

    #[test]
    fn message_serializes_correctly() {
        let msg = Message {
            role: "user".to_string(),
            content: "Hello".to_string(),
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("\"role\":\"user\""));
    }
}
