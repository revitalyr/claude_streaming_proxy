//! Simplified plugin system for demonstration
//! 
//! This module provides a working plugin system without the complexity
//! of the full trait-based architecture.

use crate::traits::*;
use async_trait::async_trait;
use std::collections::HashMap;

/// Simple plugin manager
pub struct SimplePluginManager {
    plugins: HashMap<String, Box<dyn MessagePlugin>>,
}

impl SimplePluginManager {
    pub fn new() -> Self {
        Self {
            plugins: HashMap::new(),
        }
    }

    pub async fn load_plugin(&mut self, plugin_path: &str) -> Result<(), PluginError> {
        let mut plugin: Box<dyn MessagePlugin> = match plugin_path {
            "rust_optimizer" => Box::new(RustOptimizerPlugin::new()),
            "cpp_analyzer" => Box::new(CppAnalyzerPlugin::new()),
            _ => return Err(PluginError::NotFound(plugin_path.to_string())),
        };
        
        // Initialize the plugin by casting to Plugin trait
        let plugin_ptr = &mut *plugin as *mut Box<dyn MessagePlugin> as *mut dyn Plugin;
        let plugin_ref = unsafe { &mut *plugin_ptr };
        plugin_ref.initialize(serde_json::json!({}))?;
        
        let name = plugin.metadata().name.clone();
        self.plugins.insert(name, plugin);
        Ok(())
    }

    pub async fn unload_plugin(&mut self, plugin_name: &str) -> Result<(), PluginError> {
        self.plugins.remove(plugin_name);
        Ok(())
    }

    pub fn get_plugins_count(&self) -> usize {
        self.plugins.len()
    }

    pub fn get_plugin_names(&self) -> Vec<String> {
        self.plugins.keys().cloned().collect()
    }

    pub async fn process_messages(
        &self,
        messages: Vec<Message>,
        context: &PluginContext,
    ) -> Result<Vec<Message>, PluginError> {
        let mut processed = messages;
        
        for plugin in self.plugins.values() {
            if plugin.should_handle(context) {
                processed = plugin.process_input(processed, context).await?;
            }
        }
        
        Ok(processed)
    }
}

/// Rust optimizer plugin (simplified)
pub struct RustOptimizerPlugin {
    metadata: PluginMetadata,
    initialized: bool,
}

impl RustOptimizerPlugin {
    pub fn new() -> Self {
        Self {
            metadata: PluginMetadata {
                name: "rust_optimizer".to_string(),
                version: "1.0.0".to_string(),
                description: "Rust code optimization plugin".to_string(),
                author: "Claude Proxy Team".to_string(),
                capabilities: vec![
                    "code_analysis".to_string(),
                    "performance_optimization".to_string(),
                ],
            },
            initialized: false,
        }
    }

    fn analyze_rust_code(&self, code: &str) -> String {
        let mut suggestions = String::from("[Rust Optimization]:\n");
        
        if code.contains("Vec::new()") && code.contains(".push(") {
            suggestions.push_str("- Consider using Vec::with_capacity() for better performance\n");
        }
        
        if code.contains("clone()") {
            suggestions.push_str("- Avoid unnecessary cloning, use references instead\n");
        }
        
        if code.contains("unsafe") {
            suggestions.push_str("- Minimize unsafe code, ensure all invariants are checked\n");
        }
        
        if code.contains(".unwrap()") {
            suggestions.push_str("- Replace unwrap() with proper error handling\n");
        }
        
        if suggestions == "[Rust Optimization]:\n" {
            suggestions.push_str("No specific optimizations found\n");
        }
        
        suggestions
    }
}

impl Plugin for RustOptimizerPlugin {
    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }

    fn initialize(&mut self, _config: serde_json::Value) -> Result<(), PluginError> {
        self.initialized = true;
        Ok(())
    }

    fn cleanup(&mut self) -> Result<(), PluginError> {
        self.initialized = false;
        Ok(())
    }

    fn plugin_type(&self) -> PluginType {
        PluginType::Message
    }
}

#[async_trait]
impl MessagePlugin for RustOptimizerPlugin {
    async fn process_input(
        &self,
        messages: Vec<Message>,
        context: &PluginContext,
    ) -> Result<Vec<Message>, PluginError> {
        if !self.initialized {
            return Err(PluginError::Execution("Plugin not initialized".to_string()));
        }

        let mut processed = messages;
        
        for message in &mut processed {
            if message.content.contains("rust") || 
               message.content.contains("```rust") ||
               message.content.contains("fn ") {
                
                let analysis = self.analyze_rust_code(&message.content);
                message.content.push_str(&format!("\n\n{}", analysis));
            }
        }

        Ok(processed)
    }

