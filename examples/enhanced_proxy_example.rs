//! Enhanced Claude Proxy Example
//! 
//! This example demonstrates how to use the enhanced Claude proxy
//! with plugin support and multiple providers.

use claude_streaming_proxy::enhanced_proxy::*;
use claude_streaming_proxy::traits::*;
use claude_streaming_proxy::plugins::*;
use claude_streaming_proxy::providers::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    // Create enhanced proxy configuration
    let config = ProxyConfig::builder()
        .api_key("your-api-key-here")
        .port(3000)
        .rate_limit_per_minute(20)
        .max_concurrent_requests(50)
        .build()?;

    // Create enhanced proxy
    let proxy = EnhancedClaudeProxy::new(config);

    // Initialize the proxy (loads providers and plugins)
    proxy.initialize().await?;

    println!("Enhanced Claude Proxy initialized successfully!");
    println!("Available providers: {:?}", proxy.provider_registry().list());
    
    // List loaded plugins
    {
        let manager = proxy.plugin_manager().read().await;
        println!("Loaded plugins: {}", manager.get_plugins().len());
    }

    // Start the server
    println!("Starting enhanced proxy server on port 3000...");
    println!("Available endpoints:");
    println!("  GET  /health - Health check with system status");
    println!("  POST /chat - Enhanced chat with plugin support");
    println!("  POST /chat/stream - Enhanced streaming chat");
    println!("  GET  /plugins - List all loaded plugins");
    println!("  POST /plugins/:name - Manage plugins (load/unload)");
    println!("  GET  /providers - List available providers");

    proxy.serve().await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_enhanced_proxy_creation() {
        let config = ProxyConfig::builder()
            .api_key("test-key")
            .port(3001)
            .build()
            .unwrap();

        let proxy = EnhancedClaudeProxy::new(config);
        
        // Test initialization
        let result = proxy.initialize().await;
        assert!(result.is_ok());

        // Test provider registry
        let providers = proxy.provider_registry().list();
        assert!(!providers.is_empty());

        // Test plugin manager
        let manager = proxy.plugin_manager().read().await;
        let plugins_count = manager.get_plugins().len();
        assert!(plugins_count > 0);
    }

    #[tokio::test]
    async fn test_plugin_management() {
        let config = ProxyConfig::builder()
            .api_key("test-key")
            .port(3002)
            .build()
            .unwrap();

        let proxy = EnhancedClaudeProxy::new(config);
        proxy.initialize().await.unwrap();

        // Test loading additional plugin
        let mut manager = proxy.plugin_manager().write().await;
        let result = manager.load_plugin("rust_analyzer").await;
        assert!(result.is_ok());

        // Test unloading plugin
        let result = manager.unload_plugin("rust_analyzer").await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_provider_factory() {
        // Test Claude provider creation
        let claude_provider = ProviderFactory::create_claude(
            "test-key".to_string(),
            "claude-sonnet-4-20250514".to_string(),
        );

        let metadata = claude_provider.metadata();
        assert_eq!(metadata.name, "Claude");
        assert_eq!(metadata.model, "claude-sonnet-4-20250514");

        // Test OpenAI provider creation
        let openai_provider = ProviderFactory::create_openai(
            "test-key".to_string(),
            "gpt-4".to_string(),
        );

        let metadata = openai_provider.metadata();
        assert_eq!(metadata.name, "OpenAI");
        assert_eq!(metadata.model, "gpt-4");

        // Test provider creation from config
        let config = serde_json::json!({
            "api_key": "test-key",
            "model": "claude-sonnet-4-20250514"
        });

        let provider = ProviderFactory::create_from_config("claude", config);
        assert!(provider.is_ok());

        let provider = ProviderFactory::create_from_config("openai", config);
        assert!(provider.is_ok());

        let provider = ProviderFactory::create_from_config("unknown", serde_json::json!({}));
        assert!(provider.is_err());
    }

    #[tokio::test]
    async fn test_rust_plugin() {
        use claude_streaming_proxy::plugins::RustOptimizerPlugin;
        use claude_streaming_proxy::traits::MessagePlugin;

        let mut plugin = RustOptimizerPlugin::new();
        
        // Test initialization
        let result = plugin.initialize(serde_json::json!({}));
        assert!(result.is_ok());

        // Test message processing
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "```rust\nlet mut v = Vec::new();\nv.push(1);\n```".to_string(),
            }
        ];
        
        let context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            metadata: serde_json::json!({"language": "rust"}),
        };
        
        let result = plugin.process_input(messages, &context).await;
        assert!(result.is_ok());
        
        let processed = result.unwrap();
        assert!(processed[0].content.contains("Rust Optimization Report"));
    }
}
