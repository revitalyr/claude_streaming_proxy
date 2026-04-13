//! Claude Provider Implementation

use crate::traits::*;
use async_trait::async_trait;
use futures::{Stream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::pin::Pin;

const CLAUDE_API_URL: &str = "https://api.anthropic.com/v1/messages";
const ANTHROPIC_VERSION: &str = "2023-06-01";

#[derive(Debug, Clone)]
pub struct ClaudeConfig {
    pub api_key: String,
    pub model: String,
    pub proxy_url: Option<String>,
}

impl ClaudeConfig {
    pub fn new(api_key: String, model: String) -> Self {
        Self {
            api_key,
            model,
            proxy_url: None,
        }
    }

    pub fn proxy_url(mut self, url: Option<String>) -> Self {
        self.proxy_url = url;
        self
    }
}

#[derive(Debug, Serialize)]
struct ClaudeRequest {
    model: String,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_k: Option<i32>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    stop_sequences: Option<Vec<String>>,
    messages: Vec<ClaudeMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ClaudeMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum StreamEvent {
    MessageStart { _message: serde_json::Value },
    ContentBlockDelta { delta: DeltaContent },
    MessageDelta { _usage: serde_json::Value },
    MessageStop,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Deserialize)]
struct DeltaContent {
    #[serde(rename = "type")]
    _delta_type: String,
    text: Option<String>,
}

#[derive(Debug)]
pub struct ClaudeProvider {
    client: Client,
    config: ClaudeConfig,
    metadata: ProviderMetadata,
}

impl ClaudeProvider {
    pub fn new(config: ClaudeConfig) -> Self {
        let metadata = ProviderMetadata {
            name: "Claude".to_string(),
            model: config.model.clone(),
            max_tokens: 4096,
            supports_streaming: true,
        };

        let mut builder = Client::builder();
        if let Some(ref url) = config.proxy_url {
            if let Ok(proxy) = reqwest::Proxy::all(url) {
                builder = builder.proxy(proxy);
            }
        }

        Self {
            client: builder.build().unwrap_or_else(|_| Client::new()),
            config,
            metadata,
        }
    }
}

#[async_trait]
impl AIProvider for ClaudeProvider {
    async fn stream_chat(
        &self,
        messages: &[Message],
        context: &PluginContext,
    ) -> Result<Pin<Box<dyn Stream<Item = std::result::Result<StreamChunk, ProviderError>> + Send + 'static>>, ProviderError> {
        let temperature = context.metadata.get("temperature")
            .and_then(|v| v.as_f64())
            .map(|v| v as f32);

        let top_p = context.metadata.get("top_p")
            .and_then(|v| v.as_f64())
            .map(|v| v as f32);

        let top_k = context.metadata.get("top_k")
            .and_then(|v| v.as_i64())
            .map(|v| v as i32);

        let max_tokens = context.metadata.get("max_tokens")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32)
            .unwrap_or(4096);

        let stop_sequences = context.metadata.get("stop_sequences")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|s| s.as_str().map(|string| string.to_string())).collect::<Vec<_>>());

        let mut system_parts = Vec::new();
        let claude_messages: Vec<ClaudeMessage> = messages
            .iter()
            .filter_map(|m| {
                if m.role == "system" {
                    system_parts.push(m.content.clone());
                    None
                } else {
                    Some(ClaudeMessage {
                        role: m.role.clone(),
                        content: m.content.clone(),
                    })
                }
            })
            .collect();

        let system_prompt = if system_parts.is_empty() {
            None
        } else {
            Some(system_parts.join("\n\n"))
        };

        tracing::info!(
            provider = "claude",
            model = %self.config.model,
            temp = ?temperature,
            max_tokens = %max_tokens,
            stop = ?stop_sequences,
            system_len = %system_prompt.as_ref().map(|s| s.len()).unwrap_or(0),
            "Sending request to Claude"
        );

        let request_body = ClaudeRequest {
            model: self.config.model.clone(),
            max_tokens,
            temperature,
            top_p,
            top_k,
            stop_sequences,
            stream: true,
            messages: claude_messages,
            system: system_prompt,
        };

        let response = self.client
            .post(CLAUDE_API_URL)
            .header("x-api-key", &self.config.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .json(&request_body)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            return Err(ProviderError::Api(format!("HTTP {}: {}", status, text)));
        }

        let model = self.config.model.clone();
        let request_id = context.request_id.clone();
        let byte_stream = response.bytes_stream();

        let stream = async_stream::try_stream! {
            let mut buffer = String::new();
            let mut stream = Box::pin(byte_stream);

            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| ProviderError::Stream(e.to_string()))?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));

                while let Some(newline_pos) = buffer.find('\n') {
                    let line = buffer[..newline_pos].trim().to_string();
                    buffer.drain(..=newline_pos);

                    if let Some(json_str) = line.strip_prefix("data: ") {
                        match serde_json::from_str::<StreamEvent>(json_str) {
                            Ok(StreamEvent::ContentBlockDelta { delta }) => {
                                if let Some(text) = delta.text {
                                    yield StreamChunk {
                                        content: text,
                                        is_final: false,
                                        metadata: serde_json::json!({
                                            "provider": "claude",
                                            "model": model,
                                            "request_id": request_id,
                                        }),
                                    };
                                }
                            }
                            Ok(StreamEvent::MessageStop) => return,
                            _ => {}
                        }
                    }
                }
            }
        };

        Ok(Box::pin(stream))
    }

    fn capabilities(&self) -> Vec<String> {
        vec!["streaming".to_string(), "system_messages".to_string()]
    }

    fn metadata(&self) -> ProviderMetadata {
        self.metadata.clone()
    }
}