//! Configuration Demo
//! 
//! This example demonstrates how to use the configuration system
//! for loading provider settings from config files and environment.

use claude_streaming_proxy::config::{Config, ProviderConfig};
use std::error::Error;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Configuration Demo ===");

    // Load configuration from file
    let config = Config::load_from_file("config.toml")?;
    
    println!("Loaded configuration:");
    println!("  Ollama model: {}", config.ollama.model);
    println!("  Ollama base URL: {}", config.ollama.base_url);
    println!("  Server port: {}", config.server.port);
    println!("  Rate limiting: {}", config.rate_limiting.enabled);
    println!("  Plugins enabled: {}", config.plugins.enabled);
    
    // Check provider configurations
    if let Some(claude_config) = config.get_provider_config("claude") {
        println!("  Claude configured: {}", claude_config.api_key.is_some());
        if let Some(api_key) = &claude_config.api_key {
            println!("  API key: {}...", &api_key[..=8]);
            println!("  (truncated)");
        } else {
            println!("  API key: None");
        }
    }

    // Check Ollama configuration
    if config.is_provider_configured("ollama") {
        println!("  Ollama configured: true");
        println!("  Available models: {:?}", config.ollama.available_models);
        println!("  Auto pull missing: {}", config.ollama.auto_pull_missing);
    } else {
        println!("  Ollama configured: false");
    }

    // Show default provider
    if let Some(default_provider) = config.get_default_provider() {
        println!("  Default provider: {}", default_provider);
    } else {
        println!("  No default provider configured");
    }

    // Demonstrate environment loading
    println!("\n=== Environment Configuration ===");
    let env_config = Config::load_from_env();
    println!("  Environment port: {}", env_config.server.port);
    println!("  Log level: {}", env_config.logging.level);

    // Save configuration example
    println!("\n=== Saving Example Configuration ===");
    let example_config = Config {
        ollama: claude_streaming_proxy::config::OllamaConfig {
            model: "mistral".to_string(),
            base_url: "http://localhost:11434".to_string(),
            ..Default::default()
        },
        ..Default::default()
    };
    
    example_config.save_to_file("example_config.toml")?;
    println!("  Example configuration saved to example_config.toml");

    println!("\n=== Configuration Demo Complete ===");
    println!("Features demonstrated:");
    println!("  - Configuration file loading with TOML");
    println!("  - Environment variable override support");
    println!("  - Multiple provider configuration");
    println!("  - Ollama local AI configuration");
    println!("  - Security and rate limiting settings");
    println!("  - Plugin management configuration");
    println!("  - Configuration validation and saving");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_loading() {
        let config = Config::default();
        assert_eq!(config.ollama.model, "llama2");
        assert!(config.server.port, 3000);
        assert!(config.rate_limiting.enabled, true);
    }

    #[test]
    fn test_provider_config() {
        let mut config = Config::default();
        
        let provider_config = ProviderConfig {
            api_key: Some("test-key".to_string()),
            model: "test-model".to_string(),
            ..Default::default()
        };
        
        config.providers.insert("claude".to_string(), provider_config);
        
        assert!(config.is_provider_configured("claude"));
        assert!(!config.is_provider_configured("openai"));
        
        let retrieved_config = config.get_provider_config("claude").unwrap();
        assert_eq!(retrieved_config.model, "test-model");
    }

    #[test]
    fn test_default_provider_selection() {
        let mut config = Config::default();
        
        // Add Claude config
        config.providers.insert("claude".to_string(), ProviderConfig::default());
        
        // Should select Claude as default (first in priority)
        let default = config.get_default_provider().unwrap();
        assert_eq!(default, "claude");
        
        // Add Ollama config
        config.providers.insert("ollama".to_string(), ProviderConfig::default());
        
        // Should still select Claude as default (higher priority)
        let default = config.get_default_provider().unwrap();
        assert_eq!(default, "claude");
    }
}
