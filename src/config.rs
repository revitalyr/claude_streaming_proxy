//! Configuration Management
//! 
//! This module provides configuration loading and management
//! for the claude-streaming-proxy with support for multiple providers.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::env;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub api_key: Option<String>,
    pub model: String,
    pub max_tokens: u32,
    pub timeout_seconds: u64,
    pub base_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaConfig {
    pub model: String,
    pub base_url: String,
    pub timeout_seconds: u64,
    pub stream: bool,
    pub available_models: Vec<String>,
    pub auto_pull_missing: bool,
    pub pull_timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub workers: usize,
    pub max_connections: usize,
    pub request_timeout_seconds: u64,
    pub response_timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub enabled: bool,
    pub requests_per_minute_per_client: u32,
    pub max_concurrent_requests_global: u32,
    pub cleanup_interval_seconds: u64,
    pub ban_duration_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    pub enabled: bool,
    pub auto_load: Vec<String>,
    pub plugin_directory: String,
    pub max_plugins: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub format: String,
    pub file_path: String,
    pub max_file_size_mb: u64,
    pub rotate_files: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    pub require_api_key: bool,
    pub allowed_origins: Vec<String>,
    pub max_request_size_mb: usize,
    pub enable_cors: bool,
    pub cors_max_age_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitoringConfig {
    pub enabled: bool,
    pub metrics_port: u16,
    pub health_check_interval_seconds: u64,
    pub collect_metrics: bool,
    pub store_request_logs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureConfig {
    pub enable_streaming: bool,
    pub enable_blocking: bool,
    pub enable_plugins: bool,
    pub enable_multi_provider: bool,
    pub enable_health_checks: bool,
    pub enable_rate_limiting: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DevelopmentConfig {
    pub debug_mode: bool,
    pub hot_reload: bool,
    pub validate_responses: bool,
    pub mock_external_apis: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub providers: HashMap<String, ProviderConfig>,
    pub ollama: OllamaConfig,
    pub server: ServerConfig,
    pub rate_limiting: RateLimitConfig,
    pub plugins: PluginConfig,
    pub logging: LoggingConfig,
    pub security: SecurityConfig,
    pub monitoring: MonitoringConfig,
    pub features: FeatureConfig,
    pub development: DevelopmentConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            providers: HashMap::new(),
            ollama: OllamaConfig {
                model: "llama2".to_string(),
                base_url: "http://localhost:11434".to_string(),
                timeout_seconds: 120,
                stream: true,
                available_models: vec![
                    "llama2".to_string(),
                    "llama2:7b".to_string(),
                    "llama2:13b".to_string(),
                    "mistral".to_string(),
                    "mistral:7b".to_string(),
                    "codellama".to_string(),
                    "codellama:7b".to_string(),
                    "vicuna".to_string(),
                    "vicuna:7b".to_string(),
                    "llama3:8b".to_string(),
                ],
                auto_pull_missing: true,
                pull_timeout_seconds: 300,
            },
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 3000,
                workers: 4,
                max_connections: 1000,
                request_timeout_seconds: 60,
                response_timeout_seconds: 120,
            },
            rate_limiting: RateLimitConfig {
                enabled: true,
                requests_per_minute_per_client: 20,
                max_concurrent_requests_global: 50,
                cleanup_interval_seconds: 300,
                ban_duration_seconds: 3600,
            },
            plugins: PluginConfig {
                enabled: true,
                auto_load: vec![
                    "rust_optimizer".to_string(),
                    "cpp_analyzer".to_string(),
                ],
                plugin_directory: "plugins".to_string(),
                max_plugins: 10,
            },
            logging: LoggingConfig {
                level: "info".to_string(),
                format: "json".to_string(),
                file_path: "logs/proxy.log".to_string(),
                max_file_size_mb: 100,
                rotate_files: 5,
            },
            security: SecurityConfig {
                require_api_key: true,
                allowed_origins: vec![
                    "http://localhost:3000".to_string(),
                    "https://localhost:3000".to_string(),
                ],
                max_request_size_mb: 10,
                enable_cors: true,
                cors_max_age_seconds: 86400,
            },
            monitoring: MonitoringConfig {
                enabled: true,
                metrics_port: 9090,
                health_check_interval_seconds: 30,
                collect_metrics: true,
                store_request_logs: false,
            },
            features: FeatureConfig {
                enable_streaming: true,
                enable_blocking: true,
                enable_plugins: true,
                enable_multi_provider: true,
                enable_health_checks: true,
                enable_rate_limiting: true,
            },
            development: DevelopmentConfig {
                debug_mode: false,
                hot_reload: true,
                validate_responses: true,
                mock_external_apis: false,
            },
        }
    }
}

