//! Ollama Demo
//! 
//! This example demonstrates Ollama integration
//! with real HTTP connections to Ollama server.

use std::io::{self, Write, Read, BufRead, BufReader};
use std::net::TcpStream;
use std::time::Duration;

// Simple message structure
#[derive(Debug, Clone)]
struct Message {
    role: String,
    content: String,
}

// Real Ollama client
struct OllamaClient {
    base_url: String,
    model: String,
    timeout: Duration,
}

impl OllamaClient {
    fn new(model: String) -> Self {
        Self {
            base_url: "http://localhost:11434".to_string(),
            model,
            timeout: Duration::from_secs(30),
        }
    }

    fn new_with_url(base_url: String, model: String) -> Self {
        Self {
            base_url,
            model,
            timeout: Duration::from_secs(30),
        }
    }

    fn health_check(&self) -> Result<(), String> {
        let url = format!("{}/api/tags", self.base_url);
        
        match self.make_request(&url, "") {
            Ok(response) => {
                if response.status_code == 200 {
                    Ok(())
                } else {
                    Err(format!("HTTP {}", response.status_code))
                }
            }
            Err(e) => Err(format!("Connection failed: {}", e)),
        }
    }

    fn list_models(&self) -> Result<Vec<String>, String> {
        let url = format!("{}/api/tags", self.base_url);
        
        match self.make_request(&url, "") {
            Ok(response) => {
                if response.status_code == 200 {
                    self.parse_models_from_response(&response.body)
                } else {
                    Err(format!("HTTP {}", response.status_code))
                }
            }
            Err(e) => Err(format!("Failed to list models: {}", e)),
        }
    }

    fn chat(&self, messages: &[Message]) -> Result<String, String> {
        let url = format!("{}/api/chat", self.base_url);
        let body = self.create_chat_request_body(messages, false);
        
        match self.make_request(&url, &body) {
            Ok(response) => {
                if response.status_code == 200 {
                    self.parse_chat_response(&response.body)
                } else {
                    Err(format!("HTTP {}: {}", response.status_code, response.body))
                }
            }
            Err(e) => Err(format!("Chat request failed: {}", e)),
        }
    }

    fn stream_chat(&self, messages: &[Message]) -> Result<Vec<String>, String> {
        let url = format!("{}/api/chat", self.base_url);
        let body = self.create_chat_request_body(messages, true);
        
        match self.make_request(&url, &body) {
            Ok(response) => {
                if response.status_code == 200 {
                    self.parse_stream_response(&response.body)
                } else {
                    Err(format!("HTTP {}: {}", response.status_code, response.body))
                }
            }
            Err(e) => Err(format!("Stream request failed: {}", e)),
        }
    }

    fn pull_model(&self, model: &str) -> Result<(), String> {
        let url = format!("{}/api/pull", self.base_url);
        let body = format!(r#"{{"name": "{}"}}"#, model);
        
        println!("Pulling model: {} (this may take a while)...", model);
        
        match self.make_request(&url, &body) {
            Ok(response) => {
                if response.status_code == 200 {
                    println!("Model {} pulled successfully!", model);
                    Ok(())
                } else {
                    Err(format!("HTTP {}: {}", response.status_code, response.body))
                }
            }
            Err(e) => Err(format!("Failed to pull model {}: {}", model, e)),
        }
    }

    // Private helper methods
    fn create_chat_request_body(&self, messages: &[Message], stream: bool) -> String {
        let mut messages_json = String::from("[");
        for (i, msg) in messages.iter().enumerate() {
            if i > 0 {
                messages_json.push_str(",");
            }
            messages_json.push_str(&format!(
                r#"{{"role":"{}","content":"{}"}}"#,
                self.escape_json(&msg.role),
                self.escape_json(&msg.content)
            ));
        }
        messages_json.push_str("]");

        format!(
            r#"{{"model":"{}","messages":{},"stream":{}}}"#,
            self.model, messages_json, stream
        )
    }

    fn escape_json(&self, text: &str) -> String {
        text.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t")
    }

    fn make_request(&self, url: &str, body: &str) -> Result<HttpResponse, String> {
        // Simple URL parsing
        let (host, port, path) = self.parse_url(url)?;
        
        let mut stream = TcpStream::connect((host.as_str(), port))
            .map_err(|e| format!("Failed to connect to {}:{}", host, e))?;

        stream.set_read_timeout(Some(self.timeout))
            .map_err(|e| format!("Failed to set read timeout: {}", e))?;
        stream.set_write_timeout(Some(self.timeout))
            .map_err(|e| format!("Failed to set write timeout: {}", e))?;

        // Build HTTP request
        let request = format!(
            "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            path, host, body.len(), body
        );

        // Send request
        stream.write_all(request.as_bytes())
            .map_err(|e| format!("Failed to write request: {}", e))?;

        // Read response
        let mut reader = BufReader::new(&stream);
        let mut response_buffer = Vec::new();
        reader.read_to_end(&mut response_buffer)
            .map_err(|e| format!("Failed to read response: {}", e))?;

        let response_text = String::from_utf8(response_buffer)
            .map_err(|e| format!("Invalid UTF-8 in response: {}", e))?;

        self.parse_http_response(&response_text)
    }

    fn parse_url(&self, url: &str) -> Result<(String, u16, String), String> {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err("URL must start with http:// or https://".to_string());
        }

        let url_no_scheme = url.trim_start_matches("http://").trim_start_matches("https://");
        let parts: Vec<&str> = url_no_scheme.split('/').collect();
        
        if parts.len() < 2 {
            return Err("Invalid URL format".to_string());
        }

        let host_part = parts[0];
        let path_part = if parts.len() > 1 { parts[1].to_string() } else { "/".to_string() };

        let (host, port) = if let Some(port_pos) = host_part.find(':') {
            let host = host_part[..port_pos].to_string();
            let port_str = host_part[port_pos + 1..].to_string();
            let port = port_str.parse::<u16>()
                .map_err(|_| "Invalid port".to_string())?;
            (host, port)
        } else {
            (host_part.to_string(), 11434)
        };

        Ok((host, port, path_part.to_string()))
    }

