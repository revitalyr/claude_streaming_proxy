//! AI provider implementations using the trait system
//! 
//! This module contains implementations of various AI providers
//! using the trait-based architecture.

use crate::traits::*;
use async_trait::async_trait;
use futures::{Stream, StreamExt};
use std::pin::Pin;
use std::sync::Arc;

/// Claude AI provider implementation
pub struct ClaudeProvider {
    client: crate::claude_client::ClaudeClient,
    metadata: ProviderMetadata,
}

impl ClaudeProvider {
    pub fn new(api_key: String, model: String) -> Self {
        let metadata = ProviderMetadata {
            name: "Claude".to_string(),
            model: model.clone(),
            max_tokens: 4096,
            supports_streaming: true,
        };

        Self {
            client: crate::claude_client::ClaudeClient::new(api_key).with_model(model),
            metadata,
        }
    }
}

#[async_trait]
impl AIProvider for ClaudeProvider {
    async fn stream_chat(
        &self,
        messages: &[Message],
        system: Option<&str>,
        max_tokens: u32,
        context: &PluginContext,
    ) -> Result<Pin<Box<dyn Stream<Item = std::result::Result<StreamChunk, ProviderError>> + Send>>, ProviderError> {
        // Convert our Message type to the client's Message type
        let client_messages: Vec<crate::claude_client::Message> = messages
            .iter()
            .map(|m| crate::claude_client::Message {
                role: m.role.clone(),
                content: m.content.clone(),
            })
            .collect();

        let stream = self.client.clone().stream_chat(
            client_messages,
            system.map(|s| s.to_string()),
            max_tokens,
        );

        let mapped_stream = stream.map(|result| match result {
            Ok(text) => Ok(StreamChunk {
                content: text,
                is_final: false,
                metadata: serde_json::json!({
                    "provider": "claude",
                    "model": self.metadata.model,
                    "request_id": context.request_id,
                }),
            }),
            Err(e) => Err(ProviderError::Api(e.to_string())),
        });

        Ok(Box::pin(mapped_stream))
    }

    fn capabilities(&self) -> Vec<String> {
        vec![
            "streaming".to_string(),
            "system_messages".to_string(),
            "rate_limiting".to_string(),
        ]
    }

    fn metadata(&self) -> ProviderMetadata {
        self.metadata.clone()
    }
}

/// OpenAI provider implementation (placeholder)
pub struct OpenAIProvider {
    api_key: String,
    metadata: ProviderMetadata,
}

impl OpenAIProvider {
    pub fn new(api_key: String, model: String) -> Self {
        let metadata = ProviderMetadata {
            name: "OpenAI".to_string(),
            model: model.clone(),
            max_tokens: 4096,
            supports_streaming: true,
        };

        Self { api_key, metadata }
    }
}

#[async_trait]
impl AIProvider for OpenAIProvider {
    async fn stream_chat(
        &self,
        messages: &[Message],
        system: Option<&str>,
        max_tokens: u32,
        context: &PluginContext,
    ) -> Result<Pin<Box<dyn Stream<Item = std::result::Result<StreamChunk, ProviderError>> + Send>>, ProviderError> {
        // Placeholder implementation
        Err(ProviderError::Configuration("OpenAI provider not implemented".to_string()))
    }

    fn capabilities(&self) -> Vec<String> {
        vec![
            "streaming".to_string(),
            "function_calling".to_string(),
            "vision".to_string(),
        ]
    }

    fn metadata(&self) -> ProviderMetadata {
        self.metadata.clone()
    }
}

/// Provider factory
pub struct ProviderFactory;

impl ProviderFactory {
    pub fn create_claude(api_key: String, model: String) -> Arc<dyn AIProvider> {
        Arc::new(ClaudeProvider::new(api_key, model))
    }

    pub fn create_openai(api_key: String, model: String) -> Arc<dyn AIProvider> {
        Arc::new(OpenAIProvider::new(api_key, model))
    }

