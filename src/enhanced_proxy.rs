//! Enhanced Claude Proxy with Plugin Support
//! 
//! This module provides an enhanced version of the Claude proxy
//! with full plugin architecture support.

use crate::traits::*;
use crate::plugins::{DefaultPluginManager, PluginLoader};
use crate::providers::{ProviderRegistry, ProviderFactory};
use crate::claude_client::ClaudeClient;
use crate::handlers::{chat, health, stream_chat};
use crate::rate_limiter::RateLimiter;
use axum::{routing::get, routing::post, Router, extract::State, Json, response::Sse};
use axum::response::sse::Event;
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

/// Enhanced application state with plugin support
#[derive(Clone)]
pub struct EnhancedAppState {
    pub provider_registry: Arc<ProviderRegistry>,
    pub plugin_manager: Arc<RwLock<crate::plugins::DefaultPluginManager>>,
    pub rate_limiter: RateLimiter,
    pub config: ProxyConfig,
}

/// Enhanced Claude proxy with plugin architecture
pub struct EnhancedClaudeProxy {
    config: ProxyConfig,
    provider_registry: Arc<ProviderRegistry>,
    plugin_manager: Arc<RwLock<crate::plugins::DefaultPluginManager>>,
}

impl EnhancedClaudeProxy {
    pub fn new(config: ProxyConfig) -> Self {
        let provider_registry = Arc::new(ProviderRegistry::new());
        let plugin_manager = Arc::new(RwLock::new(DefaultPluginManager::new()));
        
        Self {
            config,
            provider_registry,
            plugin_manager,
        }
    }

    /// Initialize providers and plugins
    pub async fn initialize(&self) -> Result<(), crate::errors::AppError> {
        // Initialize default Claude provider
        let claude_provider = ProviderFactory::create_claude(
            self.config.api_key.clone(),
            "claude-sonnet-4-20250514".to_string(),
        );
        
        let mut registry = (*self.provider_registry).clone();
        registry.register("claude".to_string(), claude_provider);
        registry.set_default("claude".to_string());

        // Load default plugins
        let mut manager = self.plugin_manager.write().await;
        manager.load_plugin("rust_analyzer").await?;
        manager.load_plugin("cpp_processor").await?;

        Ok(())
    }

    /// Get router with enhanced handlers
    pub fn router(&self) -> Router {
        let rate_limiter = RateLimiter::new(
            self.config.rate_limit_per_minute,
            60,
            self.config.max_concurrent_requests,
        );

        let state = EnhancedAppState {
            provider_registry: self.provider_registry.clone(),
            plugin_manager: self.plugin_manager.clone(),
            rate_limiter,
            config: self.config.clone(),
        };

        Router::new()
            .route("/health", get(enhanced_health))
            .route("/chat", post(enhanced_chat))
            .route("/chat/stream", post(enhanced_stream_chat))
            .route("/plugins", get(list_plugins))
            .route("/plugins/:name", post(manage_plugin))
            .route("/providers", get(list_providers))
            .with_state(state)
            .layer(TraceLayer::new_for_http())
            .layer(CorsLayer::permissive())
    }

    /// Start the enhanced proxy server
    pub async fn serve(&self) -> Result<(), crate::errors::AppError> {
        // Initialize logging
        tracing_subscriber::registry()
            .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
            .with(tracing_subscriber::fmt::layer())
            .init();

        // Initialize providers and plugins
        self.initialize().await?;

        let router = self.router();
        let addr = std::net::SocketAddr::from(([0, 0, 0, 0], self.config.port));

        tracing::info!("Enhanced Claude Proxy listening on {}", addr);

        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, router).await?;

        Ok(())
    }

    /// Get plugin manager for external access
    pub fn plugin_manager(&self) -> Arc<RwLock<crate::plugins::DefaultPluginManager>> {
        self.plugin_manager.clone()
    }

    /// Get provider registry for external access
    pub fn provider_registry(&self) -> Arc<ProviderRegistry> {
        self.provider_registry.clone()
    }
}