    fn parse_http_response(&self, response_text: &str) -> Result<HttpResponse, String> {
        let lines: Vec<&str> = response_text.lines().collect();
        
        if lines.is_empty() {
            return Err("Empty response".to_string());
        }

        let status_line = lines[0];
        let parts: Vec<&str> = status_line.split_whitespace().collect();
        
        if parts.len() < 2 {
            return Err("Invalid status line".to_string());
        }

        let status_code = parts[1].parse::<u16>()
            .map_err(|_| "Invalid status code".to_string())?;

        let mut body = String::new();
        let mut in_body = false;
        
        for line in lines.iter().skip(1) {
            if line.is_empty() {
                in_body = true;
                continue;
            }
            if in_body {
                body.push_str(line);
                body.push('\n');
            }
        }

        Ok(HttpResponse {
            status_code,
            body: body.trim().to_string(),
        })
    }

    fn parse_models_from_response(&self, response_body: &str) -> Result<Vec<String>, String> {
        // Simple JSON parsing for models array
        if let Some(models_start) = response_body.find("\"models\":[") {
            let models_part = &response_body[models_start + 10..];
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
            Err("Failed to find models array".to_string())
        }
    }

    fn parse_chat_response(&self, response_body: &str) -> Result<String, String> {
        // Simple JSON parsing for message content
        if let Some(content_start) = response_body.find("\"content\":\"") {
            let content_part = &response_body[content_start + 11..];
            if let Some(content_end) = content_part.find("\"") {
                Ok(content_part[..content_end].to_string())
            } else {
                Err("Failed to parse content".to_string())
            }
        } else {
            Err("No content found in response".to_string())
        }
    }