    pub fn create_ollama(model: String) -> Arc<dyn AIProvider> {
        crate::ollama_provider::OllamaProviderFactory::create_default(&model)
    }

    pub async fn create_ollama_with_health_check(model: String) -> Result<Arc<dyn AIProvider>, ProviderError> {
        crate::ollama_provider::OllamaProviderFactory::create_with_health_check(&model).await
    }

    pub fn create_from_config(
        provider_type: &str,
        config: serde_json::Value,
    ) -> Result<Arc<dyn AIProvider>, ProviderError> {
        match provider_type {
            "claude" => {
                let api_key = config.get("api_key")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ProviderError::Configuration("Missing api_key".to_string()))?
                    .to_string();
                
                let model = config.get("model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("claude-sonnet-4-20250514")
                    .to_string();

                Ok(Self::create_claude(api_key, model))
            }
            "openai" => {
                let api_key = config.get("api_key")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| ProviderError::Configuration("Missing api_key".to_string()))?
                    .to_string();
                
                let model = config.get("model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("gpt-4")
                    .to_string();

                Ok(Self::create_openai(api_key, model))
            }
            "ollama" => {
                let model = config.get("model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("llama2")
                    .to_string();

                let base_url = config.get("base_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("http://localhost:11434")
                    .to_string();

                let ollama_config = crate::ollama_provider::OllamaConfig::new(model)
                    .base_url(base_url);

                Ok(Arc::new(crate::ollama_provider::OllamaProvider::new(ollama_config)))
            }
            _ => Err(ProviderError::Configuration(format!("Unknown provider: {}", provider_type))),
        }
    }
}

/// Provider registry
pub struct ProviderRegistry {
    providers: dashmap::DashMap<String, Arc<dyn AIProvider>>,
    default_provider: Option<String>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: dashmap::DashMap::new(),
            default_provider: None,
        }
    }

    pub fn register(&mut self, name: String, provider: Arc<dyn AIProvider>) {
        self.providers.insert(name, provider);
    }

    pub fn set_default(&mut self, name: String) {
        self.default_provider = Some(name);
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn AIProvider>> {
        self.providers.get(name).map(|p| p.clone())
    }

    pub fn get_default(&self) -> Option<Arc<dyn AIProvider>> {
        self.default_provider.as_ref()
            .and_then(|name| self.get(name))
    }

    pub fn list(&self) -> Vec<String> {
        self.providers.iter().map(|entry| entry.key().clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_claude_provider() {
        let provider = ClaudeProvider::new(
            "test-key".to_string(),
            "claude-sonnet-4-20250514".to_string(),
        );

        let metadata = provider.metadata();
        assert_eq!(metadata.name, "Claude");
        assert_eq!(metadata.model, "claude-sonnet-4-20250514");
        assert!(metadata.supports_streaming);

        let capabilities = provider.capabilities();
        assert!(capabilities.contains(&"streaming".to_string()));
    }

    #[tokio::test]
    async fn test_provider_factory() {
        let config = serde_json::json!({
            "api_key": "test-key",
            "model": "claude-sonnet-4-20250514"
        });

        let provider = ProviderFactory::create_from_config("claude", config);
        assert!(provider.is_ok());

        let provider = ProviderFactory::create_from_config("unknown", serde_json::json!({}));
        assert!(provider.is_err());
    }

    #[tokio::test]
    async fn test_provider_registry() {
        let mut registry = ProviderRegistry::new();
        
        let provider = ProviderFactory::create_claude(
            "test-key".to_string(),
            "claude-sonnet-4-20250514".to_string(),
        );
        
        registry.register("claude".to_string(), provider);
        registry.set_default("claude".to_string());

        let retrieved = registry.get("claude");
        assert!(retrieved.is_some());

        let default = registry.get_default();
        assert!(default.is_some());

        let providers = registry.list();
        assert_eq!(providers.len(), 1);
        assert!(providers.contains(&"claude".to_string()));
    }
}
