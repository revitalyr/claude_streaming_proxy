//! Standalone Ollama Demo
//! 
//! This example demonstrates Ollama integration concepts
//! without requiring external dependencies.

use std::collections::HashMap;
use std::io::{self, Write};

// Simple message structure
#[derive(Debug, Clone)]
struct Message {
    role: String,
    content: String,
}

// Mock Ollama client for demonstration
struct MockOllamaClient {
    model: String,
    responses: HashMap<String, Vec<String>>,
}

impl MockOllamaClient {
    fn new(model: &str) -> Self {
        let mut responses = HashMap::new();
        
        // Pre-defined responses for demonstration
        responses.insert(
            "What is the capital of France?".to_string(),
            vec![
                "The capital of France is Paris.".to_string(),
                "It's known as the \"City of Light\" and is famous for the Eiffel Tower.".to_string(),
                "Paris has been France's capital since 987 AD.".to_string(),
            ]
        );
        
        responses.insert(
            "Explain quantum computing in simple terms".to_string(),
            vec![
                "Quantum computing uses quantum bits (qubits) instead of classical bits.".to_string(),
                "Qubits can exist in multiple states simultaneously due to superposition.".to_string(),
                "This allows quantum computers to process many possibilities at once.".to_string(),
                "Quantum computers excel at certain problems like cryptography and simulation.".to_string(),
            ]
        );
        
        responses.insert(
            "Write a short poem about programming".to_string(),
            vec![
                "In lines of code, we build and create,".to_string(),
                "Each function a digital fate.".to_string(),
                "Logic flows like rivers deep,".to_string(),
                "While bugs and errors we try to sate.".to_string(),
                "Through loops and branches we navigate,".to_string(),
                "Creating tools that innovate.".to_string(),
                "In syntax and structure, we find our way,".to_string(),
                "Programming's art, here to stay.".to_string(),
            ]
        );
        
        responses.insert(
            "Help me optimize this Rust code".to_string(),
            vec![
                "For your Rust code with Vec::new() and push(), consider these optimizations:".to_string(),
                "1. Use Vec::with_capacity() when you know the expected size to avoid reallocations.".to_string(),
                "2. Avoid cloning in loops - use references or indices instead.".to_string(),
                "3. Consider using iterators and functional programming patterns.".to_string(),
                "4. For large data sets, think about using more efficient data structures.".to_string(),
            ]
        );

        Self {
            model: model.to_string(),
            responses,
        }
    }

    async fn chat(&self, messages: &[Message]) -> Result<String, String> {
        // Simulate network delay
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        
        // Get the last user message
        if let Some(last_message) = messages.last() {
            if let Some(response_chunks) = self.responses.get(&last_message.content) {
                Ok(response_chunks.join(" "))
            } else {
                Ok(format!("I don't have a specific response for: \"{}\"", last_message.content))
            }
        } else {
            Err("No messages provided".to_string())
        }
    }

    async fn chat_stream(&self, messages: &[Message]) -> Result<Vec<String>, String> {
        // Simulate streaming response
        let full_response = self.chat(messages).await?;
        
        // Split response into chunks for streaming effect
        let words: Vec<&str> = full_response.split_whitespace().collect();
        let mut chunks = Vec::new();
        let mut current_chunk = String::new();
        
        for (i, word) in words.iter().enumerate() {
            if i > 0 && i % 3 == 0 {
                chunks.push(current_chunk.clone());
                current_chunk.clear();
            }
            current_chunk.push_str(word);
            current_chunk.push(' ');
        }
        
        if !current_chunk.is_empty() {
            chunks.push(current_chunk.trim().to_string());
        }
        
        Ok(chunks)
    }

    async fn health_check(&self) -> Result<(), String> {
        // Simulate health check
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        Ok(())
    }

