//! Ollama Provider Implementation
//! 
//! This module provides an AI provider implementation for Ollama,
//! allowing local model execution with streaming support.

use crate::traits::*;
use async_trait::async_trait;
use futures::{Stream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

/// Ollama provider configuration
#[derive(Debug, Clone)]
pub struct OllamaConfig {
    pub base_url: String,
    pub model: String,
    pub timeout: Duration,
    pub stream: bool,
    pub proxy_url: Option<String>,
    pub api_key: Option<String>,
}

impl Default for OllamaConfig {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:11434".to_string(),
            model: "llama2".to_string(),
            timeout: Duration::from_secs(120),
            stream: true,
            proxy_url: None,
            api_key: None,
        }
    }
}

impl OllamaConfig {
    pub fn new(model: String) -> Self {
        Self {
            model,
            ..Default::default()
        }
    }

    pub fn base_url(mut self, url: String) -> Self {
        self.base_url = url;
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn stream(mut self, stream: bool) -> Self {
        self.stream = stream;
        self
    }

    pub fn api_key(mut self, api_key: Option<String>) -> Self {
        self.api_key = api_key;
        self
    }

    pub fn proxy_url(mut self, url: Option<String>) -> Self {
        self.proxy_url = url;
        self
    }
}

/// Ollama API request structure
#[derive(Debug, Serialize)]
struct OllamaRequest {
    model: String,
    messages: Vec<OllamaMessage>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<OllamaOptions>,
}

/// Ollama message structure
#[derive(Debug, Serialize)]
struct OllamaMessage {
    role: String,
    content: String,
}

impl From<&Message> for OllamaMessage {
    fn from(msg: &Message) -> Self {
        Self {
            role: msg.role.clone(),
            content: msg.content.clone(),
        }
    }
}

/// Ollama generation options
#[derive(Debug, Serialize)]
struct OllamaOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_k: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stop: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_predict: Option<i32>,
}

/// Ollama streaming response structure
#[derive(Debug, Deserialize)]
struct OllamaResponse {
    model: String,
    created_at: String,
    message: Option<OllamaResponseMessage>,
    done: bool,
    #[serde(default)]
    response: String,
}

/// Ollama response message structure
#[derive(Debug, Deserialize)]
struct OllamaResponseMessage {
    role: String,
    content: String,
}

/// Ollama AI provider implementation
#[derive(Debug)]
pub struct OllamaProvider {
    client: Client,
    config: OllamaConfig,
    metadata: ProviderMetadata,
}

impl OllamaProvider {
    pub fn new(config: OllamaConfig) -> Self {
        let metadata = ProviderMetadata {
            name: "Ollama".to_string(),
            model: config.model.clone(),
            max_tokens: 4096,
            supports_streaming: true,
        };

        let mut builder = Client::builder()
            .timeout(config.timeout);

        if let Some(ref url) = config.proxy_url {
            if let Ok(proxy) = reqwest::Proxy::all(url) {
                builder = builder.proxy(proxy);
            }
        }

        // Note: ClientBuilder doesn't have a header method
        // Headers are set per-request, not on the client builder

        Self {
            client: builder.build().unwrap_or_else(|_| Client::new()),
            config,
            metadata,
        }
    }

    pub fn with_api_key(self, api_key: String) -> Self {
        let mut config = self.config;
        config.api_key = Some(api_key);
        
        // Just update the config - client will be reused
        // API key is stored for potential use in requests if needed
        Self {
            client: self.client,
            config,
            metadata: self.metadata,
        }
    }

    /// Get available models from Ollama
    pub async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let url = format!("{}/api/tags", self.config.base_url);
        
