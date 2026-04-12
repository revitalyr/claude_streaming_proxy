//! Simple Plugin Example
//! 
//! This example demonstrates the working plugin system
//! with Rust and C++ code analysis plugins.

use claude_streaming_proxy::simple_plugins::*;
use claude_streaming_proxy::traits::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    println!("=== Claude Streaming Proxy - Simple Plugin Demo ===");

    // Create plugin manager
    let mut plugin_manager = SimplePluginManager::new();

    // Load plugins
    println!("\nLoading plugins...");
    plugin_manager.load_plugin("rust_optimizer").await?;
    plugin_manager.load_plugin("cpp_analyzer").await?;

    println!("Loaded {} plugins:", plugin_manager.get_plugins_count());
    for name in plugin_manager.get_plugin_names() {
        println!("  - {}", name);
    }

    // Test Rust code analysis
    println!("\n=== Testing Rust Plugin ===");
    let rust_messages = vec![
        Message {
            role: "user".to_string(),
            content: "Help me optimize this Rust code:\n```rust\nlet mut v = Vec::new();\nfor i in 0..1000 {\n    v.push(i.clone());\n}\n```".to_string(),
        }
    ];

    let rust_context = PluginContext {
        request_id: "rust-test".to_string(),
        client_id: "demo".to_string(),
        metadata: serde_json::json!({"language": "rust"}),
    };

    let processed = plugin_manager.process_messages(rust_messages.clone(), &rust_context).await?;
    println!("Rust analysis result:");
    println!("{}", processed[0].content);

    // Test C++ code analysis
    println!("\n=== Testing C++ Plugin ===");
    let cpp_messages = vec![
        Message {
            role: "user".to_string(),
            content: "Help me improve this C++ code:\n```cpp\nint* arr = new int[1000];\nfor (int i = 0; i < 1000; i++) {\n    arr[i] = i;\n}\ndelete[] arr;\n```".to_string(),
        }
    ];

    let cpp_context = PluginContext {
        request_id: "cpp-test".to_string(),
        client_id: "demo".to_string(),
        metadata: serde_json::json!({"language": "cpp"}),
    };

    let processed = plugin_manager.process_messages(cpp_messages, &cpp_context).await?;
    println!("C++ analysis result:");
    println!("{}", processed[0].content);

    // Test plugin management
    println!("\n=== Testing Plugin Management ===");
    println!("Unloading rust_optimizer plugin...");
    plugin_manager.unload_plugin("rust_optimizer").await?;
    println!("Remaining plugins: {}", plugin_manager.get_plugins_count());

    // Test with no Rust plugin
    let processed = plugin_manager.process_messages(rust_messages.clone(), &rust_context).await?;
    println!("Rust code without plugin (no optimization suggestions):");
    println!("{}", processed[0].content);

    println!("\n=== Demo Complete ===");
    println!("The plugin system successfully:");
    println!("  - Loaded and managed plugins dynamically");
    println!("  - Processed messages through plugin chains");
    println!("  - Provided language-specific code analysis");
    println!("  - Demonstrated plugin unloading");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_plugin_system() {
        let mut manager = SimplePluginManager::new();
        
        // Test loading
        manager.load_plugin("rust_optimizer").await.unwrap();
        assert_eq!(manager.get_plugins_count(), 1);
        
        // Test processing
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "```rust\nlet mut v = Vec::new();\nv.push(1);\n```".to_string(),
            }
        ];
        
        let context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            metadata: serde_json::json!({"language": "rust"}),
        };
        
        let result = manager.process_messages(messages, &context).await.unwrap();
        assert!(result[0].content.contains("Rust Optimization"));
    }

    #[tokio::test]
    async fn test_multiple_plugins() {
        let mut manager = SimplePluginManager::new();
        
        // Load both plugins
        manager.load_plugin("rust_optimizer").await.unwrap();
        manager.load_plugin("cpp_analyzer").await.unwrap();
        assert_eq!(manager.get_plugins_count(), 2);
        
        // Test Rust code
        let rust_messages = vec![
            Message {
                role: "user".to_string(),
                content: "```rust\nlet x = 5;\n```".to_string(),
            }
        ];
        
        let rust_context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            metadata: serde_json::json!({"language": "rust"}),
        };
        
        let result = manager.process_messages(rust_messages, &rust_context).await.unwrap();
        assert!(result[0].content.contains("Rust Optimization"));
        
        // Test C++ code
        let cpp_messages = vec![
            Message {
                role: "user".to_string(),
                content: "```cpp\nint x = 5;\n```".to_string(),
            }
        ];
        
        let cpp_context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            metadata: serde_json::json!({"language": "cpp"}),
        };
        
        let result = manager.process_messages(cpp_messages, &cpp_context).await.unwrap();
        assert!(result[0].content.contains("C++ Analysis"));
    }
}
