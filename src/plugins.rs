//! Plugin system implementation
//! 
//! This module provides the core plugin infrastructure including
//! plugin manager, registry, and built-in plugin implementations.

use crate::traits::*;
use async_trait::async_trait;
use dashmap::DashMap;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Plugin manager implementation
pub struct DefaultPluginManager {
    plugins: DashMap<String, Box<dyn Plugin>>,
}

impl DefaultPluginManager {
    pub fn new() -> Self {
        Self {
            plugins: DashMap::new(),
        }
    }
}

#[async_trait]
impl PluginManager for DefaultPluginManager {
    async fn load_plugin(&mut self, plugin_path: &str) -> Result<(), PluginError> {
        // This would load a dynamic library in a real implementation
        // For now, we'll simulate loading a built-in plugin
        let plugin: Box<dyn Plugin> = match plugin_path {
            "rust_analyzer" => Box::new(RustAnalyzerPlugin::new()),
            "cpp_processor" => Box::new(CppProcessorPlugin::new()),
            _ => return Err(PluginError::NotFound(plugin_path.to_string())),
        };
        
        let name = plugin.metadata().name.clone();
        self.plugins.insert(name, plugin);
        Ok(())
    }

    async fn unload_plugin(&mut self, plugin_name: &str) -> Result<(), PluginError> {
        self.plugins.remove(plugin_name);
        Ok(())
    }

    fn get_plugins_count(&self) -> usize {
        self.plugins.len()
    }

    fn get_plugin_names(&self) -> Vec<String> {
        self.plugins.iter().map(|entry| entry.key().clone()).collect()
    }
}

/// Default plugin registry
pub struct DefaultPluginRegistry {
    plugins: DashMap<String, Box<dyn Plugin>>,
}

impl DefaultPluginRegistry {
    pub fn new() -> Self {
        Self {
            plugins: DashMap::new(),
        }
    }
}

impl PluginRegistry for DefaultPluginRegistry {
    fn register_plugin(&mut self, plugin: Box<dyn Plugin>) -> Result<(), PluginError> {
        let name = plugin.metadata().name.clone();
        self.plugins.insert(name, plugin);
        Ok(())
    }

    fn get_plugin(&self, name: &str) -> Option<&dyn Plugin> {
        self.plugins.get(name).map(|p| p.as_ref())
    }

    fn get_plugins_by_type(&self, plugin_type: &PluginType) -> Vec<&dyn Plugin> {
        self.plugins
            .iter()
            .filter(|p| p.plugin_type() == *plugin_type)
            .map(|p| p.as_ref())
            .collect()
    }

    fn unregister_plugin(&mut self, name: &str) -> Result<(), PluginError> {
        self.plugins.remove(name);
        Ok(())
    }
}

/// Rust Analyzer Plugin - provides code analysis and suggestions
pub struct RustAnalyzerPlugin {
    metadata: PluginMetadata,
    initialized: bool,
}

impl RustAnalyzerPlugin {
    pub fn new() -> Self {
        Self {
            metadata: PluginMetadata {
                name: "rust_analyzer".to_string(),
                version: "1.0.0".to_string(),
                description: "Rust code analysis and suggestions plugin".to_string(),
                author: "Claude Proxy Team".to_string(),
                capabilities: vec![
                    "code_analysis".to_string(),
                    "completion".to_string(),
                    "refactoring".to_string(),
                ],
            },
            initialized: false,
        }
    }
}

