//! Working Plugin Demo
//! 
//! This example demonstrates a working plugin system without
//! complex trait hierarchies.

use std::collections::HashMap;

// Simple message structure
#[derive(Debug, Clone)]
struct Message {
    role: String,
    content: String,
}

// Plugin context
#[derive(Debug, Clone)]
struct PluginContext {
    request_id: String,
    client_id: String,
    language: Option<String>,
}

// Plugin trait
trait Plugin: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn process_message(&self, message: &Message, context: &PluginContext) -> Message;
    fn should_handle(&self, context: &PluginContext) -> bool {
        true
    }
}

// Rust Optimizer Plugin
struct RustOptimizerPlugin;

impl Plugin for RustOptimizerPlugin {
    fn name(&self) -> &str {
        "rust_optimizer"
    }

    fn description(&self) -> &str {
        "Optimizes Rust code for better performance"
    }

    fn process_message(&self, message: &Message, context: &PluginContext) -> Message {
        if !self.should_handle(context) {
            return message.clone();
        }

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

    fn should_handle(&self, context: &PluginContext) -> bool {
        context.language.as_ref().map_or(false, |lang| lang == "rust")
    }
}

// C++ Analyzer Plugin
struct CppAnalyzerPlugin;

impl Plugin for CppAnalyzerPlugin {
    fn name(&self) -> &str {
        "cpp_analyzer"
    }

    fn description(&self) -> &str {
        "Analyzes C++ code for potential improvements"
    }

    fn process_message(&self, message: &Message, context: &PluginContext) -> Message {
        if !self.should_handle(context) {
            return message.clone();
        }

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
        
        if content.contains("std::vector") && content.contains(".push(") {
            content.push_str("\n\n[C++ Analysis]: Consider using std::vector::reserve() for better performance");
        }

        Message {
            role: message.role.clone(),
            content,
        }
    }

    fn should_handle(&self, context: &PluginContext) -> bool {
        context.language.as_ref().map_or(false, |lang| lang == "cpp" || lang == "c++")
    }
}

// Plugin Manager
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

    fn process_message(&self, message: &Message, context: &PluginContext) -> Message {
        let mut processed = message.clone();
        
        for plugin in self.plugins.values() {
            if plugin.should_handle(context) {
                processed = plugin.process_message(&processed, context);
            }
        }
        
        processed
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Claude Streaming Proxy - Working Plugin Demo ===");

    // Create plugin manager
    let mut manager = PluginManager::new();

    // Load plugins
    manager.load_plugin(Box::new(RustOptimizerPlugin));
    manager.load_plugin(Box::new(CppAnalyzerPlugin));

    println!("\nLoaded plugins: {}", manager.list_plugins().len());
    for name in manager.list_plugins() {
        println!("  - {}", name);
    }

    // Test Rust code analysis
    println!("\n=== Testing Rust Plugin ===");
    let rust_message = Message {
        role: "user".to_string(),
        content: "Help me optimize this Rust code:\n```rust\nlet mut v = Vec::new();\nfor i in 0..1000 {\n    v.push(i.clone());\n}\n```".to_string(),
    };

    let rust_context = PluginContext {
        request_id: "rust-test".to_string(),
        client_id: "demo".to_string(),
        language: Some("rust".to_string()),
    };

    let processed = manager.process_message(&rust_message, &rust_context);
    println!("Rust analysis result:");
    println!("{}", processed.content);

    // Test C++ code analysis
    println!("\n=== Testing C++ Plugin ===");
    let cpp_message = Message {
        role: "user".to_string(),
        content: "Help me improve this C++ code:\n```cpp\nint* arr = new int[1000];\nfor (int i = 0; i < 1000; i++) {\n    arr[i] = i;\n}\ndelete[] arr;\n```".to_string(),
    };

    let cpp_context = PluginContext {
        request_id: "cpp-test".to_string(),
        client_id: "demo".to_string(),
        language: Some("cpp".to_string()),
    };

    let processed = manager.process_message(&cpp_message, &cpp_context);
    println!("C++ analysis result:");
    println!("{}", processed.content);

    // Test generic message (no specific language)
    println!("\n=== Testing Generic Message ===");
    let generic_message = Message {
        role: "user".to_string(),
        content: "Hello, how are you?".to_string(),
    };

    let generic_context = PluginContext {
        request_id: "generic-test".to_string(),
        client_id: "demo".to_string(),
        language: None,
    };

    let processed = manager.process_message(&generic_message, &generic_context);
    println!("Generic message result:");
    println!("{}", processed.content);

    // Test plugin management
    println!("\n=== Testing Plugin Management ===");
    println!("Unloading rust_optimizer plugin...");
    let unloaded = manager.unload_plugin("rust_optimizer");
    println!("Plugin unloaded: {}", unloaded);
    println!("Remaining plugins: {}", manager.list_plugins().len());

    // Test Rust code without plugin
    let processed = manager.process_message(&rust_message, &rust_context);
    println!("Rust code without plugin:");
    println!("{}", processed.content);

    println!("\n=== Demo Complete ===");
    println!("The plugin system successfully:");
    println!("  - Loaded and managed plugins dynamically");
    println!("  - Processed messages through plugin chains");
    println!("  - Provided language-specific code analysis");
    println!("  - Demonstrated plugin unloading");
    println!("  - Showed conditional plugin execution");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_manager() {
        let mut manager = PluginManager::new();
        
        // Load plugins
        manager.load_plugin(Box::new(RustOptimizerPlugin));
        manager.load_plugin(Box::new(CppAnalyzerPlugin));
        
        assert_eq!(manager.list_plugins().len(), 2);
        assert!(manager.list_plugins().contains(&"rust_optimizer".to_string()));
        assert!(manager.list_plugins().contains(&"cpp_analyzer".to_string()));
        
        // Test unloading
        let unloaded = manager.unload_plugin("rust_optimizer");
        assert!(unloaded);
        assert_eq!(manager.list_plugins().len(), 1);
    }

    #[test]
    fn test_rust_plugin() {
        let plugin = RustOptimizerPlugin;
        
        let message = Message {
            role: "user".to_string(),
            content: "```rust\nlet mut v = Vec::new();\nv.push(1);\n```".to_string(),
        };
        
        let context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            language: Some("rust".to_string()),
        };
        
        let processed = plugin.process_message(&message, &context);
        assert!(processed.content.contains("Rust Optimization"));
        assert!(processed.content.contains("Vec::with_capacity"));
    }

    #[test]
    fn test_cpp_plugin() {
        let plugin = CppAnalyzerPlugin;
        
        let message = Message {
            role: "user".to_string(),
            content: "```cpp\nint* p = new int(42);\ndelete p;\n```".to_string(),
        };
        
        let context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            language: Some("cpp".to_string()),
        };
        
        let processed = plugin.process_message(&message, &context);
        assert!(processed.content.contains("C++ Analysis"));
        assert!(processed.content.contains("smart pointers"));
    }

    #[test]
    fn test_plugin_conditional_execution() {
        let plugin = RustOptimizerPlugin;
        
        let message = Message {
            role: "user".to_string(),
            content: "```rust\nlet x = 5;\n```".to_string(),
        };
        
        // Should process with Rust context
        let rust_context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            language: Some("rust".to_string()),
        };
        
        let processed = plugin.process_message(&message, &rust_context);
        assert!(processed.content.contains("Rust Optimization"));
        
        // Should not process with C++ context
        let cpp_context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            language: Some("cpp".to_string()),
        };
        
        let processed = plugin.process_message(&message, &cpp_context);
        assert!(!processed.content.contains("Rust Optimization"));
    }
}