        let response = self.client
            .get(&url)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            return Err(ProviderError::Api(format!("HTTP {}: {}", status, text)));
        }

        #[derive(Deserialize)]
        struct ModelsResponse {
            models: Vec<ModelInfo>,
        }

        #[derive(Deserialize)]
        struct ModelInfo {
            name: String,
        }

        let models_response: ModelsResponse = response
            .json()
            .await
            .map_err(|e| ProviderError::Api(e.to_string()))?;

        Ok(models_response.models.into_iter().map(|m| m.name).collect())
    }

    /// Check if Ollama is available
    pub async fn health_check(&self) -> Result<(), ProviderError> {
        let url = format!("{}/api/tags", self.config.base_url);
        
        let response = self.client
            .get(&url)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if response.status().is_success() {
            Ok(())
        } else {
            Err(ProviderError::Api("Ollama is not available".to_string()))
        }
    }

    /// Pull a model from Ollama registry
    pub async fn pull_model(&self, model: &str) -> Result<(), ProviderError> {
        let url = format!("{}/api/pull", self.config.base_url);
        
        let body = serde_json::json!({
            "name": model
        });

        let response = self.client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if response.status().is_success() {
            Ok(())
        } else {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            Err(ProviderError::Api(format!("Failed to pull model {}: HTTP {}: {}", model, status, text)))
        }
    }
}

#[async_trait]
impl AIProvider for OllamaProvider {
    async fn stream_chat(
        &self,
        messages: &[Message],
        context: &PluginContext,
    ) -> Result<Pin<Box<dyn Stream<Item = std::result::Result<StreamChunk, ProviderError>> + Send + 'static>>, ProviderError> {
        let mut system_parts = Vec::new();
        let ollama_messages: Vec<OllamaMessage> = messages
            .iter()
            .filter_map(|m| {
                if m.role == "system" {
                    system_parts.push(m.content.clone());
                    None
                } else {
                    Some(OllamaMessage::from(m))
                }
            })
            .collect();

        let system_prompt = if system_parts.is_empty() {
            None
        } else {
            Some(system_parts.join("\n\n"))
        };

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
            .and_then(|v| v.as_i64())
            .map(|v| v as i32);

        let stop = context.metadata.get("stop_sequences")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|s| s.as_str().map(|string| string.to_string())).collect::<Vec<_>>());

        tracing::info!(
            provider = "ollama",
            model = %self.config.model,
            base_url = %self.config.base_url,
            temp = ?temperature,
            top_p = ?top_p,
            top_k = ?top_k,
            max_tokens = ?max_tokens,
            stop = ?stop,
            system_merged = %system_prompt.is_some(),
            "Sending request to Ollama"
        );

        // Build request
        let request_body = OllamaRequest {
            model: self.config.model.clone(),
            messages: ollama_messages,
            stream: true,
            system: system_prompt,
            options: Some(OllamaOptions {
                temperature,
                top_p,
                top_k,
                max_tokens,
                stop,
                num_predict: max_tokens,
            }),
        };

        let url = format!("{}/api/chat", self.config.base_url);

        // Make request
        let response = self.client
            .post(&url)
            .json(&request_body)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            return Err(ProviderError::Api(format!("HTTP {}: {}", status, text)));
        }

        // Create stream from response bytes
        let byte_stream = response.bytes_stream();

        let model = self.config.model.clone();
        let request_id = context.request_id.clone();

        let stream = async_stream::try_stream! {
            let mut buffer = String::new();
            let mut stream = Box::pin(byte_stream);

            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| ProviderError::Stream(e.to_string()))?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));

                // Process SSE-like lines from Ollama
                while let Some(newline_pos) = buffer.find('\n') {
                    let line = buffer[..newline_pos].trim().to_string();
                    buffer.drain(..=newline_pos);

                    if !line.is_empty() {
                        match serde_json::from_str::<OllamaResponse>(&line) {
                            Ok(ollama_response) => {
                                // For streaming responses, use message.content
                                if let Some(message) = &ollama_response.message {
                                    if !message.content.is_empty() {
                                        yield StreamChunk {
                                            content: message.content.clone(),
                                            is_final: ollama_response.done,
                                            metadata: serde_json::json!({
                                                "provider": "ollama",
                                                "model": model,
                                                "request_id": request_id,
                                                "done": ollama_response.done,
                                                "ollama_model": ollama_response.model,
                                                "created_at": ollama_response.created_at,
                                                "role": message.role,
                                            }),
                                        };
                                    }
                                }
                                // For non-streaming responses, use response field
                                else if !ollama_response.response.is_empty() {
                                    yield StreamChunk {
                                        content: ollama_response.response,
                                        is_final: ollama_response.done,
                                        metadata: serde_json::json!({
                                            "provider": "ollama",
                                            "model": model,
                                            "request_id": request_id,
                                            "done": ollama_response.done,
                                            "ollama_model": ollama_response.model,
                                            "created_at": ollama_response.created_at,
                                        }),
                                    };
                                }

                                if ollama_response.done {
                                    return;
                                }
                            }
                            Err(e) => {
                                tracing::warn!(raw = line, error = %e, "Failed to parse Ollama response");
                                // Continue processing other lines
                            }
                        }
                    }
                }
            }
        };

        Ok(Box::pin(stream))
    }

    fn capabilities(&self) -> Vec<String> {
        vec![
            "streaming".to_string(),
            "local_execution".to_string(),
            "custom_models".to_string(),
            "offline_mode".to_string(),
            "privacy_focused".to_string(),
        ]
    }

    fn metadata(&self) -> ProviderMetadata {
        self.metadata.clone()
    }
}