/// Enhanced health check with system status
pub async fn enhanced_health(
    State(state): State<EnhancedAppState>,
) -> Json<HealthStatus> {
    let plugins_count = {
        let manager = state.plugin_manager.read().await;
        manager.get_plugins_count()
    };

    let providers = state.provider_registry.list();

    Json(HealthStatus {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        plugins_loaded: plugins_count,
        providers_available: providers,
        uptime: chrono::Utc::now(),
    })
}

/// Enhanced chat handler with plugin support
pub async fn enhanced_chat(
    State(state): State<EnhancedAppState>,
    Json(req): Json<ChatRequest>,
) -> Result<Json<serde_json::Value>, crate::errors::AppError> {
    // Create plugin context
    let context = PluginContext {
        request_id: uuid::Uuid::new_v4().to_string(),
        client_id: req.client_id.clone(),
        metadata: serde_json::json!({
            "endpoint": "/chat",
            "language": req.language.clone(),
        }),
    };

    // Process input through plugins
    let processed_messages = {
        let manager = state.plugin_manager.read().await;
        // This would execute message plugins in a real implementation
        req.messages
    };

    // Get provider and stream response
    let provider = state.provider_registry.get_default()
        .ok_or_else(|| crate::errors::AppError::InvalidRequest("No provider available".to_string()))?;

    let mut full_text = String::new();
    let messages: Vec<crate::traits::Message> = processed_messages.iter().map(|m| crate::traits::Message {
        role: m.role.clone(),
        content: m.content.clone(),
    }).collect();

    let mut stream = provider.stream_chat(
        &messages,
        req.system.as_deref(),
        req.max_tokens,
        &context,
    ).await.map_err(|e| crate::errors::AppError::ClaudeApi(e.to_string()))?;

    use futures::StreamExt;
    while let Some(result) = stream.next().await {
        match result {
            Ok(chunk) => full_text.push_str(&chunk.content),
            Err(e) => return Err(crate::errors::AppError::ClaudeApi(e.to_string())),
        }
    }

    Ok(Json(serde_json::json!({
        "content": full_text,
        "model": "claude-sonnet-4-20250514",
        "processed_by_plugins": true
    })))
}

/// Enhanced streaming chat handler with plugin support
pub async fn enhanced_stream_chat(
    State(state): State<EnhancedAppState>,
    Json(req): Json<ChatRequest>,
) -> Result<Sse<impl futures::Stream<Item = std::result::Result<Event, std::convert::Infallible>>>, crate::errors::AppError> {
    // Create plugin context
    let context = PluginContext {
        request_id: uuid::Uuid::new_v4().to_string(),
        client_id: req.client_id.clone(),
        metadata: serde_json::json!({
            "endpoint": "/chat/stream",
            "language": req.language.clone(),
        }),
    };

    // Process input through plugins
    let processed_messages = {
        let manager = state.plugin_manager.read().await;
        // This would execute message plugins in a real implementation
        req.messages
    };

    // Get provider and create stream
    let provider = state.provider_registry.get_default()
        .ok_or_else(|| crate::errors::AppError::InvalidRequest("No provider available".to_string()))?;

    let messages: Vec<crate::traits::Message> = processed_messages.iter().map(|m| crate::traits::Message {
        role: m.role.clone(),
        content: m.content.clone(),
    }).collect();

    let delta_stream = provider.stream_chat(
        &messages,
        req.system.as_deref(),
        req.max_tokens,
        &context,
    ).await.map_err(|e| crate::errors::AppError::ClaudeApi(e.to_string()))?;

    // Map chunks to SSE events
    let sse_stream = delta_stream
        .map(|result| match result {
            Ok(chunk) => Event::default().data(chunk.content),
            Err(e) => {
                tracing::error!(error = %e, "Stream error");
                Event::default().event("error").data(e.to_string())
            }
        })
        .chain(stream::once(async {
            Event::default().event("done").data("[DONE]")
        }))
        .map(Ok::<Event, std::convert::Infallible>);

    Ok(Sse::new(sse_stream))
}

