//! Ollama Concept Demo - Fixed Version
//! 
//! This example demonstrates the concepts and architecture
//! for Ollama integration without requiring external dependencies.

use std::collections::HashMap;
use std::thread;
use std::time::Duration;

// Simple message structure
#[derive(Debug, Clone)]
struct Message {
    role: String,
    content: String,
}

impl Message {
    fn contains(&self, pattern: &str) -> bool {
        self.content.contains(pattern)
    }
}

// Ollama provider interface
trait OllamaProvider {
    fn model(&self) -> &str;
    fn chat(&self, messages: &[Message]) -> Result<String, String>;
    fn stream_chat(&self, messages: &[Message]) -> Result<Vec<String>, String>;
    fn health_check(&self) -> Result<(), String>;
    fn list_models(&self) -> Result<Vec<String>, String>;
}

// Mock Ollama provider for demonstration
struct MockOllamaProvider {
    model: String,
    responses: HashMap<String, Vec<String>>,
}

impl MockOllamaProvider {
    fn new(model: &str) -> Self {
        let mut responses = HashMap::new();
        
        // Pre-defined responses
        responses.insert(
            "What is the capital of France?".to_string(),
            vec![
                "The capital of France is Paris.".to_string(),
                "It's known as the \"City of Light\" and is famous for the Eiffel Tower.".to_string(),
                "Paris has been France's capital since 987 AD.".to_string(),
            ]
        );
        
        responses.insert(
            "Explain quantum computing".to_string(),
            vec![
                "Quantum computing uses quantum bits (qubits) instead of classical bits.".to_string(),
                "Qubits can exist in multiple states simultaneously due to superposition.".to_string(),
                "This allows quantum computers to process many possibilities at once.".to_string(),
                "They excel at cryptography, simulation, and optimization problems.".to_string(),
            ]
        );
        
        responses.insert(
            "Benefits of local AI models".to_string(),
            vec![
                "Privacy: Your data stays local and private.".to_string(),
                "Cost: No API fees after initial setup.".to_string(),
                "Speed: No network latency for local processing.".to_string(),
                "Customization: Fine-tune models for your specific use case.".to_string(),
                "Offline capability: Works without internet connection.".to_string(),
                "Data control: Complete control over your data and models.".to_string(),
            ]
        );

        Self {
            model: model.to_string(),
            responses,
        }
    }
}

impl OllamaProvider for MockOllamaProvider {
    fn model(&self) -> &str {
        &self.model
    }

    fn chat(&self, messages: &[Message]) -> Result<String, String> {
        // Simulate processing delay
        thread::sleep(Duration::from_millis(300));
        
        if let Some(last_message) = messages.last() {
            if let Some(response_chunks) = self.responses.get(&last_message.content) {
                Ok(response_chunks.join(" "))
            } else {
                Ok(format!("I understand you're asking about: \"{}\"", last_message.content))
            }
        } else {
            Err("No messages provided".to_string())
        }
    }

