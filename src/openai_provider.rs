//! OpenAI Provider Implementation

use crate::traits::*;
use async_trait::async_trait;
use futures::{Stream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::pin::Pin;

#[derive(Debug, Clone)]
pub struct OpenAIConfig {
    pub api_key: String,
    pub model: String,
    pub proxy_url: Option<String>,
}

impl OpenAIConfig {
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
struct OpenAIRequest {
    model: String,
    messages: Vec<OpenAIMessage>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stop: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
struct OpenAIMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct OpenAIResponse {
    choices: Vec<OpenAIChoice>,
}

#[derive(Debug, Deserialize)]
struct OpenAIChoice {
    delta: OpenAIDelta,
}

#[derive(Debug, Deserialize)]
struct OpenAIDelta {
    content: Option<String>,
}

#[derive(Debug)]
pub struct OpenAIProvider {
    client: Client,
    config: OpenAIConfig,
    metadata: ProviderMetadata,
}

impl OpenAIProvider {
    pub fn new(config: OpenAIConfig) -> Self {
        let metadata = ProviderMetadata {
            name: "OpenAI".to_string(),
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
impl AIProvider for OpenAIProvider {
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

        let max_tokens = context.metadata.get("max_tokens")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32);

        let stop = context.metadata.get("stop_sequences")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|s| s.as_str().map(|string| string.to_string())).collect::<Vec<_>>());

        let mut system_parts = Vec::new();
        let mut openai_messages: Vec<OpenAIMessage> = Vec::new();

        for m in messages {
            if m.role == "system" {
                system_parts.push(m.content.clone());
            } else {
                openai_messages.push(OpenAIMessage {
                    role: m.role.clone(),
                    content: m.content.clone(),
                });
            }
        }

        // OpenAI doesn't have a top-level 'system' field, so we merge and put it at the start of messages
        if !system_parts.is_empty() {
            openai_messages.insert(0, OpenAIMessage {
                role: "system".to_string(),
                content: system_parts.join("\n\n"),
            });
        }

        tracing::info!(
            provider = "openai",
            model = %self.config.model,
            temp = ?temperature,
            top_p = ?top_p,
            max_tokens = ?max_tokens,
            stop = ?stop,
            "Sending request to OpenAI"
        );

        let url = "https://api.openai.com/v1/chat/completions";

        let request_body = OpenAIRequest {
            model: self.config.model.clone(),
            messages: openai_messages,
            stream: true,
            temperature,
            top_p,
            max_tokens,
            stop,
        };

        let response = self.client.post(url)
            .header("Authorization", format!("Bearer {}", self.config.api_key))
            .json(&request_body)
            .send().await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        let model = self.config.model.clone();
        let request_id = context.request_id.clone();
        let byte_stream = response.bytes_stream();

        let stream = async_stream::try_stream! {
            let mut buffer = String::new();
            let mut stream = Box::pin(byte_stream);
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| ProviderError::Stream(e.to_string()))?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));
                while let Some(pos) = buffer.find('\n') {
                    let line = buffer[..pos].trim().to_string();
                    buffer.drain(..=pos);
                    if let Some(data) = line.strip_prefix("data: ") {
                        if data.trim() == "[DONE]" { return; }
                        if let Ok(res) = serde_json::from_str::<OpenAIResponse>(data) {
                            if let Some(content) = res.choices.first().and_then(|c| c.delta.content.as_ref()) {
                                yield StreamChunk {
                                    content: content.clone(),
                                    is_final: false,
                                    metadata: serde_json::json!({"provider": "openai", "model": model, "request_id": request_id}),
                                };
                            }
                        }
                    }
                }
            }
        };
        Ok(Box::pin(stream))
    }

    fn capabilities(&self) -> Vec<String> {
        vec!["streaming".to_string(), "function_calling".to_string(), "tools".to_string()]
    }

    fn metadata(&self) -> ProviderMetadata {
        self.metadata.clone()
    }
}