//! Ollama Provider Demo
//! 
//! This example demonstrates how to use the Ollama provider
//! for local AI model execution with streaming support.

use claude_streaming_proxy::traits::*;
use claude_streaming_proxy::providers::*;
use claude_streaming_proxy::ollama_provider::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    println!("=== Claude Streaming Proxy - Ollama Provider Demo ===");

    // Test different Ollama configurations
    demo_basic_ollama().await?;
    demo_ollama_with_config().await?;
    demo_provider_factory().await?;
    demo_multi_provider().await?;

    println!("\n=== Demo Complete ===");
    println!("Ollama provider features demonstrated:");
    println!("  - Local model execution");
    println!("  - Streaming responses");
    println!("  - Model management");
    println!("  - Health checks");
    println!("  - Configuration flexibility");
    println!("  - Multi-provider support");

    Ok(())
}

/// Demo basic Ollama provider usage
async fn demo_basic_ollama() -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Basic Ollama Provider ===");

    // Create basic Ollama provider
    let provider = OllamaProviderFactory::create_default("llama2");
    
    println!("Provider: {}", provider.metadata().name);
    println!("Model: {}", provider.metadata().model);
    println!("Capabilities: {:?}", provider.capabilities());

    // Test health check
    match provider.health_check().await {
        Ok(_) => println!("Ollama is available!"),
        Err(e) => {
            println!("Ollama not available: {}", e);
            println!("Please make sure Ollama is running: https://ollama.ai");
            return Ok(());
        }
    }

    // List available models
    match provider.list_models().await {
        Ok(models) => {
            println!("Available models:");
            for model in models {
                println!("  - {}", model);
            }
        }
        Err(e) => println!("Failed to list models: {}", e),
    }

    Ok(())
}

/// Demo Ollama with custom configuration
async fn demo_ollama_with_config() -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Ollama with Custom Configuration ===");

    // Create custom configuration
    let config = OllamaConfig::new("llama2")
        .base_url("http://localhost:11434".to_string())
        .timeout(std::time::Duration::from_secs(60))
        .stream(true);

    let provider = OllamaProvider::new(config);
    
    println!("Custom provider created:");
    println!("  - Model: {}", provider.metadata().model);
    println!("  - Streaming: {}", provider.metadata().supports_streaming);

    // Test streaming chat
    let messages = vec![
        Message {
            role: "user".to_string(),
            content: "Explain quantum computing in one sentence.".to_string(),
        }
    ];

    let context = PluginContext {
        request_id: "ollama-test".to_string(),
        client_id: "demo".to_string(),
        metadata: serde_json::json!({"provider": "ollama"}),
    };

    println!("Sending request to Ollama...");
    match provider.stream_chat(&messages, Some("You are a helpful assistant."), 100, &context).await {
        Ok(mut stream) => {
            println!("Response:");
            while let Some(result) = stream.next().await {
                match result {
                    Ok(chunk) => {
                        print!("{}", chunk.content);
                        if chunk.is_final {
                            println!("\n[Stream complete]");
                        }
                    }
                    Err(e) => println!("Error: {}", e),
                }
            }
        }
        Err(e) => println!("Streaming failed: {}", e),
    }

    Ok(())
}

/// Demo provider factory usage
async fn demo_provider_factory() -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Provider Factory Demo ===");

    // Create Ollama provider using factory
    let provider = ProviderFactory::create_ollama("llama2".to_string());
    
    println!("Factory created provider:");
    println!("  - Name: {}", provider.metadata().name);
    println!("  - Model: {}", provider.metadata().model);

    // Test with different model
    let codellama_provider = ProviderFactory::create_ollama("codellama".to_string());
    println!("CodeLlama provider created: {}", codellama_provider.metadata().model);

    // Create from configuration
    let config = serde_json::json!({
        "model": "llama2",
        "base_url": "http://localhost:11434"
    });

    match ProviderFactory::create_from_config("ollama", config) {
        Ok(provider) => println!("Provider created from config: {}", provider.metadata().name),
        Err(e) => println!("Failed to create from config: {}", e),
    }

    Ok(())
}

