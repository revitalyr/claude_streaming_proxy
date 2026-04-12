//! Simple Ollama Demo
//! 
//! This example demonstrates basic Ollama integration without
//! complex trait hierarchies or lifetime issues.

use std::collections::HashMap;
use std::time::Duration;

// Simple message structure
#[derive(Debug, Clone)]
struct Message {
    role: String,
    content: String,
}

// Simple Ollama client
struct OllamaClient {
    base_url: String,
    model: String,
    client: reqwest::Client,
}

impl OllamaClient {
    fn new(model: String) -> Self {
        Self {
            base_url: "http://localhost:11434".to_string(),
            model,
            client: reqwest::Client::new(),
        }
    }

    async fn health_check(&self) -> Result<(), String> {
        let url = format!("{}/api/tags", self.base_url);
        
        match self.client.get(&url).send().await {
            Ok(response) => {
                if response.status().is_success() {
                    Ok(())
                } else {
                    Err(format!("HTTP {}", response.status()))
                }
            }
            Err(e) => Err(e.to_string()),
        }
    }

    async fn list_models(&self) -> Result<Vec<String>, String> {
        let url = format!("{}/api/tags", self.base_url);
        
        let response = self.client.get(&url).send().await
            .map_err(|e| e.to_string())?;

        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status()));
        }

        let text = response.text().await
            .map_err(|e| e.to_string())?;

        // Simple JSON parsing for models
        if let Some(models_start) = text.find("\"models\":[") {
            let models_part = &text[models_start + 10..];
            let mut models = Vec::new();
            let mut current = String::new();
            let mut in_quotes = false;
            
            for ch in models_part.chars() {
                match ch {
                    '"' if !in_quotes => {
                        in_quotes = true;
                        current.clear();
                    }
                    '"' if in_quotes => {
                        in_quotes = false;
                        if current.contains(":") {
                            // This is a field name, not a model name
                            current.clear();
                        } else if !current.is_empty() {
                            models.push(current.clone());
                        }
                    }
                    _ if in_quotes => {
                        current.push(ch);
                    }
                    '{' => {
                        // End of models array
                        break;
                    }
                    _ => {}
                }
            }
            
            Ok(models)
        } else {
            Err("Failed to parse models".to_string())
        }
    }

    async fn chat(&self, messages: &[Message]) -> Result<String, String> {
        let url = format!("{}/api/chat", self.base_url);
        
        let mut messages_json = String::from("[");
        for (i, msg) in messages.iter().enumerate() {
            if i > 0 {
                messages_json.push_str(",");
            }
            messages_json.push_str(&format!(
                r#"{{"role":"{}","content":"{}"}}"#,
                msg.role, msg.content
            ));
        }
        messages_json.push_str("]");

        let body = format!(
            r#"{{"model":"{}","messages":{},"stream":false}}"#,
            self.model, messages_json
        );

        let response = self.client
            .post(&url)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status()));
        }

        let text = response.text().await
            .map_err(|e| e.to_string())?;

        // Simple JSON parsing for response
        if let Some(content_start) = text.find("\"content\":\"") {
            let content_part = &text[content_start + 11..];
            if let Some(content_end) = content_part.find("\"") {
                return Ok(content_part[..content_end].to_string());
            }
        }

        Err("Failed to parse response".to_string())
    }

    async fn chat_stream(&self, messages: &[Message]) -> Result<Vec<String>, String> {
        let url = format!("{}/api/chat", self.base_url);
        
        let mut messages_json = String::from("[");
        for (i, msg) in messages.iter().enumerate() {
            if i > 0 {
                messages_json.push_str(",");
            }
            messages_json.push_str(&format!(
                r#"{{"role":"{}","content":"{}"}}"#,
                msg.role, msg.content
            ));
        }
        messages_json.push_str("]");

        let body = format!(
            r#"{{"model":"{}","messages":{},"stream":true}}"#,
            self.model, messages_json
        );

        let response = self.client
            .post(&url)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status()));
        }

        let text = response.text().await
            .map_err(|e| e.to_string())?;

        // Parse streaming response
        let mut chunks = Vec::new();
        let mut current_chunk = String::new();
        
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            
            if line.trim().starts_with("{\"message\"") {
                // This is the final message
                if let Some(content_start) = line.find("\"content\":\"") {
                    let content_part = &line[content_start + 11..];
                    if let Some(content_end) = content_part.find("\"") {
                        chunks.push(content_part[..content_end].to_string());
                    }
                }
            } else if line.trim().starts_with("{\"response\"") {
                // This is a streaming response
                if let Some(response_start) = line.find("\"response\":\"") {
                    let response_part = &line[response_start + 12..];
                    if let Some(response_end) = response_part.find("\"") {
                        let chunk = response_part[..response_end].to_string();
                        if !chunk.is_empty() {
                            chunks.push(chunk);
                        }
                    }
                }
            }
        }

        Ok(chunks)
    }
}

