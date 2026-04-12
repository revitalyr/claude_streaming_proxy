//! Interactive Ollama Chat Example
//! 
//! This example provides a simple interactive chat interface
//! using the Ollama provider for local AI model execution.

use claude_streaming_proxy::traits::*;
use claude_streaming_proxy::ollama_provider::*;
use std::io::{self, Write};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    println!("=== Ollama Interactive Chat ===");
    println!("This demo allows you to chat with local AI models via Ollama");
    println!("Make sure Ollama is running: https://ollama.ai\n");

    // Create Ollama provider
    let provider = create_ollama_provider().await?;

    // Start interactive chat
    interactive_chat(provider).await?;

    Ok(())
}

async fn create_ollama_provider() -> Result<Arc<OllamaProvider>, Box<dyn std::error::Error>> {
    println!("Initializing Ollama provider...");

    // Try to create provider with health check
    match OllamaProviderFactory::create_with_health_check("llama2").await {
        Ok(provider) => {
            println!("Ollama provider ready with model: llama2");
            return Ok(provider);
        }
        Err(e) => {
            println!("Failed to create Ollama provider with llama2: {}", e);
        }
    }

    // Try alternative models
    let models_to_try = vec!["mistral", "codellama", "vicuna", "llama2:7b"];
    
    for model in models_to_try {
        println!("Trying model: {}", model);
        match OllamaProviderFactory::create_with_health_check(model).await {
            Ok(provider) => {
                println!("Success! Using model: {}", model);
                return Ok(provider);
            }
            Err(_) => {
                println!("Model {} not available", model);
            }
        }
    }

    // Create provider without health check as last resort
    println!("Creating provider without health check...");
    let config = OllamaConfig::new("llama2");
    let provider = Arc::new(OllamaProvider::new(config));
    
    println!("Provider created (health check skipped)");
    Ok(provider)
}

async fn interactive_chat(provider: Arc<OllamaProvider>) -> Result<(), Box<dyn std::error::Error>> {
    let mut conversation_history: Vec<Message> = Vec::new();

    println!("\n=== Chat Started ===");
    println!("Commands:");
    println!("  '/help' - Show available commands");
    println!("  '/clear' - Clear conversation history");
    println!("  '/models' - List available models");
    println!("  '/quit' - Exit chat");
    println!("  Any other text will be sent to the AI model\n");

    loop {
        print!("You: ");
        io::stdout().flush()?;
        
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim().to_string();

        // Handle commands
        match input.as_str() {
            "/quit" | "/exit" => {
                println!("Goodbye!");
                break;
            }
            "/help" => {
                show_help();
                continue;
            }
            "/clear" => {
                conversation_history.clear();
                println!("Conversation history cleared.");
                continue;
            }
            "/models" => {
                list_models(&provider).await;
                continue;
            }
            "" => {
                continue; // Empty input
            }
            _ => {
                // Send message to AI
                let user_message = Message {
                    role: "user".to_string(),
                    content: input.clone(),
                };

                conversation_history.push(user_message);

                // Get AI response
                match get_ai_response(&provider, &conversation_history).await {
                    Ok(response) => {
                        println!("Assistant: {}", response);
                        
                        // Add AI response to history
                        let ai_message = Message {
                            role: "assistant".to_string(),
                            content: response,
                        };
                        conversation_history.push(ai_message);
                    }
                    Err(e) => {
                        println!("Error getting AI response: {}", e);
                    }
                }
            }
        }
    }

    Ok(())
}

async fn get_ai_response(
    provider: &OllamaProvider,
    messages: &[Message],
) -> Result<String, Box<dyn std::error::Error>> {
    let context = PluginContext {
        request_id: uuid::Uuid::new_v4().to_string(),
        client_id: "interactive_chat".to_string(),
        metadata: serde_json::json!({"mode": "chat"}),
    };

    let mut stream = provider.stream_chat(messages, None, 500, &context).await?;
    let mut full_response = String::new();

    print!("Assistant: ");
    io::stdout().flush()?;

    while let Some(result) = stream.next().await {
        match result {
            Ok(chunk) => {
                print!("{}", chunk.content);
                io::stdout().flush()?;
                full_response.push_str(&chunk.content);
                
                if chunk.is_final {
                    println!(); // New line after complete response
                }
            }
            Err(e) => {
                println!("Error: {}", e);
                return Err(e.into());
            }
        }
    }

    Ok(full_response)
}

fn show_help() {
    println!("\n=== Available Commands ===");
    println!("  /help    - Show this help message");
    println!("  /clear   - Clear conversation history");
    println!("  /models  - List available Ollama models");
    println!("  /quit    - Exit the chat");
    println!("  /exit    - Exit the chat");
    println!("\n=== Tips ===");
    println!("  - Be specific in your questions for better responses");
    println!("  - Use /clear to start a fresh conversation");
    println!("  - The AI maintains context within the conversation");
    println!("  - Responses are generated locally with Ollama\n");
}

async fn list_models(provider: &OllamaProvider) {
    println!("\n=== Available Models ===");
    
    match provider.list_models().await {
        Ok(models) => {
            if models.is_empty() {
                println!("No models found. Make sure Ollama is running and models are installed.");
                println!("To install a model, run: ollama pull <model-name>");
                println!("Popular models: llama2, mistral, codellama, vicuna");
            } else {
                for model in models {
                    println!("  - {}", model);
                }
            }
        }
        Err(e) => {
            println!("Failed to list models: {}", e);
            println!("Make sure Ollama is running: ollama serve");
        }
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_creation() {
        let message = Message {
            role: "user".to_string(),
            content: "Hello".to_string(),
        };

        assert_eq!(message.role, "user");
        assert_eq!(message.content, "Hello");
    }

    #[test]
    fn test_plugin_context() {
        let context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            metadata: serde_json::json!({"mode": "test"}),
        };

        assert_eq!(context.request_id, "test");
        assert_eq!(context.client_id, "test");
    }
}
