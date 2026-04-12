//! Rust Optimizer Plugin
//! 
//! This plugin provides advanced Rust code optimization suggestions,
//! performance analysis, and best practices recommendations.

use crate::traits::*;
use async_trait::async_trait;
use regex::Regex;
use std::collections::HashMap;

/// Rust code optimization plugin
pub struct RustOptimizerPlugin {
    metadata: PluginMetadata,
    initialized: bool,
    patterns: Vec<OptimizationPattern>,
}

/// Optimization pattern for Rust code
#[derive(Debug, Clone)]
struct OptimizationPattern {
    name: String,
    description: String,
    regex_pattern: String,
    suggestion: String,
    category: OptimizationCategory,
}

#[derive(Debug, Clone)]
enum OptimizationCategory {
    Performance,
    Memory,
    Safety,
    Style,
    Concurrency,
}

impl RustOptimizerPlugin {
    pub fn new() -> Self {
        let patterns = vec![
            OptimizationPattern {
                name: "Vec::with_capacity".to_string(),
                description: "Use Vec::with_capacity for better performance".to_string(),
                regex_pattern: r"Vec::new\(\).*\.push\(".to_string(),
                suggestion: "Consider using Vec::with_capacity() when you know the expected size to avoid reallocations.".to_string(),
                category: OptimizationCategory::Performance,
            },
            OptimizationPattern {
                name: "String capacity".to_string(),
                description: "Use String::with_capacity for better performance".to_string(),
                regex_pattern: r"String::new\(\).*\.push_str\(".to_string(),
                suggestion: "Consider using String::with_capacity() when you know the expected size.".to_string(),
                category: OptimizationCategory::Performance,
            },
            OptimizationPattern {
                name: "Clone in loop".to_string(),
                description: "Avoid cloning in loops".to_string(),
                regex_pattern: r"for.*\.clone\(\)".to_string(),
                suggestion: "Avoid cloning inside loops. Consider using references or borrowing instead.".to_string(),
                category: OptimizationCategory::Performance,
            },
            OptimizationPattern {
                name: "Raw pointers".to_string(),
                description: "Prefer safe Rust over raw pointers".to_string(),
                regex_pattern: r"\*const|\*mut".to_string(),
                suggestion: "Prefer safe Rust constructs over raw pointers. Use references, Box, Rc, or Arc instead.".to_string(),
                category: OptimizationCategory::Safety,
            },
            OptimizationPattern {
                name: "Unsafe block".to_string(),
                description: "Minimize unsafe code".to_string(),
                regex_pattern: r"unsafe\s*\{".to_string(),
                suggestion: "Minimize the use of unsafe blocks. Ensure all invariants are properly documented and checked.".to_string(),
                category: OptimizationCategory::Safety,
            },
            OptimizationPattern {
                name: "Mutex in async".to_string(),
                description: "Avoid blocking Mutex in async code".to_string(),
                regex_pattern: r"async.*Mutex<".to_string(),
                suggestion: "Avoid using Mutex in async code. Consider using tokio::sync::Mutex or async-friendly alternatives.".to_string(),
                category: OptimizationCategory::Concurrency,
            },
            OptimizationPattern {
                name: "unwrap()".to_string(),
                description: "Avoid unwrap() for better error handling".to_string(),
                regex_pattern: r"\.unwrap\(\)".to_string(),
                suggestion: "Avoid using unwrap() in production code. Use proper error handling with ? or expect().".to_string(),
                category: OptimizationCategory::Safety,
            },
            OptimizationPattern {
                name: "String allocation".to_string(),
                description: "Avoid unnecessary string allocations".to_string(),
                regex_pattern: r"format!\(.*\{\}.*\).*\.as_str\(\)".to_string(),
                suggestion: "Avoid creating temporary strings. Consider using string slices or cow::Cow when possible.".to_string(),
                category: OptimizationCategory::Performance,
            },
            OptimizationPattern {
                name: "HashMap capacity".to_string(),
                description: "Pre-size HashMap for better performance".to_string(),
                regex_pattern: r"HashMap::new\(\).*\.insert\(".to_string(),
                suggestion: "Consider using HashMap::with_capacity() when you know the expected number of entries.".to_string(),
                category: OptimizationCategory::Performance,
            },
            OptimizationPattern {
                name: "Iterator collect".to_string(),
                description: "Chain iterators instead of collecting".to_string(),
                regex_pattern: r"\.collect\(\).*\.iter\(\)".to_string(),
                suggestion: "Chain iterators together instead of collecting and then iterating to avoid intermediate allocations.".to_string(),
                category: OptimizationCategory::Performance,
            },
        ];

        Self {
            metadata: PluginMetadata {
                name: "rust_optimizer".to_string(),
                version: "1.0.0".to_string(),
                description: "Advanced Rust code optimization and performance analysis plugin".to_string(),
                author: "Claude Proxy Team".to_string(),
                capabilities: vec![
                    "code_analysis".to_string(),
                    "performance_optimization".to_string(),
                    "best_practices".to_string(),
                    "memory_optimization".to_string(),
                ],
            },
            initialized: false,
            patterns,
        }
    }

