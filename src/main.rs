use std::env;
use clap::{Arg, Command};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let matches = Command::new("claude-streaming-proxy")
        .version("0.1.0")
        .about("A streaming proxy for Claude, OpenAI, and Ollama APIs")
        .arg(
            Arg::new("api-key")
                .long("api-key")
                .short('k')
                .env("ANTHROPIC_API_KEY")
                .help("Anthropic API key (can also be set via ANTHROPIC_API_KEY env var)")
                .required(false),
        )
        .arg(
            Arg::new("port")
                .long("port")
                .short('p')
                .env("PORT")
                .value_parser(clap::value_parser!(u16))
                .default_value("3000")
                .help("Port to listen on (default: 3000)"),
        )
        .arg(
            Arg::new("provider")
                .long("provider")
                .short('P')
                .value_parser(clap::value_parser!(String))
                .default_value("claude")
                .help("AI provider to use (claude, openai, ollama)"),
        )
        .arg(
            Arg::new("config")
                .long("config")
                .short('c')
                .value_name("FILE")
                .help("Path to configuration file (default: config.toml)"),
        )
        .get_matches();

    // Get provider first to check if we need API key
    let provider = matches.get_one::<String>("provider").cloned().unwrap_or_else(|| "claude".to_string());
    
    // Try to get API key from command line, then environment
    // Ollama doesn't require API key since it's local
    let api_key = if provider == "ollama" {
        // For ollama, API key is optional
        matches.get_one::<String>("api-key").cloned()
            .or_else(|| env::var("ANTHROPIC_API_KEY").ok())
            .unwrap_or_default() // Empty string for ollama
    } else {
        // For other providers, API key is required
        if let Some(key) = matches.get_one::<String>("api-key") {
            key.clone()
        } else if let Ok(key) = env::var("ANTHROPIC_API_KEY") {
            key
        } else {
            anyhow::bail!("API key must be provided via --api-key or ANTHROPIC_API_KEY environment variable");
        }
    };

    let config_file = matches.get_one::<String>("config").cloned().unwrap_or_else(|| "config.toml".to_string());

    // Try to load config file first
    let mut file_config: Option<claude_streaming_proxy::config::Config> = None;
    if std::path::Path::new(&config_file).exists() {
        match claude_streaming_proxy::config::Config::load_from_file(&config_file) {
            Ok(config) => {
                println!("Loaded configuration from: {}", config_file);
                file_config = Some(config);
            }
            Err(e) => {
                eprintln!("Warning: Failed to load config file {}: {}", config_file, e);
            }
        }
    }

    // Get port from CLI or config file or default
    let port = *matches.get_one::<u16>("port").unwrap_or(&file_config.as_ref()
        .map(|c| c.server.port)
        .unwrap_or(3000));

    // Build config with values from CLI (priority) or file_config
    let final_api_key = if api_key.is_empty() && file_config.is_some() {
        // Try to get API key from file config for the selected provider
        match provider.as_str() {
            "claude" => file_config.as_ref()
                .and_then(|c| c.providers.get("claude"))
                .and_then(|p| p.api_key.clone())
                .unwrap_or_else(|| api_key.clone()),
            "openai" => file_config.as_ref()
                .and_then(|c| c.providers.get("openai"))
                .and_then(|p| p.api_key.clone())
                .unwrap_or_else(|| api_key.clone()),
            _ => api_key.clone(), // ollama doesn't need API key
        }
    } else {
        api_key.clone()
    };

    // Provider already determined above, use it directly
    let final_provider = provider.clone();
    
    // Get model from CLI or config file
    let model = file_config.as_ref()
        .and_then(|c| match final_provider.as_str() {
            "claude" => c.providers.get("claude").map(|p| p.model.clone()),
            "openai" => c.providers.get("openai").map(|p| p.model.clone()),
            "ollama" => c.providers.get("ollama").map(|p| p.model.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "claude-sonnet-4-20250514".to_string());

    let config_builder = claude_streaming_proxy::ProxyConfig::builder()
        .api_key(&final_api_key)
        .port(port)
        .model(&model);

    println!("Using provider: {}", final_provider);

    let config = config_builder.build()?;

    // Create appropriate provider based on selection
    let provider_arc = match final_provider.as_str() {
        "claude" => claude_streaming_proxy::providers::ProviderFactory::create_claude(
            config.api_key.clone(),
            config.model.clone(),
        ),
        "openai" => claude_streaming_proxy::providers::ProviderFactory::create_openai(
            config.api_key.clone(),
            config.model.clone(),
        ),
        "ollama" => {
            // Get base_url from file_config or use default
            let base_url = file_config.as_ref()
                .and_then(|c| c.providers.get("ollama"))
                .and_then(|p| Some(p.base_url.clone()))
                .unwrap_or_else(|| "http://localhost:11434".to_string());
            
            let ollama_config = claude_streaming_proxy::ollama_provider::OllamaConfig::new(config.model.clone())
                .base_url(base_url)
                .api_key(if api_key.is_empty() { None } else { Some(api_key.clone()) });
            
            claude_streaming_proxy::ollama_provider::OllamaProviderFactory::create_with_config(ollama_config)
        },
        _ => anyhow::bail!("Unsupported provider: {}", final_provider),
    };

    // Create proxy with the selected provider
    let proxy = claude_streaming_proxy::ClaudeProxy::with_provider(config, provider_arc);
    println!("Starting {} Streaming Proxy on port {}", final_provider.to_uppercase(), port);
    proxy.serve().await?;
    Ok(())
}