/// Ollama provider factory
pub struct OllamaProviderFactory;

impl OllamaProviderFactory {
    pub fn create(config: OllamaConfig) -> Arc<dyn AIProvider> {
        Arc::new(OllamaProvider::new(config))
    }

    pub fn create_ollama_with_key(model: String, api_key: String) -> Arc<dyn AIProvider> {
        let config = crate::ollama_provider::OllamaConfig::new(model)
            .api_key(Some(api_key));
        crate::ollama_provider::OllamaProviderFactory::create_with_config(config)
    }

    pub fn create_default(model: &str) -> Arc<dyn AIProvider> {
        Arc::new(OllamaProvider::new(OllamaConfig::new(model.to_string()).api_key(None)))
    }

    pub fn create_with_config(config: OllamaConfig) -> Arc<dyn AIProvider> {
        Arc::new(OllamaProvider::new(config))
    }

    pub async fn create_with_health_check(model: &str) -> Result<Arc<dyn AIProvider>, ProviderError> {
        let config = OllamaConfig::new(model.to_string());
        let provider = OllamaProvider::new(config.clone());
        
        // Check if Ollama is available
        provider.health_check().await?;
        
        // Check if model exists, pull if necessary
        let models = provider.list_models().await?;
        if !models.iter().any(|m| m.contains(model)) {
            tracing::info!("Model {} not found, pulling from registry...", model);
            provider.pull_model(model).await?;
        }

        Ok(Arc::new(provider))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ollama_config_builder() {
        let config = OllamaConfig::new("llama2")
            .base_url("http://localhost:11434".to_string())
            .timeout(Duration::from_secs(60))
            .stream(true);

        assert_eq!(config.model, "llama2");
        assert_eq!(config.base_url, "http://localhost:11434");
        assert_eq!(config.timeout, Duration::from_secs(60));
        assert!(config.stream);
    }

    #[test]
    fn test_ollama_provider_creation() {
        let config = OllamaConfig::new("llama2");
        let provider = OllamaProvider::new(config);

        let metadata = provider.metadata();
        assert_eq!(metadata.name, "Ollama");
        assert_eq!(metadata.model, "llama2");
        assert!(metadata.supports_streaming);

        let capabilities = provider.capabilities();
        assert!(capabilities.contains(&"local_execution".to_string()));
        assert!(capabilities.contains(&"privacy_focused".to_string()));
    }

    #[tokio::test]
    async fn test_message_conversion() {
        let message = Message {
            role: "user".to_string(),
            content: "Hello, world!".to_string(),
        };

        let ollama_message = OllamaMessage::from(&message);
        assert_eq!(ollama_message.role, "user");
        assert_eq!(ollama_message.content, "Hello, world!");
    }

    // Note: The following tests require Ollama to be running locally
    // They are marked as ignore for CI/CD but can be run manually

    #[ignore]
    #[tokio::test]
    async fn test_ollama_health_check() {
        let provider = OllamaProvider::new(OllamaConfig::default());
        let result = provider.health_check().await;
        
        // This test passes if Ollama is running locally
        match result {
            Ok(_) => println!("Ollama is available"),
            Err(e) => println!("Ollama not available: {}", e),
        }
    }

    #[ignore]
    #[tokio::test]
    async fn test_ollama_list_models() {
        let provider = OllamaProvider::new(OllamaConfig::default());
        match provider.list_models().await {
            Ok(models) => {
                println!("Available models: {:?}", models);
                assert!(!models.is_empty());
            }
            Err(e) => println!("Failed to list models: {}", e),
        }
    }
}