    fn parse_stream_response(&self, response_body: &str) -> Result<Vec<String>, String> {
        let mut chunks = Vec::new();
        
        for line in response_body.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            
            if line.starts_with("{\"response\"") {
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
            } else if line.starts_with("{\"message\"") {
                // This is a final message
                if let Some(content_start) = line.find("\"content\":\"") {
                    let content_part = &line[content_start + 11..];
                    if let Some(content_end) = content_part.find("\"") {
                        let chunk = content_part[..content_end].to_string();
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

#[derive(Debug)]
struct HttpResponse {
    status_code: u16,
    body: String,
}

// Plugin system
trait Plugin: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn process_message(&self, message: &Message) -> Message;
    fn should_handle(&self, message: &Message) -> bool;
}

struct RustOptimizerPlugin;

impl Plugin for RustOptimizerPlugin {
    fn name(&self) -> &str {
        "rust_optimizer"
    }

    fn description(&self) -> &str {
        "Optimizes Rust code for better performance"
    }

    fn process_message(&self, message: &Message) -> Message {
        let mut content = message.content.clone();
        
        if !self.should_handle(message) {
            return message.clone();
        }
        
        if content.contains("Vec::new()") && content.contains(".push(") {
            content.push_str("\n\n[Rust Optimization]: Consider using Vec::with_capacity() for better performance");
        }
        
        if content.contains("clone()") {
            content.push_str("\n\n[Rust Optimization]: Avoid unnecessary cloning, use references instead");
        }
        
        if content.contains("unsafe") {
            content.push_str("\n\n[Rust Optimization]: Minimize unsafe code, ensure all invariants are checked");
        }
        
        if content.contains(".unwrap()") {
            content.push_str("\n\n[Rust Optimization]: Replace unwrap() with proper error handling");
        }

        Message {
            role: message.role.clone(),
            content,
        }
    }

    fn should_handle(&self, message: &Message) -> bool {
        message.content.contains("rust") || 
        message.content.contains("Rust") ||
        message.content.contains("```rust") ||
        message.content.contains("fn ") ||
        message.content.contains("let mut")
    }
}

struct CppAnalyzerPlugin;

impl Plugin for CppAnalyzerPlugin {
    fn name(&self) -> &str {
        "cpp_analyzer"
    }

    fn description(&self) -> &str {
        "Analyzes C++ code for potential improvements"
    }

    fn process_message(&self, message: &Message) -> Message {
        let mut content = message.content.clone();
        
        if !self.should_handle(message) {
            return message.clone();
        }
        
        if content.contains("new ") || content.contains("delete ") {
            content.push_str("\n\n[C++ Analysis]: Consider using smart pointers (unique_ptr, shared_ptr) instead of raw new/delete");
        }
        
        if content.contains("NULL") {
            content.push_str("\n\n[C++ Analysis]: Use nullptr instead of NULL (C++11 and later)");
        }
        
        if content.contains("using namespace std") {
            content.push_str("\n\n[C++ Analysis]: Avoid 'using namespace std' in header files");
        }
        
        if content.contains("std::vector") && content.contains(".push(") {
            content.push_str("\n\n[C++ Analysis]: Consider using std::vector::reserve() for better performance");
        }

        Message {
            role: message.role.clone(),
            content,
        }
    }

    fn should_handle(&self, message: &Message) -> bool {
        message.content.contains("cpp") || 
        message.content.contains("C++") ||
        message.content.contains("```cpp") ||
        message.content.contains("std::")
    }
}

struct PluginManager {
    plugins: std::collections::HashMap<String, Box<dyn Plugin>>,
}

impl PluginManager {
    fn new() -> Self {
        Self {
            plugins: std::collections::HashMap::new(),
        }
    }

    fn load_plugin(&mut self, plugin: Box<dyn Plugin>) {
        let name = plugin.name().to_string();
        println!("Loading plugin: {}", name);
        self.plugins.insert(name, plugin);
    }

    fn list_plugins(&self) -> Vec<String> {
        self.plugins.keys().cloned().collect()
    }

    fn process_message(&self, message: &Message) -> Message {
        let mut processed = message.clone();
        
        for plugin in self.plugins.values() {
            if plugin.should_handle(&processed) {
                processed = plugin.process_message(&processed);
            }
        }
        
        processed
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Ollama Demo ===");
    println!("This connects to actual Ollama server (no mocks)\n");

    // Create Ollama client
    let client = OllamaClient::new("llama2".to_string());

    // Create plugin manager
    let mut plugin_manager = PluginManager::new();
    plugin_manager.load_plugin(Box::new(RustOptimizerPlugin));
    plugin_manager.load_plugin(Box::new(CppAnalyzerPlugin));

    println!("Plugins loaded: {:?}", plugin_manager.list_plugins());

    // Check Ollama availability
    println!("\n=== Checking Ollama Server ===");
    match client.health_check() {
        Ok(_) => println!("✅ Ollama server is available"),
        Err(e) => {
            println!("❌ Ollama server not available: {}", e);
            println!("Please make sure Ollama is running: ollama serve");
            return Ok(());
        }
    }

    // List available models
    println!("\n=== Available Models ===");
    match client.list_models() {
        Ok(models) => {
            if models.is_empty() {
                println!("No models found. Install with: ollama pull <model>");
            } else {
                for model in models {
                    println!("  - {}", model);
                }
            }
        }
        Err(e) => println!("Failed to list models: {}", e),
    }

    // Test chat functionality
    println!("\n=== Testing Chat ===");
    
    let test_scenarios = vec![
        ("Basic Question", "What is the capital of France?"),
        ("Rust Code", "```rust\nlet mut v = Vec::new();\nv.push(42);\n```"),
        ("C++ Code", "```cpp\nint* p = new int(42);\ndelete p;\n```"),
        ("Technical", "Explain quantum computing in simple terms"),
        ("Creative", "Write a short poem about programming"),
    ];

    for (scenario_name, content) in test_scenarios {
        println!("\n--- {} ---", scenario_name);
        print!("User: ");
        io::stdout().flush()?;
        println!("{}", content);

        let message = Message {
            role: "user".to_string(),
            content: content.to_string(),
        };

        // Process through plugins
        let processed_message = plugin_manager.process_message(&message);
        
        // Send to Ollama
        print!("Assistant: ");
        io::stdout().flush()?;
        
        match client.chat(&[processed_message]) {
            Ok(response) => println!("{}", response),
            Err(e) => println!("Error: {}", e),
        }
    }

    // Test streaming
    println!("\n=== Testing Streaming ===");
    let stream_message = Message {
        role: "user".to_string(),
        content: "Count from 1 to 5".to_string(),
    };

    println!("User: {}", stream_message.content);
    print!("Assistant (streaming): ");
    io::stdout().flush()?;

    match client.stream_chat(&[stream_message]) {
        Ok(chunks) => {
            for (i, chunk) in chunks.iter().enumerate() {
                print!("{}", chunk);
                io::stdout().flush()?;
                if i == chunks.len() - 1 {
                    println!("\n[Stream complete]");
                }
            }
        }
        Err(e) => println!("Streaming error: {}", e),
    }

    // Optional: Pull a model if needed
    println!("\n=== Model Management ===");
    println!("Available commands:");
    println!("  - Pull a model: ollama pull <model_name>");
    println!("  - List models: ollama list");
    println!("  - Run server: ollama serve");
    println!("  - Popular models: llama2, mistral, codellama, vicuna");

    println!("\n=== Demo Complete ===");
    println!("Ollama integration demonstrated:");
    println!("  - Actual HTTP connection to Ollama server");
    println!("  - Real model listing and chat");
    println!("  - Streaming response handling");
    println!("  - Plugin system integration");
    println!("  - Error handling for network issues");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ollama_client_creation() {
        let client = OllamaClient::new("llama2".to_string());
        assert_eq!(client.model, "llama2");
        assert_eq!(client.base_url, "http://localhost:11434");
    }

    #[test]
    fn test_url_parsing() {
        let client = OllamaClient::new("test".to_string());
        let (host, port, path) = client.parse_url("http://localhost:11434/api/chat").unwrap();
        assert_eq!(host, "localhost");
        assert_eq!(port, 11434);
        assert_eq!(path, "/api/chat");
    }

    #[test]
    fn test_plugin_manager() {
        let mut manager = PluginManager::new();
        manager.load_plugin(Box::new(RustOptimizerPlugin));
        
        assert_eq!(manager.list_plugins().len(), 1);
        
        let message = Message {
            role: "user".to_string(),
            content: "let mut v = Vec::new(); v.push(1);".to_string(),
        };
        
        let processed = manager.process_message(&message);
        assert!(processed.content.contains("Rust Optimization"));
    }

    #[test]
    fn test_rust_plugin() {
        let plugin = RustOptimizerPlugin;
        
        let message = Message {
            role: "user".to_string(),
            content: "let mut v = Vec::new(); v.push(1);".to_string(),
        };
        
        assert!(plugin.should_handle(&message));
        
        let processed = plugin.process_message(&message);
        assert!(processed.content.contains("Rust Optimization"));
    }

    #[test]
    fn test_json_escaping() {
        let client = OllamaClient::new("test".to_string());
        
        assert_eq!(client.escape_json("hello"), "hello");
        assert_eq!(client.escape_json("hello \"world\""), "hello \\\"world\\\"");
        assert_eq!(client.escape_json("line1\nline2"), "line1\\nline2");
    }

    #[test]
    fn test_http_response_parsing() {
        let client = OllamaClient::new("test".to_string());
        
        let response_text = "HTTP/1.1 200 OK\r\n\r\n{\"content\":\"hello\"}";
        let response = client.parse_http_response(response_text).unwrap();
        
        assert_eq!(response.status_code, 200);
        assert_eq!(response.body, "{\"content\":\"hello\"}");
    }
}
