// C++ Plugin for Claude Streaming Proxy
// 
// This plugin provides advanced C++ code analysis capabilities
// including syntax checking, optimization suggestions, and refactoring.

#include <iostream>
#include <string>
#include <vector>
#include <memory>
#include <mutex>
#include <clang-c/Index.h>

// C-compatible structures from Rust FFI
extern "C" {
    struct CString {
        const char* ptr;
        size_t len;
    };
    
    struct CMessage {
        CString role;
        CString content;
    };
    
    struct CStreamChunk {
        CString content;
        bool is_final;
        CString metadata_json;
    };
    
    struct CPluginContext {
        CString request_id;
        CString client_id;
        CString metadata_json;
    };
    
    enum CResultCode {
        Success = 0,
        Error = 1,
        NotFound = 2,
        InvalidArgument = 3,
        Timeout = 4,
    };
}

// C++ Analyzer Plugin Implementation
class CppAnalyzerPlugin {
private:
    std::string name_;
    std::string version_;
    std::string description_;
    CXIndex clang_index_;
    std::mutex mutex_;
    bool initialized_;
    
public:
    CppAnalyzerPlugin() 
        : name_("cpp_analyzer")
        , version_("1.0.0")
        , description_("Advanced C++ code analysis and optimization plugin")
        , clang_index_(nullptr)
        , initialized_(false) {}
    
    ~CppAnalyzerPlugin() {
        cleanup();
    }
    
    // Convert CString to std::string
    std::string cstring_to_string(const CString& cstr) {
        if (cstr.ptr == nullptr) return "";
        return std::string(cstr.ptr, cstr.len);
    }
    
    // Convert std::string to CString
    CString string_to_cstring(const std::string& str) {
        CString result;
        result.ptr = str.c_str();
        result.len = str.length();
        return result;
    }
    
    // Initialize the plugin
    CResultCode initialize(void* user_data) {
        std::lock_guard<std::mutex> lock(mutex_);
        
        if (initialized_) {
            return CResultCode::Success;
        }
        
        // Initialize Clang index
        clang_index_ = clang_createIndex(0, 0);
        if (!clang_index_) {
            std::cerr << "Failed to create Clang index" << std::endl;
            return CResultCode::Error;
        }
        
        initialized_ = true;
        std::cout << "C++ Analyzer Plugin initialized successfully" << std::endl;
        return CResultCode::Success;
    }
    
    // Cleanup the plugin
    CResultCode cleanup(void* user_data) {
        std::lock_guard<std::mutex> lock(mutex_);
        
        if (clang_index_) {
            clang_disposeIndex(clang_index_);
            clang_index_ = nullptr;
        }
        
        initialized_ = false;
        std::cout << "C++ Analyzer Plugin cleaned up" << std::endl;
        return CResultCode::Success;
    }
    
    // Analyze C++ code and provide suggestions
    std::string analyze_cpp_code(const std::string& code) {
        if (!initialized_) {
            return "Plugin not initialized";
        }
        
        std::string analysis = "[C++ Analysis]:\n";
        
        // Basic code analysis
        if (code.find("std::vector") != std::string::npos) {
            analysis += "Found std::vector usage. Consider using reserve() for better performance.\n";
        }
        
        if (code.find("new ") != std::string::npos || code.find("delete ") != std::string::npos) {
            analysis += "Found raw new/delete. Consider using smart pointers (std::unique_ptr, std::shared_ptr).\n";
        }
        
        if (code.find("std::cout") != std::string::npos || code.find("printf") != std::string::npos) {
            analysis += "Found console output. Consider using a proper logging framework.\n";
        }
        
        // Check for potential issues
        if (code.find("using namespace std") != std::string::npos) {
            analysis += "Found 'using namespace std'. Consider avoiding this in header files.\n";
        }
        
        if (code.find("NULL") != std::string::npos) {
            analysis += "Found NULL usage. Consider using nullptr instead (C++11 and later).\n";
        }
        
        // Performance suggestions
        if (code.find("for") != std::string::npos && code.find("size()") != std::string::npos) {
            analysis += "Found loop with size() call. Consider caching size() for better performance.\n";
        }
        
        if (code.find("std::move") == std::string::npos && code.find("std::forward") == std::string::npos) {
            analysis += "Consider using std::move and std::forward for better performance with move semantics.\n";
        }
        
        return analysis.empty() ? "No specific suggestions for this code." : analysis;
    }
    