impl Config {
    /// Load configuration from file
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, Box<dyn std::error::Error>> {
        let content = fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    /// Load configuration from environment variables and defaults
    pub fn load_from_env() -> Self {
        let mut config = Config::default();

        // Load Claude configuration
        if let Ok(api_key) = env::var("ANTHROPIC_API_KEY") {
            let claude_config = ProviderConfig {
                api_key: Some(api_key),
                model: env::var("CLAUDE_MODEL")
                    .unwrap_or_else(|_| "claude-sonnet-4-20250514".to_string()),
                max_tokens: env::var("CLAUDE_MAX_TOKENS")
                    .unwrap_or_else(|_| "4096".to_string())
                    .parse()
                    .unwrap_or(4096),
                timeout_seconds: env::var("CLAUDE_TIMEOUT")
                    .unwrap_or_else(|_| "120".to_string())
                    .parse()
                    .unwrap_or(120),
                base_url: env::var("CLAUDE_BASE_URL")
                    .unwrap_or_else(|_| "https://api.anthropic.com".to_string()),
            };
            config.providers.insert("claude".to_string(), claude_config);
        }

        // Load OpenAI configuration
        if let Ok(api_key) = env::var("OPENAI_API_KEY") {
            let openai_config = ProviderConfig {
                api_key: Some(api_key),
                model: env::var("OPENAI_MODEL")
                    .unwrap_or_else(|_| "gpt-4".to_string()),
                max_tokens: env::var("OPENAI_MAX_TOKENS")
                    .unwrap_or_else(|_| "4096".to_string())
                    .parse()
                    .unwrap_or(4096),
                timeout_seconds: env::var("OPENAI_TIMEOUT")
                    .unwrap_or_else(|_| "120".to_string())
                    .parse()
                    .unwrap_or(120),
                base_url: env::var("OPENAI_BASE_URL")
                    .unwrap_or_else(|_| "https://api.openai.com/v1".to_string()),
            };
            config.providers.insert("openai".to_string(), openai_config);
        }

        // Override with environment variables
        config.server.host = env::var("PROXY_HOST")
            .unwrap_or_else(|_| config.server.host);
        config.server.port = env::var("PROXY_PORT")
            .unwrap_or_else(|_| config.server.port.to_string())
            .parse()
            .unwrap_or(config.server.port);

        config.logging.level = env::var("RUST_LOG")
            .unwrap_or_else(|_| config.logging.level);

        config.features.enable_plugins = env::var("ENABLE_PLUGINS")
            .unwrap_or_else(|_| config.features.enable_plugins.to_string())
            .parse()
            .unwrap_or(config.features.enable_plugins);

        config
    }

    /// Get provider configuration by name
    pub fn get_provider_config(&self, provider_name: &str) -> Option<&ProviderConfig> {
        self.providers.get(provider_name)
    }

    /// Get default provider name
    pub fn get_default_provider(&self) -> Option<String> {
        // Priority: Claude > OpenAI > Ollama
        if self.providers.contains_key("claude") {
            Some("claude".to_string())
        } else if self.providers.contains_key("openai") {
            Some("openai".to_string())
        } else if self.providers.contains_key("ollama") {
            Some("ollama".to_string())
        } else {
            None
        }
    }

    /// Check if a provider is configured
    pub fn is_provider_configured(&self, provider_name: &str) -> bool {
        self.providers.contains_key(provider_name)
    }

    /// Get API key for provider
    pub fn get_api_key(&self, provider_name: &str) -> Option<String> {
        self.providers
            .get(provider_name)
            .and_then(|config| config.api_key.clone())
    }

    /// Save configuration to file
    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<(), Box<dyn std::error::Error>> {
        let content = toml::to_string_pretty(&self)?;
        fs::write(path, content)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.ollama.model, "llama2");
        assert_eq!(config.server.port, 3000);
        assert!(config.rate_limiting.enabled, true);
    }

    #[test]
    fn test_load_from_env() {
        // Set environment variables for testing
        env::set_var("ANTHROPIC_API_KEY", "test-key");
        env::set_var("PROXY_PORT", "8080");

        let config = Config::load_from_env();
        assert_eq!(config.server.port, 8080);
        assert_eq!(
            config.get_api_key("claude"),
            Some("test-key".to_string())
        );
    }

    #[test]
    fn test_provider_config() {
        let mut config = Config::default();
        
        let claude_config = ProviderConfig {
            api_key: Some("test-key".to_string()),
            model: "test-model".to_string(),
            max_tokens: 1000,
            timeout_seconds: 60,
            base_url: "https://test.com".to_string(),
        };
        
        config.providers.insert("claude".to_string(), claude_config);
        
        assert!(config.is_provider_configured("claude"));
        assert!(!config.is_provider_configured("openai"));
        
        let provider_config = config.get_provider_config("claude").unwrap();
        assert_eq!(provider_config.model, "test-model");
    }
}
