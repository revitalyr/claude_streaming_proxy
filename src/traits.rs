//! Core traits for the Claude Streaming Proxy
//! 
//! This module defines the fundamental abstractions that enable
//! extensible architecture and plugin support.

use async_trait::async_trait;
use futures::Stream;
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use std::sync::Arc;

/// Core message structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

/// Streaming response data
#[derive(Debug, Clone)]
pub struct StreamChunk {
    pub content: String,
    pub is_final: bool,
    pub metadata: serde_json::Value,
}

/// Plugin metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMetadata {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub capabilities: Vec<String>,
}

/// Plugin execution context
#[derive(Debug, Clone)]
pub struct PluginContext {
    pub request_id: String,
    pub client_id: String,
    pub metadata: serde_json::Value,
}

/// Trait for AI providers (Claude, OpenAI, etc.)
#[async_trait]
pub trait AIProvider: Send + Sync {
    /// Stream chat completion
    async fn stream_chat<'life0>(
        &self,
        messages: &[Message],
        system: Option<&str>,
        max_tokens: u32,
        context: &'life0 PluginContext,
    ) -> Result<Pin<Box<dyn Stream<Item = std::result::Result<StreamChunk, ProviderError>> + Send + 'life0>>, ProviderError>;

    /// Get provider capabilities
    fn capabilities(&self) -> Vec<String>;

    /// Get provider metadata
    fn metadata(&self) -> ProviderMetadata;
}

/// Provider metadata
#[derive(Debug, Clone)]
pub struct ProviderMetadata {
    pub name: String,
    pub model: String,
    pub max_tokens: u32,
    pub supports_streaming: bool,
}

/// Provider errors
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("API error: {0}")]
    Api(String),
    
    #[error("Rate limit exceeded: retry after {retry_after}s")]
    RateLimit { retry_after: u64 },
    
    #[error("Invalid request: {0}")]
    InvalidRequest(String),
    
    #[error("Stream error: {0}")]
    Stream(String),
    
    #[error("Authentication failed")]
    Authentication,
    
    #[error("Network error: {0}")]
    Network(String),
    
    #[error("Configuration error: {0}")]
    Configuration(String),
}

/// Trait for message processing plugins
#[async_trait]
pub trait MessagePlugin: Send + Sync {
    /// Process incoming messages before sending to AI
    async fn process_input(
        &self,
        messages: Vec<Message>,
        context: &PluginContext,
    ) -> Result<Vec<Message>, PluginError>;

    /// Process outgoing responses from AI
    async fn process_output(
        &self,
        chunk: StreamChunk,
        context: &PluginContext,
    ) -> Result<StreamChunk, PluginError>;

    /// Get plugin metadata
    fn metadata(&self) -> PluginMetadata;

    /// Check if plugin should handle this request
    fn should_handle(&self, _context: &PluginContext) -> bool {
        true
    }
}

/// Trait for authentication plugins
#[async_trait]
pub trait AuthPlugin: Send + Sync {
    /// Authenticate incoming request
    async fn authenticate(
        &self,
        headers: &[(&str, &str)],
        context: &PluginContext,
    ) -> Result<AuthResult, PluginError>;

    /// Get plugin metadata
    fn metadata(&self) -> PluginMetadata;
}

/// Authentication result
#[derive(Debug, Clone)]
pub enum AuthResult {
    Success { user_id: String, permissions: Vec<String> },
    Failure { reason: String },
    RateLimit { retry_after: u64 },
}

/// Trait for rate limiting plugins
#[async_trait]
pub trait RateLimitPlugin: Send + Sync {
    /// Check rate limit for client
    async fn check_rate_limit(
        &self,
        client_id: &str,
        request: &RateLimitRequest,
    ) -> Result<RateLimitResult, PluginError>;

    /// Get plugin metadata
    fn metadata(&self) -> PluginMetadata;
}

/// Rate limit request
#[derive(Debug, Clone)]
pub struct RateLimitRequest {
    pub client_id: String,
    pub endpoint: String,
    pub request_size: usize,
}

/// Rate limit result
#[derive(Debug, Clone)]
pub enum RateLimitResult {
    Allowed,
    Denied { retry_after: u64, reason: String },
}

/// Trait for logging plugins
#[async_trait]
pub trait LoggingPlugin: Send + Sync {
    /// Log request
    async fn log_request(
        &self,
        request: &LogEntry,
        context: &PluginContext,
    ) -> Result<(), PluginError>;

    /// Log response
    async fn log_response(
        &self,
        response: &LogEntry,
        context: &PluginContext,
    ) -> Result<(), PluginError>;

    /// Get plugin metadata
    fn metadata(&self) -> PluginMetadata;
}

/// Log entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub level: LogLevel,
    pub message: String,
    pub metadata: serde_json::Value,
}

/// Log levels
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Plugin errors
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("Plugin not found: {0}")]
    NotFound(String),
    
    #[error("Plugin initialization failed: {0}")]
    Initialization(String),
    
    #[error("Plugin execution failed: {0}")]
    Execution(String),
    
    #[error("Plugin configuration error: {0}")]
    Configuration(String),
    
    #[error("Plugin communication error: {0}")]
    Communication(String),
    
    #[error("Plugin timeout")]
    Timeout,
}

/// Trait for plugin manager
#[async_trait]
pub trait PluginManager: Send + Sync {
    /// Load a plugin
    async fn load_plugin(&mut self, plugin_path: &str) -> Result<(), PluginError>;

    /// Unload a plugin
    async fn unload_plugin(&mut self, plugin_name: &str) -> Result<(), PluginError>;

    /// Get loaded plugins count
    fn get_plugins_count(&self) -> usize;

    /// Get plugin names
    fn get_plugin_names(&self) -> Vec<String>;
}

/// Base plugin trait
pub trait Plugin: Send + Sync {
    /// Get plugin metadata
    fn metadata(&self) -> PluginMetadata;

    /// Initialize plugin
    fn initialize(&mut self, config: serde_json::Value) -> Result<(), PluginError>;

    /// Cleanup plugin
    fn cleanup(&mut self) -> Result<(), PluginError>;

    /// Get plugin type
    fn plugin_type(&self) -> PluginType;
}

/// Plugin types
#[derive(Debug, Clone, PartialEq)]
pub enum PluginType {
    Message,
    Auth,
    RateLimit,
    Logging,
    Custom(String),
}

/// Trait for plugin registry
pub trait PluginRegistry: Send + Sync {
    /// Register a plugin
    fn register_plugin(&mut self, plugin: Box<dyn Plugin>) -> Result<(), PluginError>;

    /// Get plugin by name
    fn get_plugin(&self, name: &str) -> Option<&dyn Plugin>;

    /// Get plugins by type
    fn get_plugins_by_type(&self, plugin_type: &PluginType) -> Vec<&dyn Plugin>;

    /// Unregister plugin
    fn unregister_plugin(&mut self, name: &str) -> Result<(), PluginError>;
}

/// Trait for configuration management
pub trait ConfigurationProvider: Send + Sync {
    /// Get configuration value
    fn get(&self, key: &str) -> Option<serde_json::Value>;

    /// Set configuration value
    fn set(&mut self, key: &str, value: serde_json::Value) -> Result<(), ConfigError>;

    /// Get all configuration
    fn get_all(&self) -> serde_json::Value;

    /// Reload configuration
    fn reload(&mut self) -> Result<(), ConfigError>;
}

/// Configuration errors
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Key not found: {0}")]
    KeyNotFound(String),

    #[error("Invalid value: {0}")]
    InvalidValue(String),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}