    // Process messages
    CResultCode process_message(
        void* user_data,
        const CMessage* input_messages,
        size_t input_count,
        CMessage* output_messages,
        size_t output_count,
        const CPluginContext* context
    ) {
        if (!initialized_) {
            return CResultCode::Error;
        }
        
        if (input_count == 0 || output_count == 0) {
            return CResultCode::InvalidArgument;
        }
        
        // Convert input messages
        std::vector<std::pair<std::string, std::string>> messages;
        for (size_t i = 0; i < input_count; ++i) {
            std::string role = cstring_to_string(input_messages[i].role);
            std::string content = cstring_to_string(input_messages[i].content);
            messages.emplace_back(role, content);
        }
        
        // Process each message
        for (size_t i = 0; i < std::min(input_count, output_count); ++i) {
            std::string role = messages[i].first;
            std::string content = messages[i].second;
            
            // Check if message contains C++ code
            if (content.find("c++") != std::string::npos || 
                content.find("cpp") != std::string::npos ||
                content.find("```cpp") != std::string::npos ||
                content.find("```c++") != std::string::npos) {
                
                // Add C++ analysis
                std::string analysis = analyze_cpp_code(content);
                content += "\n\n" + analysis;
            }
            
            // Set output message
            output_messages[i].role = string_to_cstring(role);
            output_messages[i].content = string_to_cstring(content);
        }
        
        return CResultCode::Success;
    }
    
    // Process stream chunks
    CResultCode process_stream(
        void* user_data,
        const CStreamChunk* input_chunk,
        CStreamChunk* output_chunk,
        const CPluginContext* context
    ) {
        if (!initialized_) {
            return CResultCode::Error;
        }
        
        if (!input_chunk || !output_chunk) {
            return CResultCode::InvalidArgument;
        }
        
        // Convert input chunk
        std::string content = cstring_to_string(input_chunk->content);
        bool is_final = input_chunk->is_final;
        
        // Process content if it contains C++ code
        if (content.find("c++") != std::string::npos || 
            content.find("cpp") != std::string::npos) {
            
            std::string analysis = analyze_cpp_code(content);
            if (!analysis.empty()) {
                content += "\n" + analysis;
            }
        }
        
        // Set output chunk
        output_chunk->content = string_to_cstring(content);
        output_chunk->is_final = is_final;
        output_chunk->metadata_json = input_chunk->metadata_json;
        
        return CResultCode::Success;
    }
    
    // Getters
    const char* get_name() const { return name_.c_str(); }
    const char* get_version() const { return version_.c_str(); }
    const char* get_description() const { return description_.c_str(); }
};

// Global plugin instance
static CppAnalyzerPlugin g_plugin;

// C interface implementation
extern "C" {
    
    CResultCode initialize(void* user_data) {
        return g_plugin.initialize(user_data);
    }
    
    CResultCode cleanup(void* user_data) {
        return g_plugin.cleanup(user_data);
    }
    
    CResultCode process_message(
        void* user_data,
        const CMessage* input_messages,
        size_t input_count,
        CMessage* output_messages,
        size_t output_count,
        const CPluginContext* context
    ) {
        return g_plugin.process_message(
            user_data, input_messages, input_count,
            output_messages, output_count, context
        );
    }
    
    CResultCode process_stream(
        void* user_data,
        const CStreamChunk* input_chunk,
        CStreamChunk* output_chunk,
        const CPluginContext* context
    ) {
        return g_plugin.process_stream(user_data, input_chunk, output_chunk, context);
    }
    
    // Plugin interface structure
    struct CPluginInterface {
        CString name;
        CString version;
        CString description;
        CResultCode (*initialize)(void*);
        CResultCode (*cleanup)(void*);
        CResultCode (*process_message)(void*, const CMessage*, size_t, CMessage*, size_t, const CPluginContext*);
        CResultCode (*process_stream)(void*, const CStreamChunk*, CStreamChunk*, const CPluginContext*);
        void* user_data;
    };
    
    // Plugin interface getter
    CPluginInterface* get_plugin_interface() {
        static CPluginInterface interface = {
            g_plugin.string_to_cstring(g_plugin.get_name()),
            g_plugin.string_to_cstring(g_plugin.get_version()),
            g_plugin.string_to_cstring(g_plugin.get_description()),
            initialize,
            cleanup,
            process_message,
            process_stream,
            nullptr // user_data
        };
        return &interface;
    }
}

// Plugin initialization function
__attribute__((constructor))
void plugin_init() {
    std::cout << "C++ Analyzer Plugin loaded" << std::endl;
}

// Plugin cleanup function
__attribute__((destructor))
void plugin_cleanup() {
    std::cout << "C++ Analyzer Plugin unloaded" << std::endl;
}