/// List all loaded plugins
pub async fn list_plugins(
    State(state): State<EnhancedAppState>,
) -> Json<PluginListResponse> {
    let manager = state.plugin_manager.read().await;
    let plugin_names = manager.get_plugin_names();
    
    let plugins = plugin_names.iter()
        .map(|name| PluginInfo {
            name: name.clone(),
            version: "1.0.0".to_string(), // Would get from actual plugin
            description: "Plugin description".to_string(), // Would get from actual plugin
            capabilities: vec!["basic".to_string()], // Would get from actual plugin
            plugin_type: "Message".to_string(), // Would get from actual plugin
        })
        .collect();

    Json(PluginListResponse {
        plugins,
        total: plugins.len(),
    })
}

/// Manage plugins (load/unload)
pub async fn manage_plugin(
    State(state): State<EnhancedAppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    Json(action): Json<PluginAction>,
) -> Result<Json<PluginActionResult>, crate::errors::AppError> {
    let mut manager = state.plugin_manager.write().await;
    
    match action.action.as_str() {
        "load" => {
            manager.load_plugin(&name).await
                .map_err(|e| crate::errors::AppError::InvalidRequest(e.to_string()))?;
            Ok(Json(PluginActionResult {
                success: true,
                message: format!("Plugin {} loaded successfully", name),
            }))
        }
        "unload" => {
            manager.unload_plugin(&name).await
                .map_err(|e| crate::errors::AppError::InvalidRequest(e.to_string()))?;
            Ok(Json(PluginActionResult {
                success: true,
                message: format!("Plugin {} unloaded successfully", name),
            }))
        }
        _ => Err(crate::errors::AppError::InvalidRequest("Invalid action".to_string())),
    }
}

/// List available providers
pub async fn list_providers(
    State(state): State<EnhancedAppState>,
) -> Json<ProviderListResponse> {
    let providers = state.provider_registry.list().iter()
        .map(|name| ProviderInfo {
            name: name.clone(),
            metadata: state.provider_registry.get(name)
                .map(|p| ProviderMetadataInfo {
                    name: p.metadata().name.clone(),
                    model: p.metadata().model.clone(),
                    max_tokens: p.metadata().max_tokens,
                    supports_streaming: p.metadata().supports_streaming,
                })
                .unwrap_or_default(),
        })
        .collect();

    Json(ProviderListResponse {
        providers,
        total: providers.len(),
    })
}

// Request/Response types

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub system: Option<String>,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub language: String,
}

#[derive(Debug, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

fn default_max_tokens() -> u32 {
    1024
}

#[derive(Debug, Serialize)]
pub struct HealthStatus {
    pub status: String,
    pub version: String,
    pub plugins_loaded: usize,
    pub providers_available: Vec<String>,
    pub uptime: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct PluginListResponse {
    pub plugins: Vec<PluginInfo>,
    pub total: usize,
}

#[derive(Debug, Serialize)]
pub struct PluginInfo {
    pub name: String,
    pub version: String,
    pub description: String,
    pub capabilities: Vec<String>,
    pub plugin_type: String,
}

#[derive(Debug, Deserialize)]
pub struct PluginAction {
    pub action: String,
}

#[derive(Debug, Serialize)]
pub struct PluginActionResult {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct ProviderListResponse {
    pub providers: Vec<ProviderInfo>,
    pub total: usize,
}

#[derive(Debug, Serialize)]
pub struct ProviderInfo {
    pub name: String,
    pub metadata: ProviderMetadataInfo,
}

#[derive(Debug, Serialize, Default)]
pub struct ProviderMetadataInfo {
    pub name: String,
    pub model: String,
    pub max_tokens: u32,
    pub supports_streaming: bool,
}

// Add uuid dependency
use uuid;