    /// Analyze Rust code and provide optimization suggestions
    fn analyze_rust_code(&self, code: &str) -> Vec<OptimizationSuggestion> {
        let mut suggestions = Vec::new();

        for pattern in &self.patterns {
            if let Ok(regex) = Regex::new(&pattern.regex_pattern) {
                if regex.is_match(code) {
                    suggestions.push(OptimizationSuggestion {
                        pattern_name: pattern.name.clone(),
                        description: pattern.description.clone(),
                        suggestion: pattern.suggestion.clone(),
                        category: pattern.category.clone(),
                        severity: self.calculate_severity(&pattern.category),
                    });
                }
            }
        }

        suggestions
    }

    /// Calculate severity based on category
    fn calculate_severity(&self, category: &OptimizationCategory) -> Severity {
        match category {
            OptimizationCategory::Safety => Severity::High,
            OptimizationCategory::Performance => Severity::Medium,
            OptimizationCategory::Memory => Severity::Medium,
            OptimizationCategory::Concurrency => Severity::High,
            OptimizationCategory::Style => Severity::Low,
        }
    }

    /// Generate performance report
    fn generate_performance_report(&self, code: &str) -> String {
        let suggestions = self.analyze_rust_code(code);
        
        if suggestions.is_empty() {
            return "No optimization opportunities found. Code looks good!".to_string();
        }

        let mut report = String::from("[Rust Optimization Report]:\n\n");
        
        // Group suggestions by category
        let mut categorized: HashMap<OptimizationCategory, Vec<_>> = HashMap::new();
        for suggestion in &suggestions {
            categorized.entry(suggestion.category.clone()).or_default().push(suggestion);
        }

        for (category, cat_suggestions) in categorized {
            report.push_str(&format!("{}:\n", self.format_category(&category)));
            for suggestion in cat_suggestions {
                report.push_str(&format!(
                    "  - {}: {}\n    {}\n\n",
                    suggestion.pattern_name,
                    suggestion.description,
                    suggestion.suggestion
                ));
            }
        }

        // Add summary
        report.push_str(&format!("Summary: Found {} optimization opportunities\n", suggestions.len()));
        
        let high_count = suggestions.iter().filter(|s| s.severity == Severity::High).count();
        let medium_count = suggestions.iter().filter(|s| s.severity == Severity::Medium).count();
        let low_count = suggestions.iter().filter(|s| s.severity == Severity::Low).count();
        
        report.push_str(&format!("  High priority: {}\n  Medium priority: {}\n  Low priority: {}\n", 
            high_count, medium_count, low_count));

        report
    }

    fn format_category(&self, category: &OptimizationCategory) -> String {
        match category {
            OptimizationCategory::Performance => "Performance".to_string(),
            OptimizationCategory::Memory => "Memory".to_string(),
            OptimizationCategory::Safety => "Safety".to_string(),
            OptimizationCategory::Style => "Style".to_string(),
            OptimizationCategory::Concurrency => "Concurrency".to_string(),
        }
    }
}

impl Plugin for RustOptimizerPlugin {
    fn metadata(&self) -> PluginMetadata {
        self.metadata.clone()
    }

    fn initialize(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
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

        let mut processed_messages = messages;
        
        for message in &mut processed_messages {
            // Check if message contains Rust code
            if message.content.contains("rust") || 
               message.content.contains("```rust") ||
               message.content.contains("fn ") ||
               message.content.contains("let mut") ||
               message.content.contains("impl ") {
                
                // Add optimization analysis
                let analysis = self.generate_performance_report(&message.content);
                message.content.push_str(&format!("\n\n{}", analysis));
            }
        }

        Ok(processed_messages)
    }

    async fn process_output(
        &self,
        chunk: StreamChunk,
        context: &PluginContext,
    ) -> Result<StreamChunk, PluginError> {
        // Process streaming output for Rust-specific optimizations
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

/// Optimization suggestion
#[derive(Debug, Clone)]
struct OptimizationSuggestion {
    pattern_name: String,
    description: String,
    suggestion: String,
    category: OptimizationCategory,
    severity: Severity,
}

/// Severity levels
#[derive(Debug, Clone, PartialEq)]
enum Severity {
    Low,
    Medium,
    High,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_rust_optimizer_plugin() {
        let mut plugin = RustOptimizerPlugin::new();
        
        // Test initialization
        let result = plugin.initialize(serde_json::json!({}));
        assert!(result.is_ok());
        
        // Test message processing with Rust code
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: "```rust\nlet mut v = Vec::new();\nv.push(1);\nv.push(2);\n```".to_string(),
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
        assert!(processed[0].content.contains("Rust Optimization Report"));
        assert!(processed[0].content.contains("Vec::with_capacity"));
    }

    #[test]
    fn test_code_analysis() {
        let plugin = RustOptimizerPlugin::new();
        
        let code = r#"
        let mut v = Vec::new();
        for i in 0..100 {
            v.push(i.clone());
        }
        "#;
        
        let suggestions = plugin.analyze_rust_code(code);
        assert!(!suggestions.is_empty());
        
        // Should detect Vec::new followed by push
        assert!(suggestions.iter().any(|s| s.pattern_name == "Vec::with_capacity"));
        
        // Should detect clone in loop
        assert!(suggestions.iter().any(|s| s.pattern_name == "Clone in loop"));
    }

    #[test]
    fn test_performance_report() {
        let plugin = RustOptimizerPlugin::new();
        
        let code = r#"
        let mut v = Vec::new();
        v.push(1);
        let result = unsafe { *v.as_ptr() };
        "#;
        
        let report = plugin.generate_performance_report(code);
        assert!(report.contains("Rust Optimization Report"));
        assert!(report.contains("Vec::with_capacity"));
    }
}