    async fn process_output(
        &self,
        chunk: StreamChunk,
        _context: &PluginContext,
    ) -> Result<StreamChunk, PluginError> {
        Ok(chunk)
    }

    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }

    fn should_handle(&self, context: &PluginContext) -> bool {
        context.metadata.get("language")
            .and_then(|v| v.as_str())
            .map(|s| s == "rust")
            .unwrap_or(false)
    }
}

/// C++ analyzer plugin (simplified)
pub struct CppAnalyzerPlugin {
    metadata: PluginMetadata,
    initialized: bool,
}

impl CppAnalyzerPlugin {
    pub fn new() -> Self {
        Self {
            metadata: PluginMetadata {
                name: "cpp_analyzer".to_string(),
                version: "1.0.0".to_string(),
                description: "C++ code analysis plugin".to_string(),
                author: "Claude Proxy Team".to_string(),
                capabilities: vec![
                    "code_analysis".to_string(),
                    "performance_optimization".to_string(),
                ],
            },
            initialized: false,
        }
    }

    fn analyze_cpp_code(&self, code: &str) -> String {
        let mut suggestions = String::from("[C++ Analysis]:\n");
        
        if code.contains("new ") || code.contains("delete ") {
            suggestions.push_str("- Consider using smart pointers instead of raw new/delete\n");
        }
        
        if code.contains("NULL") {
            suggestions.push_str("- Use nullptr instead of NULL (C++11 and later)\n");
        }
        
        if code.contains("using namespace std") {
            suggestions.push_str("- Avoid 'using namespace std' in header files\n");
        }
        
        if code.contains("std::vector") && code.contains(".push(") {
            suggestions.push_str("- Consider using std::vector::reserve() for better performance\n");
        }
        
        if suggestions == "[C++ Analysis]:\n" {
            suggestions.push_str("No specific suggestions found\n");
        }
        
        suggestions
    }
}

impl Plugin for CppAnalyzerPlugin {
    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }

    fn initialize(&mut self, _config: serde_json::Value) -> Result<(), PluginError> {
        self.initialized = true;
        Ok(())
    }

    fn cleanup(&mut self) -> Result<(), PluginError> {
        self.initialized = false;
        Ok(())
    }

    fn plugin_type(&self) -> PluginType {
        PluginType::Message
    }
}

#[async_trait]
impl MessagePlugin for CppAnalyzerPlugin {
    async fn process_input(
        &self,
        messages: Vec<Message>,
        context: &PluginContext,
    ) -> Result<Vec<Message>, PluginError> {
        if !self.initialized {
            return Err(PluginError::Execution("Plugin not initialized".to_string()));
        }

        let mut processed = messages;
        
        for message in &mut processed {
            if message.content.contains("c++") || 
               message.content.contains("cpp") ||
               message.content.contains("```cpp") {
                
                let analysis = self.analyze_cpp_code(&message.content);
                message.content.push_str(&format!("\n\n{}", analysis));
            }
        }

        Ok(processed)
    }

    async fn process_output(
        &self,
        chunk: StreamChunk,
        _context: &PluginContext,
    ) -> Result<StreamChunk, PluginError> {
        Ok(chunk)
    }

    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }

    fn should_handle(&self, context: &PluginContext) -> bool {
        context.metadata.get("language")
            .and_then(|v| v.as_str())
            .map(|s| s == "cpp" || s == "c++")
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_simple_plugin_manager() {
        let mut manager = SimplePluginManager::new();
        
        // Test loading plugins
        manager.load_plugin("rust_optimizer").await.unwrap();
        manager.load_plugin("cpp_analyzer").await.unwrap();
        
        assert_eq!(manager.get_plugins_count(), 2);
        
        let names = manager.get_plugin_names();
        assert!(names.contains(&"rust_optimizer".to_string()));
        assert!(names.contains(&"cpp_analyzer".to_string()));
        
        // Test unloading plugin
        manager.unload_plugin("rust_optimizer").await.unwrap();
        assert_eq!(manager.get_plugins_count(), 1);
    }

    #[tokio::test]
    async fn test_rust_plugin() {
        let mut plugin = RustOptimizerPlugin::new();
        plugin.initialize(serde_json::json!({})).unwrap();
        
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
        
        let result = plugin.process_input(messages, &context).await.unwrap();
        assert!(result[0].content.contains("Rust Optimization"));
        assert!(result[0].content.contains("Vec::with_capacity"));
    }

    #[tokio::test]
    async fn test_cpp_plugin() {
        let mut plugin = CppAnalyzerPlugin::new();
        plugin.initialize(serde_json::json!({})).unwrap();
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "```cpp\nint* p = new int(42);\ndelete p;\n```".to_string(),
            }
        ];
        
        let context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            metadata: serde_json::json!({"language": "cpp"}),
        };
        
        let result = plugin.process_input(messages, &context).await.unwrap();
        assert!(result[0].content.contains("C++ Analysis"));
        assert!(result[0].content.contains("smart pointers"));
    }
}