/// Demo multi-provider setup
async fn demo_multi_provider() -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Multi-Provider Demo ===");

    // Create provider registry
    let mut registry = ProviderRegistry::new();

    // Register multiple providers (if available)
    let ollama_provider = ProviderFactory::create_ollama("llama2".to_string());
    registry.register("ollama".to_string(), ollama_provider.clone());

    // Try to register Claude (will fail without API key, but that's okay for demo)
    let claude_result = std::env::var("ANTHROPIC_API_KEY")
        .ok()
        .map(|key| ProviderFactory::create_claude(key, "claude-sonnet-4-20250514".to_string()));

    if let Ok(claude_provider) = claude_result {
        registry.register("claude".to_string(), claude_provider);
        println!("Claude provider registered");
    }

    // Set default provider
    registry.set_default("ollama".to_string());

    println!("Provider registry:");
    for name in registry.list() {
        let provider = registry.get(&name).unwrap();
        println!("  - {}: {}", name, provider.metadata().model);
    }

    // Test default provider
    if let Some(default_provider) = registry.get_default() {
        println!("Default provider: {}", default_provider.metadata().name);

        // Test streaming with default provider
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "What are the benefits of local AI models?".to_string(),
            }
        ];

        let context = PluginContext {
            request_id: "multi-provider-test".to_string(),
            client_id: "demo".to_string(),
            metadata: serde_json::json!({"registry": "demo"}),
        };

        println!("Testing default provider streaming...");
        match default_provider.stream_chat(&messages, None, 150, &context).await {
            Ok(mut stream) => {
                println!("Response: ");
                while let Some(result) = stream.next().await {
                    match result {
                        Ok(chunk) => {
                            print!("{}", chunk.content);
                            if chunk.is_final {
                                println!("\n[Complete]");
                            }
                        }
                        Err(e) => println!("Error: {}", e),
                    }
                }
            }
            Err(e) => println!("Streaming failed: {}", e),
        }
    }

    Ok(())
}

/// Demo model management
async fn demo_model_management() -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Model Management Demo ===");

    let provider = OllamaProviderFactory::create_default("mistral");

    // Pull a model if needed
    println!("Checking model availability...");
    match provider.list_models().await {
        Ok(models) => {
            if !models.iter().any(|m| m.contains("mistral")) {
                println!("Mistral not found, pulling from registry...");
                match provider.pull_model("mistral").await {
                    Ok(_) => println!("Mistral pulled successfully!"),
                    Err(e) => println!("Failed to pull Mistral: {}", e),
                }
            } else {
                println!("Mistral is already available");
            }
        }
        Err(e) => println!("Failed to check models: {}", e),
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ollama_config_builder() {
        let config = OllamaConfig::new("llama2")
            .base_url("http://localhost:11434".to_string())
            .timeout(std::time::Duration::from_secs(30));

        assert_eq!(config.model, "llama2");
        assert_eq!(config.base_url, "http://localhost:11434");
        assert_eq!(config.timeout, std::time::Duration::from_secs(30));
        assert!(config.stream); // default value
    }

    #[test]
    fn test_provider_factory_ollama() {
        let provider = ProviderFactory::create_ollama("llama2".to_string());
        
        let metadata = provider.metadata();
        assert_eq!(metadata.name, "Ollama");
        assert_eq!(metadata.model, "llama2");
        assert!(metadata.supports_streaming);

        let capabilities = provider.capabilities();
        assert!(capabilities.contains(&"local_execution".to_string()));
        assert!(capabilities.contains(&"privacy_focused".to_string()));
    }

    #[test]
    fn test_provider_factory_from_config() {
        let config = serde_json::json!({
            "model": "codellama",
            "base_url": "http://localhost:11434"
        });

        let result = ProviderFactory::create_from_config("ollama", config);
        assert!(result.is_ok());

        let provider = result.unwrap();
        assert_eq!(provider.metadata().model, "codellama");
    }

    #[test]
    fn test_provider_factory_invalid_config() {
        let config = serde_json::json!({
            "model": "unknown"
        });

        let result = ProviderFactory::create_from_config("unknown_provider", config);
        assert!(result.is_err());
    }
}