    async fn list_models(&self) -> Result<Vec<String>, String> {
        // Simulate model listing
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        Ok(vec![
            "llama2".to_string(),
            "llama2:7b".to_string(),
            "mistral".to_string(),
            "codellama".to_string(),
            "vicuna".to_string(),
        ])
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
            content.push_str("\n\n[Rust Optimization]: Consider using Vec::with_capacity() for better performance");
        }
        
        if content.contains("clone()") {
            content.push_str("\n[Rust Optimization]: Avoid unnecessary cloning, use references instead");
        }
        
        if content.contains("unsafe") {
            content.push_str("\n[Rust Optimization]: Minimize unsafe code, ensure all invariants are checked");
        }
        
        if content.contains(".unwrap()") {
            content.push_str("\n[Rust Optimization]: Replace unwrap() with proper error handling");
        }

        Message {
            role: message.role.clone(),
            content,
        }
    }
}

struct CppAnalyzerPlugin;

impl Plugin for CppAnalyzerPlugin {
    fn name(&self) -> &str {
        "cpp_analyzer"
    }

    fn process_message(&self, message: &Message) -> Message {
        let mut content = message.content.clone();
        
        if content.contains("new ") || content.contains("delete ") {
            content.push_str("\n\n[C++ Analysis]: Consider using smart pointers instead of raw new/delete");
        }
        
        if content.contains("NULL") {
            content.push_str("\n\n[C++ Analysis]: Use nullptr instead of NULL (C++11 and later)");
        }
        
        if content.contains("using namespace std") {
            content.push_str("\n\n[C++ Analysis]: Avoid 'using namespace std' in header files");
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
        println!("Loading plugin: {}", name);
        self.plugins.insert(name, plugin);
    }

    fn process_message(&self, message: &Message) -> Message {
        let mut processed = message.clone();
        
        for plugin in self.plugins.values() {
            processed = plugin.process_message(&processed);
        }
        
        processed
    }

    fn list_plugins(&self) -> Vec<String> {
        self.plugins.keys().cloned().collect()
    }
}

async fn run_demo() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Ollama Demo (Standalone) ===");
    println!("This demo shows Ollama integration concepts with a mock client\n");

    // Create mock Ollama client
    let client = MockOllamaClient::new("llama2");

