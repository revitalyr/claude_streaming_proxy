//! Claude Streaming Proxy Library
//! 
//! A production-grade async streaming proxy for Anthropic Claude API with real-time
//! Server-Sent Events (SSE) delivery.
//! 
//! ## Features
//! 
//! - Async streaming with SSE
//! - Rate limiting per client
//! - Global concurrency control
//! - Production-ready error handling
//! - Zero-copy streaming architecture
//! 
//! ## Quick Start
//! 
//! ```rust,no_run
//! use claude_streaming_proxy::{ClaudeProxy, ProxyConfig};
//! 
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let config = ProxyConfig::builder()
//!         .api_key("your-api-key")
//!         .port(3000)
//!         .build()?;
//!     
//!     let proxy = ClaudeProxy::new(config);
//!     proxy.serve().await?;
//!     Ok(())
//! }
//! ```

pub mod config;
pub mod handlers;
pub mod errors;
pub mod rate_limiter;
pub mod traits;
// pub mod plugins;  // Temporarily disabled due to compilation issues
pub mod claude_provider;
pub mod openai_provider;
pub mod providers;
// pub mod ffi;  // Temporarily disabled due to compilation issues
// pub mod enhanced_proxy;  // Temporarily disabled due to compilation issues
pub mod simple_plugins;
pub mod ollama_provider;

use crate::{
    handlers::{chat, health, stream_chat},
};
use axum::{routing::get, routing::post, Router};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};
use crate::traits::AIProvider;

/// Re-export main types for convenience
pub use crate::traits::Message;
pub use crate::errors::{AppError, Result};
pub use crate::rate_limiter::RateLimiter;

/// Configuration for the Claude proxy
#[derive(Debug, Clone)]
pub struct ProxyConfig {
    pub api_key: String,
    pub port: u16,
    pub rate_limit_per_minute: u32,
    pub max_concurrent_requests: usize,
    pub model: String,
}

impl ProxyConfig {
    /// Create a new config builder
    pub fn builder() -> ProxyConfigBuilder {
        ProxyConfigBuilder::default()
    }
}

/// Builder for ProxyConfig
#[derive(Debug, Default)]
pub struct ProxyConfigBuilder {
    api_key: Option<String>,
    port: Option<u16>,
    rate_limit_per_minute: Option<u32>,
    max_concurrent_requests: Option<usize>,
    model: Option<String>,
}

impl ProxyConfigBuilder {
    pub fn api_key<S: Into<String>>(mut self, key: S) -> Self {
        self.api_key = Some(key.into());
        self
    }

    pub fn port(mut self, port: u16) -> Self {
        self.port = Some(port);
        self
    }

    pub fn rate_limit_per_minute(mut self, limit: u32) -> Self {
        self.rate_limit_per_minute = Some(limit);
        self
    }

    pub fn max_concurrent_requests(mut self, max: usize) -> Self {
        self.max_concurrent_requests = Some(max);
        self
    }

    pub fn model<S: Into<String>>(mut self, model: S) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn build(self) -> Result<ProxyConfig> {
        Ok(ProxyConfig {
            api_key: self.api_key.ok_or_else(|| {
                AppError::InvalidRequest("API key is required".to_string())
            })?,
            port: self.port.unwrap_or(3000),
            rate_limit_per_minute: self.rate_limit_per_minute.unwrap_or(20),
            max_concurrent_requests: self.max_concurrent_requests.unwrap_or(50),
            model: self.model.unwrap_or_else(|| "claude-sonnet-4-20250514".to_string()),
        })
    }
}

/// Shared application state
#[derive(Clone, Debug)]
pub struct AppState {
    pub provider: std::sync::Arc<dyn crate::traits::AIProvider>,
    pub rate_limiter: RateLimiter,
}

/// Main Claude proxy service
#[derive(Debug, Clone)]
pub struct ClaudeProxy {
    config: ProxyConfig,
    provider: Option<Arc<dyn AIProvider>>,
}

impl ClaudeProxy {
    /// Create a new proxy with the given configuration
    pub fn new(config: ProxyConfig) -> Self {
        Self { config, provider: None }
    }

    /// Create a new proxy with the given configuration and provider
    pub fn with_provider(config: ProxyConfig, provider: Arc<dyn AIProvider>) -> Self {
        Self { config, provider: Some(provider) }
    }

    /// Get the router for embedding in existing applications
    pub fn router(&self) -> Router {
        let rate_limiter = RateLimiter::new(
            self.config.rate_limit_per_minute,
            60, // window in seconds
            self.config.max_concurrent_requests,
        );

        // Use stored provider if available, otherwise create default Claude provider
        let provider = self.provider.clone().unwrap_or_else(|| {
            crate::providers::ProviderFactory::create_claude(
                self.config.api_key.clone(),
                self.config.model.clone(),
            )
        });

        let state = AppState {
            provider,
            rate_limiter,
        };

        Router::new()
            .route("/health", get(health))
            .route("/chat", post(chat))
            .route("/chat/stream", post(stream_chat))
            .with_state(state)
            .layer(TraceLayer::new_for_http())
            .layer(CorsLayer::permissive())
    }

    /// Start the proxy server
    pub async fn serve(&self) -> Result<()> {
        // Initialize logging
        tracing_subscriber::registry()
            .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
            .with(tracing_subscriber::fmt::layer())
            .init();

        let router = self.router();
        let addr = SocketAddr::from(([0, 0, 0, 0], self.config.port));

        tracing::info!("Claude Proxy listening on {}", addr);

        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, router).await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ProviderFactory;
    use crate::traits::AIProvider;

    #[test]
    fn test_proxy_config_builder() {
        let config = ProxyConfig::builder()
            .api_key("test-key")
            .port(8080)
            .rate_limit_per_minute(10)
            .max_concurrent_requests(25)
            .model("claude-3-haiku-20240307")
            .build()
            .unwrap();

        assert_eq!(config.api_key, "test-key");
        assert_eq!(config.port, 8080);
        assert_eq!(config.rate_limit_per_minute, 10);
        assert_eq!(config.max_concurrent_requests, 25);
        assert_eq!(config.model, "claude-3-haiku-20240307");
    }

    #[test]
    fn test_proxy_config_builder_defaults() {
        let config = ProxyConfig::builder()
            .api_key("test-key")
            .build()
            .unwrap();

        assert_eq!(config.port, 3000);
        assert_eq!(config.rate_limit_per_minute, 20);
        assert_eq!(config.max_concurrent_requests, 50);
        assert_eq!(config.model, "claude-sonnet-4-20250514");
    }

    #[test]
    fn test_proxy_config_builder_missing_api_key() {
        let result = ProxyConfig::builder().build();
        assert!(result.is_err());
    }

    // Helper function to create a test AppState
    fn test_app_state() -> AppState {
        let provider = ProviderFactory::create_claude("test-key".to_string(), "test-model".to_string());
        let rate_limiter = RateLimiter::new(100, 60, 10);
        AppState { provider, rate_limiter }
    }

    #[tokio::test]
    async fn health_endpoint_returns_200() {
        let app = ClaudeProxy::new(ProxyConfig::builder().api_key("test").build().unwrap()).router();
        let req = Request::builder().uri("/health").body(Body::empty()).unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn unknown_route_returns_404() {
        let app = ClaudeProxy::new(ProxyConfig::builder().api_key("test").build().unwrap()).router();
        let req = Request::builder().uri("/does-not-exist").body(Body::empty()).unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }
}
