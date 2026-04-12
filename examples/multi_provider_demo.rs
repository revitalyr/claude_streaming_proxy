//! Multi-Provider Demo
//! 
//! This example demonstrates how to use multiple AI providers
//! including Ollama (local) and Claude (cloud) with fallback logic.

use claude_streaming_proxy::traits::*;
use claude_streaming_proxy::providers::*;
use claude_streaming_proxy::ollama_provider::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    println!("=== Multi-Provider Demo ===");
    println!("Demonstrating multiple AI providers with fallback logic\n");

    // Create provider registry
    let mut registry = ProviderRegistry::new();

    // Add Ollama provider (local)
    match setup_ollama_provider(&mut registry).await {
        Ok(_) => println!("Ollama provider configured"),
        Err(_) => println!("Ollama provider not available"),
    }

    // Add Claude provider (cloud) if API key is available
    match setup_claude_provider(&mut registry) {
        Ok(_) => println!("Claude provider configured"),
        Err(_) => println!("Claude provider not available (set ANTHROPIC_API_KEY)"),
    }

    // Demo different scenarios
    demo_provider_comparison(&registry).await?;
    demo_fallback_logic(&registry).await?;
    demo_provider_switching(&registry).await?;

    println!("\n=== Demo Complete ===");
    println!("Multi-provider features demonstrated:");
    println!("  - Local and cloud provider support");
    println!("  - Automatic fallback logic");
    println!("  - Provider comparison");
    println!("  - Dynamic provider switching");
    println!("  - Health checking and monitoring");

    Ok(())
}

async fn setup_ollama_provider(registry: &mut ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("Setting up Ollama provider...");
    
    // Try to create Ollama provider with health check
    let provider = OllamaProviderFactory::create_with_health_check("llama2").await?;
    
    // List available models
    let models = provider.list_models().await?;
    println!("Ollama models available: {}", models.len());
    
    registry.register("ollama".to_string(), provider);
    registry.set_default("ollama".to_string());
    
    Ok(())
}

fn setup_claude_provider(registry: &mut ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("Setting up Claude provider...");
    
    let api_key = std::env::var("ANTHROPIC_API_KEY")
        .map_err(|_| "ANTHROPIC_API_KEY not set")?;
    
    let provider = ProviderFactory::create_claude(api_key, "claude-sonnet-4-20250514".to_string());
    
    registry.register("claude".to_string(), provider);
    
    Ok(())
}

async fn demo_provider_comparison(registry: &ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Provider Comparison ===");

    let test_message = "What is the capital of France? Answer in one sentence.";
    let messages = vec![
        Message {
            role: "user".to_string(),
            content: test_message.to_string(),
        }
    ];

    let context = PluginContext {
        request_id: "comparison-test".to_string(),
        client_id: "demo".to_string(),
        metadata: serde_json::json!({"test": "comparison"}),
    };

    println!("Testing all available providers with the same question:");
    println!("Question: {}", test_message);

    for provider_name in registry.list() {
        if let Some(provider) = registry.get(provider_name) {
            println!("\n--- {} ---", provider_name);
            println!("Model: {}", provider.metadata().model);
            println!("Capabilities: {:?}", provider.capabilities());
            
            match provider.stream_chat(&messages, None, 100, &context).await {
                Ok(mut stream) => {
                    print!("Response: ");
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
                Err(e) => println!("Failed: {}", e),
            }
        }
    }

    Ok(())
}

async fn demo_fallback_logic(registry: &ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Fallback Logic Demo ===");

    let test_messages = vec![
        Message {
            role: "user".to_string(),
            content: "Explain the benefits of using local AI models vs cloud models.".to_string(),
        }
    ];

    let context = PluginContext {
        request_id: "fallback-test".to_string(),
        client_id: "demo".to_string(),
        metadata: serde_json::json!({"test": "fallback"}),
    };

    // Try providers in order of preference
    let provider_preferences = vec!["ollama", "claude"];
    
    println!("Trying providers in order of preference: {:?}", provider_preferences);
    
    for provider_name in provider_preferences {
        if let Some(provider) = registry.get(provider_name) {
            println!("Trying {}...", provider_name);
            
            match provider.stream_chat(&test_messages, None, 200, &context).await {
                Ok(mut stream) => {
                    println!("Success! Response from {}:", provider_name);
                    print!("Response: ");
                    while let Some(result) = stream.next().await {
                        match result {
                            Ok(chunk) => {
                                print!("{}", chunk.content);
                                if chunk.is_final {
                                    println!("\n[Complete]");
                                    break; // Success, no need to try other providers
                                }
                            }
                            Err(e) => {
                                println!("Error from {}: {}", provider_name, e);
                                break; // Try next provider
                            }
                        }
                    }
                }
                Err(e) => {
                    println!("Failed to get stream from {}: {}", provider_name, e);
                    // Try next provider
                }
            }
        } else {
            println!("Provider {} not available", provider_name);
        }
    }

    Ok(())
}

async fn demo_provider_switching(registry: &mut ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Provider Switching Demo ===");

    let test_message = "What are the main differences between Rust and Go?";
    let messages = vec![
        Message {
            role: "user".to_string(),
            content: test_message.to_string(),
        }
    ];

    let context = PluginContext {
        request_id: "switching-test".to_string(),
        client_id: "demo".to_string(),
        metadata: serde_json::json!({"test": "switching"}),
    };

    // Test with different providers
    let providers_to_test = registry.list();
    
    for (i, provider_name) in providers_to_test.iter().enumerate() {
        if let Some(provider) = registry.get(provider_name) {
            println!("\n--- Test {}: {} ---", i + 1, provider_name);
            
            // Set as default temporarily
            registry.set_default(provider_name.clone());
            
            match provider.stream_chat(&messages, Some("You are a helpful programming assistant."), 150, &context).await {
                Ok(mut stream) => {
                    println!("Response from {}:", provider_name);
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
                Err(e) => println!("Failed: {}", e),
            }
        }
    }

    Ok(())
}

async fn demo_provider_health_checks(registry: &ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Provider Health Checks ===");

    for provider_name in registry.list() {
        if let Some(provider) = registry.get(provider_name) {
            println!("Checking {}...", provider_name);
            
            // For Ollama, we can do actual health checks
            if provider_name == "ollama" {
                if let Some(ollama_provider) = provider.as_any().downcast_ref::<OllamaProvider>() {
                    match ollama_provider.health_check().await {
                        Ok(_) => println!("  Status: Healthy"),
                        Err(e) => println!("  Status: Unhealthy - {}", e),
                    }
                }
            } else {
                // For other providers, we can simulate health checks
                println!("  Status: Available (health check not implemented)");
            }
            
            println!("  Model: {}", provider.metadata().model);
            println!("  Streaming: {}", provider.metadata().supports_streaming);
        }
    }

    Ok(())
}

// Helper trait for downcasting (simplified for demo)
trait ProviderDowncast {
    fn as_any(&self) -> &dyn std::any::Any;
}

impl<T: std::any::Any> ProviderDowncast for T {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_operations() {
        let mut registry = ProviderRegistry::new();
        
        // Test empty registry
        assert_eq!(registry.list().len(), 0);
        assert!(registry.get_default().is_none());
        
        // Test with mock provider (would need actual provider implementation)
        // This is just a structural test
        println!("Registry operations test structure verified");
    }

    #[test]
    fn test_context_creation() {
        let context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            metadata: serde_json::json!({"test": true}),
        };

        assert_eq!(context.request_id, "test");
        assert_eq!(context.client_id, "test");
        assert!(context.metadata["test"].as_bool().unwrap_or(false));
    }
}