    // Health check
    println!("Checking Ollama availability...");
    match client.health_check().await {
        Ok(_) => println!("Ollama is available!"),
        Err(e) => println!("Ollama not available: {}", e),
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
    plugin_manager.load_plugin(Box::new(CppAnalyzerPlugin));

    println!("\nLoaded plugins: {}", plugin_manager.list_plugins().len());

    // Test messages
    let test_scenarios = vec![
        ("Basic Question", vec![
            Message {
                role: "user".to_string(),
                content: "What is the capital of France?".to_string(),
            }
        ]),
        ("Code Analysis", vec![
            Message {
                role: "user".to_string(),
                content: "Help me optimize this Rust code:\n```rust\nlet mut v = Vec::new();\nfor i in 0..1000 {\n    v.push(i.clone());\n}\n```".to_string(),
            }
        ]),
        ("C++ Code", vec![
            Message {
                role: "user".to_string(),
                content: "Is this C++ code safe?\n```cpp\nint* p = new int(42);\ndelete p;\n```".to_string(),
            }
        ]),
        ("Creative Writing", vec![
            Message {
                role: "user".to_string(),
                content: "Write a short poem about programming".to_string(),
            }
        ]),
        ("Technical Explanation", vec![
            Message {
                role: "user".to_string(),
                content: "Explain quantum computing in simple terms".to_string(),
            }
        ]),
    ];

    for (scenario_name, messages) in test_scenarios {
        println!("\n=== {} ===", scenario_name);
        
        for message in &messages {
            println!("User: {}", message.content);
            
            // Process through plugins
            let processed_message = plugin_manager.process_message(message);
            
            // Send to Ollama
            match client.chat(&[processed_message]).await {
                Ok(response) => println!("Assistant: {}", response),
                Err(e) => println!("Error: {}", e),
            }
        }
    }

    println!("\n=== Streaming Demo ===");
    let stream_message = Message {
        role: "user".to_string(),
        content: "Tell me about the benefits of local AI models".to_string(),
    };

    println!("User: {}", stream_message.content);
    print!("Assistant: ");

    match client.chat_stream(&[stream_message]).await {
        Ok(chunks) => {
            for (i, chunk) in chunks.iter().enumerate() {
                print!("{}", chunk);
                if i == chunks.len() - 1 {
                    println!("\n[Stream complete]");
                }
            }
        }
        Err(e) => println!("Streaming error: {}", e),
    }

    println!("\n=== Plugin Processing Demo ===");
    let complex_message = Message {
        role: "user".to_string(),
        content: "```rust\nlet mut data = Vec::new();\ndata.push(42);\nlet ptr = Box::new(data);\n```".to_string(),
    };

    println!("Original message:");
    println!("{}", complex_message.content);
    
    println!("\nAfter plugin processing:");
    let processed = plugin_manager.process_message(&complex_message);
    println!("{}", processed.content);

    println!("\n=== Demo Complete ===");
    println!("Ollama integration concepts demonstrated:");
    println!("  - Client architecture with health checks");
    println!("  - Model management and listing");
    println!("  - Chat and streaming functionality");
    println!("  - Plugin system for message processing");
    println!("  - Multiple plugin support (Rust & C++)");
    println!("  - Error handling and fallbacks");

    Ok(())
}

fn main() {
    // Use tokio runtime for async demo
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(run_demo());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_client_creation() {
        let client = MockOllamaClient::new("llama2");
        assert_eq!(client.model, "llama2");
        
        // Test health check
        assert!(client.health_check().await.is_ok());
        
        // Test model listing
        let models = client.list_models().await.unwrap();
        assert!(!models.is_empty());
        assert!(models.contains(&"llama2".to_string()));
    }

    #[test]
    async fn test_chat_functionality() {
        let client = MockOllamaClient::new("llama2");
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "What is the capital of France?".to_string(),
            }
        ];
        
        let response = client.chat(&messages).await.unwrap();
        assert!(response.contains("Paris"));
    }

    #[test]
    async fn test_streaming() {
        let client = MockOllamaClient::new("llama2");
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "Test message".to_string(),
            }
        ];
        
        let chunks = client.chat_stream(&messages).await.unwrap();
        assert!(!chunks.is_empty());
    }

    #[test]
    fn test_plugin_manager() {
        let mut manager = PluginManager::new();
        manager.load_plugin(Box::new(RustOptimizerPlugin));
        manager.load_plugin(Box::new(CppAnalyzerPlugin));
        
        assert_eq!(manager.list_plugins().len(), 2);
        
        let message = Message {
            role: "user".to_string(),
            content: "let mut v = Vec::new(); v.push(1);".to_string(),
        };
        
        let processed = manager.process_message(&message);
        assert!(processed.content.contains("Vec::with_capacity"));
    }

    #[test]
    fn test_rust_plugin() {
        let plugin = RustOptimizerPlugin;
        
        let message = Message {
            role: "user".to_string(),
            content: "let mut v = Vec::new(); v.push(1);".to_string(),
        };
        
        let processed = plugin.process_message(&message);
        assert!(processed.content.contains("Rust Optimization"));
        assert!(processed.content.contains("Vec::with_capacity"));
    }

    #[test]
    fn test_cpp_plugin() {
        let plugin = CppAnalyzerPlugin;
        
        let message = Message {
            role: "user".to_string(),
            content: "int* p = new int(42);".to_string(),
        };
        
        let processed = plugin.process_message(&message);
        assert!(processed.content.contains("C++ Analysis"));
        assert!(processed.content.contains("smart pointers"));
    }
}