    fn stream_chat(&self, messages: &[Message]) -> Result<Vec<String>, String> {
        let full_response = self.chat(messages)?;
        
        // Split into chunks for streaming effect
        let words: Vec<&str> = full_response.split_whitespace().collect();
        let mut chunks = Vec::new();
        let mut current_chunk = String::new();
        
        for (i, word) in words.iter().enumerate() {
            if i > 0 && i % 4 == 0 {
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

    fn health_check(&self) -> Result<(), String> {
        thread::sleep(Duration::from_millis(100));
        Ok(())
    }

    fn list_models(&self) -> Result<Vec<String>, String> {
        thread::sleep(Duration::from_millis(150));
        Ok(vec![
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
        ])
    }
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

        if content.contains("HashMap::new()") && content.contains(".insert(") {
            content.push_str("\n\n[Rust Optimization]: Consider using HashMap::with_capacity() when size is known");
        }

        Message {
            role: message.role.clone(),
            content,
        }
    }

    fn should_handle(&self, message: &Message) -> bool {
        message.contains("rust") || 
        message.contains("Rust") ||
        message.contains("```rust") ||
        message.contains("fn ") ||
        message.contains("let mut")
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
        message.contains("cpp") || 
        message.contains("C++") ||
        message.contains("```cpp") ||
        message.contains("std::")
    }
}

struct PythonHelperPlugin;

impl Plugin for PythonHelperPlugin {
    fn name(&self) -> &str {
        "python_helper"
    }

    fn description(&self) -> &str {
        "Provides Python code suggestions and best practices"
    }

    fn process_message(&self, message: &Message) -> Message {
        let mut content = message.content.clone();
        
        if !self.should_handle(message) {
            return message.clone();
        }
        
        if content.contains("import *") {
            content.push_str("\n\n[Python Helper]: Consider using explicit imports instead of wildcard imports");
        }
        
        if content.contains("list.append(") {
            content.push_str("\n\n[Python Helper]: For frequent appends, consider using collections.deque for better performance");
        }
        
        if content.contains("open(") && !content.contains("with") {
            content.push_str("\n\n[Python Helper]: Always use 'with' statements for file operations to ensure proper cleanup");
        }

        Message {
            role: message.role.clone(),
            content,
        }
    }

    fn should_handle(&self, message: &Message) -> bool {
        message.contains("python") || 
        message.contains("Python") ||
        message.contains("```python") ||
        message.contains("def ") ||
        message.contains("import ")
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

    fn unload_plugin(&mut self, name: &str) -> bool {
        println!("Unloading plugin: {}", name);
        self.plugins.remove(name).is_some()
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

    fn get_plugin(&self, name: &str) -> Option<&dyn Plugin> {
        self.plugins.get(name).map(|p| p.as_ref())
    }
}

// Multi-provider system
struct ProviderRegistry {
    providers: HashMap<String, Box<dyn OllamaProvider>>,
    default_provider: Option<String>,
}

impl ProviderRegistry {
    fn new() -> Self {
        Self {
            providers: HashMap::new(),
            default_provider: None,
        }
    }

    fn register_provider(&mut self, name: String, provider: Box<dyn OllamaProvider>) {
        println!("Registering provider: {}", name);
        self.providers.insert(name, provider);
    }

    fn set_default(&mut self, name: String) {
        println!("Setting default provider: {}", name);
        self.default_provider = Some(name);
    }

    fn get_provider(&self, name: &str) -> Option<&dyn OllamaProvider> {
        self.providers.get(name).map(|p| p.as_ref())
    }

    fn get_default(&self) -> Option<&dyn OllamaProvider> {
        self.default_provider.as_ref()
            .and_then(|name| self.get_provider(name))
    }

    fn list_providers(&self) -> Vec<String> {
        self.providers.keys().cloned().collect()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Ollama Provider Concept Demo ===");
    println!("This demonstrates the architecture for Ollama integration\n");

    // Create provider registry
    let mut registry = ProviderRegistry::new();

    // Register multiple providers
    registry.register_provider("llama2".to_string(), Box::new(MockOllamaProvider::new("llama2")));
    registry.register_provider("mistral".to_string(), Box::new(MockOllamaProvider::new("mistral")));
    registry.register_provider("codellama".to_string(), Box::new(MockOllamaProvider::new("codellama")));
    
    // Set default provider
    registry.set_default("llama2".to_string());

    // Create plugin manager
    let mut plugin_manager = PluginManager::new();
    plugin_manager.load_plugin(Box::new(RustOptimizerPlugin));
    plugin_manager.load_plugin(Box::new(CppAnalyzerPlugin));
    plugin_manager.load_plugin(Box::new(PythonHelperPlugin));

    println!("Available providers: {:?}", registry.list_providers());
    println!("Loaded plugins: {:?}", plugin_manager.list_plugins());

    // Demo basic functionality
    demo_provider_health_checks(&registry)?;
    demo_model_listing(&registry)?;
    demo_chat_with_plugins(&registry, &plugin_manager)?;
    demo_streaming(&registry)?;
    demo_provider_switching(&mut registry)?;
    demo_plugin_management(&mut plugin_manager)?;

    println!("\n=== Architecture Demo Complete ===");
    println!("Ollama provider architecture demonstrated:");
    println!("  - Multi-provider support with registry pattern");
    println!("  - Plugin system for message processing");
    println!("  - Health checks and model management");
    println!("  - Streaming and blocking chat modes");
    println!("  - Provider switching and fallback logic");
    println!("  - Plugin loading/unloading management");
    println!("  - Language-specific code analysis");

    Ok(())
}

fn demo_provider_health_checks(registry: &ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Provider Health Checks ===");

    for provider_name in registry.list_providers() {
        if let Some(provider) = registry.get_provider(&provider_name) {
            print!("Checking {}... ", provider_name);
            match provider.health_check() {
                Ok(_) => println!("OK"),
                Err(e) => println!("FAILED: {}", e),
            }
        }
    }

    Ok(())
}

fn demo_model_listing(registry: &ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Model Listing ===");

    for provider_name in registry.list_providers() {
        if let Some(provider) = registry.get_provider(&provider_name) {
            println!("Models available from {}:", provider_name);
            match provider.list_models() {
                Ok(models) => {
                    for model in models {
                        println!("  - {}", model);
                    }
                }
                Err(e) => println!("Error listing models: {}", e),
            }
        }
    }

    Ok(())
}

fn demo_chat_with_plugins(
    registry: &ProviderRegistry,
    plugin_manager: &PluginManager,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Chat with Plugins ===");

    let test_scenarios = vec![
        ("Basic Question", "What is the capital of France?"),
        ("Rust Code", "```rust\nlet mut v = Vec::new();\nv.push(42);\n```"),
        ("C++ Code", "```cpp\nint* p = new int(42);\ndelete p;\n```"),
        ("Python Code", "```python\nimport *\nwith open('file.txt', 'w') as f:\n    f.write('hello')\n```"),
        ("Technical", "Explain quantum computing in simple terms"),
        ("Local AI", "What are the benefits of local AI models?"),
    ];

    for (scenario_name, content) in test_scenarios {
        println!("\n--- {} ---", scenario_name);
        println!("User: {}", content);

        let message = Message {
            role: "user".to_string(),
            content: content.to_string(),
        };

        // Process through plugins
        let processed_message = plugin_manager.process_message(&message);
        
        // Send to default provider
        if let Some(provider) = registry.get_default() {
            match provider.chat(&[processed_message]) {
                Ok(response) => println!("Assistant ({}): {}", provider.model(), response),
                Err(e) => println!("Error: {}", e),
            }
        }
    }

    Ok(())
}

fn demo_streaming(registry: &ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Streaming Demo ===");

    let stream_message = Message {
        role: "user".to_string(),
        content: "Write a short poem about programming".to_string(),
    };

    println!("User: {}", stream_message.content);

    if let Some(provider) = registry.get_default() {
        match provider.stream_chat(&[stream_message]) {
            Ok(chunks) => {
                println!("Assistant ({}): ", provider.model());
                for (i, chunk) in chunks.iter().enumerate() {
                    print!("{}", chunk);
                    if i == chunks.len() - 1 {
                        println!("\n[Stream complete]");
                    }
                }
            }
            Err(e) => println!("Streaming error: {}", e),
        }
    }

    Ok(())
}

fn demo_provider_switching(registry: &mut ProviderRegistry) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Provider Switching Demo ===");

    let test_message = "Compare the performance of different model sizes";
    let message = Message {
        role: "user".to_string(),
        content: test_message.to_string(),
    };

    for provider_name in registry.list_providers() {
        println!("Switching to provider: {}", provider_name);
        registry.set_default(provider_name.clone());

        if let Some(provider) = registry.get_provider(&provider_name) {
            match provider.chat(&[message.clone()]) {
                Ok(response) => {
                    println!("Response ({}): {}", provider.model(), response);
                }
                Err(e) => println!("Error: {}", e),
            }
        }
    }

    Ok(())
}

fn demo_plugin_management(plugin_manager: &mut PluginManager) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Plugin Management Demo ===");

    println!("Current plugins: {:?}", plugin_manager.list_plugins());
    
    // Test plugin-specific processing
    let test_messages = vec![
        ("Rust", "```rust\nlet mut v = Vec::new();\nv.push(1);\n```"),
        ("C++", "```cpp\nint* p = new int(42);\ndelete p;\n```"),
        ("Python", "```python\nimport *\nprint('hello')\n```"),
        ("Generic", "Hello, world!"),
    ];

    for (language, content) in test_messages {
        let message = Message {
            role: "user".to_string(),
            content: content.to_string(),
        };

        println!("\nProcessing {} code:", language);
        let processed = plugin_manager.process_message(&message);
        println!("Result: {}", processed.content);
    }

    // Test plugin unloading
    println!("\nUnloading rust_optimizer plugin...");
    let unloaded = plugin_manager.unload_plugin("rust_optimizer");
    println!("Plugin unloaded: {}", unloaded);

    // Test without Rust plugin
    let rust_message = Message {
        role: "user".to_string(),
        content: "```rust\nlet x = 5;\n```".to_string(),
    };
    
    println!("Rust code without plugin:");
    let processed = plugin_manager.process_message(&rust_message);
    println!("Result: {}", processed.content);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mock_provider_creation() {
        let provider = MockOllamaProvider::new("llama2");
        assert_eq!(provider.model(), "llama2");
        assert!(provider.health_check().is_ok());
    }

    #[test]
    fn test_chat_functionality() {
        let provider = MockOllamaProvider::new("llama2");
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "What is the capital of France?".to_string(),
            }
        ];
        
        let response = provider.chat(&messages).unwrap();
        assert!(response.contains("Paris"));
    }

    #[test]
    fn test_streaming() {
        let provider = MockOllamaProvider::new("llama2");
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "Test message".to_string(),
            }
        ];
        
        let chunks = provider.stream_chat(&messages).unwrap();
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
    fn test_cpp_plugin() {
        let plugin = CppAnalyzerPlugin;
        
        let message = Message {
            role: "user".to_string(),
            content: "int* p = new int(42);".to_string(),
        };
        
        assert!(plugin.should_handle(&message));
        
        let processed = plugin.process_message(&message);
        assert!(processed.content.contains("C++ Analysis"));
    }

    #[test]
    fn test_provider_registry() {
        let mut registry = ProviderRegistry::new();
        
        registry.register_provider("llama2".to_string(), Box::new(MockOllamaProvider::new("llama2")));
        registry.register_provider("mistral".to_string(), Box::new(MockOllamaProvider::new("mistral")));
        
        assert_eq!(registry.list_providers().len(), 2);
        
        registry.set_default("llama2".to_string());
        assert_eq!(registry.get_default().unwrap().model(), "llama2");
    }
}