impl Plugin for RustAnalyzerPlugin {
    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }

    fn initialize(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
        // Initialize rust analyzer connection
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
impl MessagePlugin for RustAnalyzerPlugin {
    async fn process_input(
        &self,
        messages: Vec<Message>,
        context: &PluginContext,
    ) -> Result<Vec<Message>, PluginError> {
        if !self.initialized {
            return Err(PluginError::Execution("Plugin not initialized".to_string()));
        }

        // Check if this is a Rust code analysis request
        let mut processed_messages = messages;
        
        for message in &mut processed_messages {
            if message.content.contains("rust") && message.content.contains("code") {
                // Add rust analyzer suggestions
                message.content.push_str("\n\n[Rust Analyzer Plugin]: I can help with Rust code analysis, completion, and refactoring suggestions.");
            }
        }

        Ok(processed_messages)
    }

    async fn process_output(
        &self,
        chunk: StreamChunk,
        context: &PluginContext,
    ) -> Result<StreamChunk, PluginError> {
        // Enhance output with Rust-specific information if relevant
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

/// C++ Processor Plugin - provides C++ code analysis and compilation
pub struct CppProcessorPlugin {
    metadata: PluginMetadata,
    initialized: bool,
}

impl CppProcessorPlugin {
    pub fn new() -> Self {
        Self {
            metadata: PluginMetadata {
                name: "cpp_processor".to_string(),
                version: "1.0.0".to_string(),
                description: "C++ code analysis and compilation plugin".to_string(),
                author: "Claude Proxy Team".to_string(),
                capabilities: vec![
                    "code_analysis".to_string(),
                    "compilation".to_string(),
                    "optimization".to_string(),
                ],
            },
            initialized: false,
        }
    }
}

impl Plugin for CppProcessorPlugin {
    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }

    fn initialize(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
        // Initialize C++ compiler connection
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
impl MessagePlugin for CppProcessorPlugin {
    async fn process_input(
        &self,
        messages: Vec<Message>,
        context: &PluginContext,
    ) -> Result<Vec<Message>, PluginError> {
        if !self.initialized {
            return Err(PluginError::Execution("Plugin not initialized".to_string()));
        }

        let mut processed_messages = messages;
        
        for message in &mut processed_messages {
            if message.content.contains("c++") || message.content.contains("cpp") {
                // Add C++ processor capabilities
                message.content.push_str("\n\n[C++ Processor Plugin]: I can help with C++ code analysis, compilation, and optimization suggestions.");
            }
        }

        Ok(processed_messages)
    }

    async fn process_output(
        &self,
        chunk: StreamChunk,
        context: &PluginContext,
    ) -> Result<StreamChunk, PluginError> {
        // Enhance output with C++ specific information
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

/// C++ FFI Plugin - interfaces with native C++ libraries
pub struct CppFfiPlugin {
    metadata: PluginMetadata,
    lib_handle: Option<libloading::Library>,
}

impl CppFfiPlugin {
    pub fn new() -> Self {
        Self {
            metadata: PluginMetadata {
                name: "cpp_ffi".to_string(),
                version: "1.0.0".to_string(),
                description: "C++ FFI plugin for native library integration".to_string(),
                author: "Claude Proxy Team".to_string(),
                capabilities: vec![
                    "native_integration".to_string(),
                    "high_performance".to_string(),
                    "legacy_support".to_string(),
                ],
            },
            lib_handle: None,
        }
    }

    /// Load a native C++ library
    pub fn load_library(&mut self, path: &str) -> Result<(), PluginError> {
        unsafe {
            let lib = libloading::Library::new(path)
                .map_err(|e| PluginError::Initialization(format!("Failed to load library: {}", e)))?;
            self.lib_handle = Some(lib);
        }
        Ok(())
    }

    /// Call a C++ function
    pub unsafe fn call_cpp_function(&self, func_name: &str, args: &[u8]) -> Result<Vec<u8>, PluginError> {
        let lib = self.lib_handle.as_ref()
            .ok_or_else(|| PluginError::Execution("Library not loaded".to_string()))?;

        // This is a simplified example - in reality you'd need proper function signatures
        let func: libloading::Symbol<unsafe extern "C" fn(*const u8, usize, *mut u8, usize) -> usize> = unsafe {
            lib.get(func_name.as_bytes())
                .map_err(|e| PluginError::Execution(format!("Function not found: {}", e)))?
        };

        let mut output = vec![0u8; 1024];
        let result = unsafe { func(args.as_ptr(), args.len(), output.as_mut_ptr(), output.len()) };
        output.truncate(result);
        
        Ok(output)
    }
}

impl Plugin for CppFfiPlugin {
    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }

    fn initialize(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
        if let Some(lib_path) = config.get("library_path").and_then(|v| v.as_str()) {
            self.load_library(lib_path)?;
        }
        Ok(())
    }

    fn cleanup(&mut self) -> Result<(), PluginError> {
        self.lib_handle = None;
        Ok(())
    }

    fn plugin_type(&self) -> PluginType {
        PluginType::Custom("ffi".to_string())
    }
}

#[async_trait]
impl MessagePlugin for CppFfiPlugin {
    async fn process_input(
        &self,
        messages: Vec<Message>,
        context: &PluginContext,
    ) -> Result<Vec<Message>, PluginError> {
        // Process messages through C++ library if available
        Ok(messages)
    }

    async fn process_output(
        &self,
        chunk: StreamChunk,
        context: &PluginContext,
    ) -> Result<StreamChunk, PluginError> {
        // Enhance output with C++ processing results
        Ok(chunk)
    }

    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }

    fn should_handle(&self, context: &PluginContext) -> bool {
        context.metadata.get("use_native")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }
}

/// Plugin configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    pub name: String,
    pub enabled: bool,
    pub config: serde_json::Value,
}

/// Plugin loader utility
pub struct PluginLoader {
    manager: Arc<RwLock<dyn PluginManager>>,
}

impl PluginLoader {
    pub fn new(manager: Arc<RwLock<dyn PluginManager>>) -> Self {
        Self { manager }
    }

    pub async fn load_from_config(&self, config: &[PluginConfig]) -> Result<(), PluginError> {
        for plugin_config in config {
            if plugin_config.enabled {
                let mut manager = self.manager.write().await;
                manager.load_plugin(&plugin_config.name).await?;
                
                if let Some(plugin) = manager.get_plugins().iter().find(|p| p.metadata().name == plugin_config.name) {
                    // Initialize plugin with config (this would need mutable access in real implementation)
                    let _plugin_name = plugin.metadata().name.clone();
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_plugin_manager() {
        let mut manager = DefaultPluginManager::new();
        
        // Test loading a plugin
        let result = manager.load_plugin("rust_analyzer").await;
        assert!(result.is_ok());
        
        // Test unloading a plugin
        let result = manager.unload_plugin("rust_analyzer").await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_rust_analyzer_plugin() {
        let mut plugin = RustAnalyzerPlugin::new();
        
        // Test initialization
        let result = plugin.initialize(serde_json::json!({}));
        assert!(result.is_ok());
        
        // Test message processing
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "Help me with rust code".to_string(),
            }
        ];
        
        let context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            metadata: serde_json::json!({"language": "rust"}),
        };
        
        let result = plugin.process_input(messages, &context).await;
        assert!(result.is_ok());
        
        let processed = result.unwrap();
        assert!(processed[0].content.contains("Rust Analyzer Plugin"));
    }

    #[tokio::test]
    async fn test_cpp_processor_plugin() {
        let mut plugin = CppProcessorPlugin::new();
        
        // Test initialization
        let result = plugin.initialize(serde_json::json!({}));
        assert!(result.is_ok());
        
        // Test message processing
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "Help me with c++ code".to_string(),
            }
        ];
        
        let context = PluginContext {
            request_id: "test".to_string(),
            client_id: "test".to_string(),
            metadata: serde_json::json!({"language": "cpp"}),
        };
        
        let result = plugin.process_input(messages, &context).await;
        assert!(result.is_ok());
        
        let processed = result.unwrap();
        assert!(processed[0].content.contains("C++ Processor Plugin"));
    }
}