// Plugin system
trait Plugin: Send + Sync {
    fn name(&self) -> &str;
    fn process_message(&self, message: &Message) -> Message;
}

struct RustOptimizerPlugin;

impl Plugin for RustOptimizerPlugin {
    fn name(&self) -> &str {
        "rust_optimizer"
    }

    fn process_message(&self, message: &Message) -> Message {
        let mut content = message.content.clone();
        
        if content.contains("Vec::new()") && content.contains(".push(") {
            content.push_str("\n\n[Rust Optimization]: Consider using Vec::with_capacity()");
        }
        
        if content.contains("clone()") {
            content.push_str("\n[Rust Optimization]: Avoid unnecessary cloning");
        }

        Message {
            role: message.role.clone(),
            content,
        }
    }
}

struct PluginManager {
    plugins: HashMap<String, Box<dyn Plugin>>,
}

impl PluginManager {
    fn new() -> Self {
        Self {
            plugins: HashMap::new(),
        }
    }

    fn load_plugin(&mut self, plugin: Box<dyn Plugin>) {
        let name = plugin.name().to_string();
        self.plugins.insert(name, plugin);
    }

    fn process_message(&self, message: &Message) -> Message {
        let mut processed = message.clone();
        
        for plugin in self.plugins.values() {
            processed = plugin.process_message(&processed);
        }
        
        processed
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Simple Ollama Demo ===");
    println!("This demo shows basic Ollama integration with plugins\n");

    // Create Ollama client
    let client = OllamaClient::new("llama2".to_string());

    // Health check
    println!("Checking Ollama availability...");
    match client.health_check().await {
        Ok(_) => println!("Ollama is available!"),
        Err(e) => {
            println!("Ollama not available: {}", e);
            println!("Please make sure Ollama is running: ollama serve");
            return Ok(());
        }
    }

    // List models
    println!("\nAvailable models:");
    match client.list_models().await {
        Ok(models) => {
            for model in models {
                println!("  - {}", model);
            }
        }
        Err(e) => println!("Failed to list models: {}", e),
    }

    // Create plugin manager
    let mut plugin_manager = PluginManager::new();
    plugin_manager.load_plugin(Box::new(RustOptimizerPlugin));

    // Test messages
    let test_messages = vec![
        Message {
            role: "user".to_string(),
            content: "What is the capital of France?".to_string(),
        },
        Message {
            role: "user".to_string(),
            content: "Help me optimize this Rust code:\n```rust\nlet mut v = Vec::new();\nfor i in 0..1000 {\n    v.push(i.clone());\n}\n```".to_string(),
        },
        Message {
            role: "user".to_string(),
            content: "Explain quantum computing in simple terms".to_string(),
        },
    ];

    println!("\n=== Testing Ollama Chat ===");
    for (i, message) in test_messages.iter().enumerate() {
        println!("\n--- Test {} ---", i + 1);
        println!("User: {}", message.content);
        
        // Process through plugins
        let processed_message = plugin_manager.process_message(message);
        
        // Send to Ollama
        match client.chat(&[processed_message]).await {
            Ok(response) => println!("Assistant: {}", response),
            Err(e) => println!("Error: {}", e),
        }
    }

    println!("\n=== Testing Streaming ===");
    let stream_message = Message {
        role: "user".to_string(),
        content: "Write a short poem about programming".to_string(),
    };

    println!("User: {}", stream_message.content);
    print!("Assistant: ");

    match client.chat_stream(&[stream_message]).await {
        Ok(chunks) => {
            for chunk in chunks {
                print!("{}", chunk);
            }
            println!("\n[Stream complete]");
        }
        Err(e) => println!("Streaming error: {}", e),
    }

    println!("\n=== Demo Complete ===");
    println!("Simple Ollama integration demonstrated:");
    println!("  - Health checks");
    println!("  - Model listing");
    println!("  - Chat functionality");
    println!("  - Streaming responses");
    println!("  - Plugin system integration");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_ollama_client_creation() {
        let client = OllamaClient::new("llama2".to_string());
        assert_eq!(client.model, "llama2");
        assert_eq!(client.base_url, "http://localhost:11434");
    }

    #[test]
    fn test_plugin_manager() {
        let mut manager = PluginManager::new();
        manager.load_plugin(Box::new(RustOptimizerPlugin));
        
        let message = Message {
            role: "user".to_string(),
            content: "let mut v = Vec::new(); v.push(1);".to_string(),
        };
        
        let processed = manager.process_message(&message);
        assert!(processed.content.contains("Vec::with_capacity"));
    }

    #[test]
    fn test_message_creation() {
        let message = Message {
            role: "user".to_string(),
            content: "Hello".to_string(),
        };

        assert_eq!(message.role, "user");
        assert_eq!(message.content, "Hello");
    }
}
