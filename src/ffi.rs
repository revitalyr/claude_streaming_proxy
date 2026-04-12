//! Foreign Function Interface (FFI) for C++ integration
//! 
//! This module provides C-compatible interfaces for C++ plugins
//! to interact with the Rust proxy system.

use crate::traits::*;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::ptr;
use std::sync::Arc;

/// C-compatible string structure
#[repr(C)]
pub struct CString {
    pub ptr: *const c_char,
    pub len: usize,
}

impl CString {
    pub fn from_str(s: &str) -> Self {
        Self {
            ptr: s.as_ptr() as *const c_char,
            len: s.len(),
        }
    }

    pub unsafe fn to_string(&self) -> String {
        if self.ptr.is_null() {
            return String::new();
        }
        let slice = std::slice::from_raw_parts(self.ptr as *const u8, self.len);
        String::from_utf8_lossy(slice).into_owned()
    }
}

/// C-compatible message structure
#[repr(C)]
#[derive(Clone)]
pub struct CMessage {
    pub role: CString,
    pub content: CString,
}

impl From<&Message> for CMessage {
    fn from(msg: &Message) -> Self {
        Self {
            role: CString::from_str(&msg.role),
            content: CString::from_str(&msg.content),
        }
    }
}

impl From<CMessage> for Message {
    fn from(c_msg: CMessage) -> Self {
        Self {
            role: unsafe { c_msg.role.to_string() },
            content: unsafe { c_msg.content.to_string() },
        }
    }
}

/// C-compatible stream chunk structure
#[repr(C)]
pub struct CStreamChunk {
    pub content: CString,
    pub is_final: bool,
    pub metadata_json: CString,
}

impl From<&StreamChunk> for CStreamChunk {
    fn from(chunk: &StreamChunk) -> Self {
        Self {
            content: CString::from_str(&chunk.content),
            is_final: chunk.is_final,
            metadata_json: CString::from_str(&serde_json::to_string(&chunk.metadata).unwrap_or_default()),
        }
    }
}

impl From<CStreamChunk> for StreamChunk {
    fn from(c_chunk: CStreamChunk) -> Self {
        let metadata_str = unsafe { c_chunk.metadata_json.to_string() };
        let metadata = serde_json::from_str(&metadata_str).unwrap_or_default();
        
        Self {
            content: unsafe { c_chunk.content.to_string() },
            is_final: c_chunk.is_final,
            metadata,
        }
    }
}

/// C-compatible plugin context
#[repr(C)]
pub struct CPluginContext {
    pub request_id: CString,
    pub client_id: CString,
    pub metadata_json: CString,
}

impl From<&PluginContext> for CPluginContext {
    fn from(ctx: &PluginContext) -> Self {
        Self {
            request_id: CString::from_str(&ctx.request_id),
            client_id: CString::from_str(&ctx.client_id),
            metadata_json: CString::from_str(&serde_json::to_string(&ctx.metadata).unwrap_or_default()),
        }
    }
}

impl From<CPluginContext> for PluginContext {
    fn from(c_ctx: CPluginContext) -> Self {
        let metadata_str = unsafe { c_ctx.metadata_json.to_string() };
        let metadata = serde_json::from_str(&metadata_str).unwrap_or_default();
        
        Self {
            request_id: unsafe { c_ctx.request_id.to_string() },
            client_id: unsafe { c_ctx.client_id.to_string() },
            metadata,
        }
    }
}

/// Result codes for C++ FFI
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub enum CResultCode {
    Success = 0,
    Error = 1,
    NotFound = 2,
    InvalidArgument = 3,
    Timeout = 4,
}

/// C-compatible result structure
#[repr(C)]
pub struct CResult<T> {
    pub code: CResultCode,
    pub data: *mut T,
    pub error_message: CString,
}

impl<T> CResult<T> {
    pub fn success(data: *mut T) -> Self {
        Self {
            code: CResultCode::Success,
            data,
            error_message: CString { ptr: ptr::null(), len: 0 },
        }
    }

    pub fn error(message: &str) -> Self {
        Self {
            code: CResultCode::Error,
            data: ptr::null_mut(),
            error_message: CString::from_str(message),
        }
    }
}

/// C++ plugin interface
#[repr(C)]
pub struct CPluginInterface {
    pub name: CString,
    pub version: CString,
    pub description: CString,
    pub initialize: extern "C" fn(*mut c_void) -> CResultCode,
    pub cleanup: extern "C" fn(*mut c_void) -> CResultCode,
    pub process_message: extern "C" fn(*mut c_void, *const CMessage, usize, *mut CMessage, usize, *const CPluginContext) -> CResultCode,
    pub process_stream: extern "C" fn(*mut c_void, *const CStreamChunk, *mut CStreamChunk, *const CPluginContext) -> CResultCode,
    pub user_data: *mut c_void,
}

/// Rust wrapper for C++ plugins
pub struct CppPluginWrapper {
    interface: *mut CPluginInterface,
    loaded: bool,
}

impl CppPluginWrapper {
    pub unsafe fn new(interface: *mut CPluginInterface) -> Self {
        Self {
            interface,
            loaded: false,
        }
    }

    pub unsafe fn initialize(&mut self) -> Result<(), PluginError> {
        if self.interface.is_null() {
            return Err(PluginError::Initialization("Null interface".to_string()));
        }

        let result = (*self.interface).initialize((*self.interface).user_data);
        match result {
            CResultCode::Success => {
                self.loaded = true;
                Ok(())
            }
            _ => Err(PluginError::Initialization("C++ plugin initialization failed".to_string())),
        }
    }

    pub unsafe fn cleanup(&mut self) -> Result<(), PluginError> {
        if !self.interface.is_null() && self.loaded {
            let result = ((*self.interface).cleanup)((*self.interface).user_data);
            self.loaded = false;
            match result {
                CResultCode::Success => Ok(()),
                _ => Err(PluginError::Execution("C++ plugin cleanup failed".to_string())),
            }
        } else {
            Ok(())
        }
    }

    pub unsafe fn process_messages(
        &self,
        messages: &[Message],
        context: &PluginContext,
    ) -> Result<Vec<Message>, PluginError> {
        if !self.loaded || self.interface.is_null() {
            return Err(PluginError::Execution("Plugin not loaded".to_string()));
        }

        let c_messages: Vec<CMessage> = messages.iter().map(CMessage::from).collect();
        let c_context = CPluginContext::from(context);

        let mut output_messages = vec![CMessage::from(&Message {
            role: "assistant".to_string(),
            content: String::new(),
        }); messages.len()];

        let result = ((*self.interface).process_message)(
            (*self.interface).user_data,
            c_messages.as_ptr(),
            c_messages.len(),
            output_messages.as_mut_ptr(),
            output_messages.len(),
            &c_context,
        );

        match result {
            CResultCode::Success => {
                let processed: Vec<Message> = output_messages.into_iter().map(Message::from).collect();
                Ok(processed)
            }
            _ => Err(PluginError::Execution("C++ plugin processing failed".to_string())),
        }
    }

    pub unsafe fn process_stream_chunk(
        &self,
        chunk: &StreamChunk,
        context: &PluginContext,
    ) -> Result<StreamChunk, PluginError> {
        if !self.loaded || self.interface.is_null() {
            return Err(PluginError::Execution("Plugin not loaded".to_string()));
        }

        let c_chunk = CStreamChunk::from(chunk);
        let c_context = CPluginContext::from(context);
        let mut output_chunk = CStreamChunk::from(chunk);

        let result = ((*self.interface).process_stream)(
            (*self.interface).user_data,
            &c_chunk,
            &mut output_chunk,
            &c_context,
        );

        match result {
            CResultCode::Success => Ok(StreamChunk::from(output_chunk)),
            _ => Err(PluginError::Execution("C++ plugin stream processing failed".to_string())),
        }
    }

    pub unsafe fn metadata(&self) -> PluginMetadata {
        if self.interface.is_null() {
            return PluginMetadata {
                name: "Unknown".to_string(),
                version: "0.0.0".to_string(),
                description: "Unknown plugin".to_string(),
                author: "Unknown".to_string(),
                capabilities: vec![],
            };
        }

        PluginMetadata {
            name: unsafe { (*self.interface).name.to_string() },
            version: unsafe { (*self.interface).version.to_string() },
            description: unsafe { (*self.interface).description.to_string() },
            author: "C++ Plugin".to_string(),
            capabilities: vec!["cpp_processing".to_string()],
        }
    }
}

impl Drop for CppPluginWrapper {
    fn drop(&mut self) {
        if self.loaded {
            let _ = unsafe { self.cleanup() };
        }
    }
}

unsafe impl Send for CppPluginWrapper {}
unsafe impl Sync for CppPluginWrapper {}

impl Plugin for CppPluginWrapper {
    fn metadata(&self) -> PluginMetadata {
        unsafe { self.metadata() }
    }

    fn initialize(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
        unsafe { self.initialize() }
    }

    fn cleanup(&mut self) -> Result<(), PluginError> {
        unsafe { self.cleanup() }
    }

    fn plugin_type(&self) -> PluginType {
        PluginType::Message
    }
}

#[async_trait]
impl MessagePlugin for CppPluginWrapper {
    async fn process_input(
        &self,
        messages: Vec<Message>,
        context: &PluginContext,
    ) -> Result<Vec<Message>, PluginError> {
        unsafe { self.process_messages(&messages, context) }
    }

    async fn process_output(
        &self,
        chunk: StreamChunk,
        context: &PluginContext,
    ) -> Result<StreamChunk, PluginError> {
        unsafe { self.process_stream_chunk(&chunk, context) }
    }

    fn metadata(&self) -> PluginMetadata {
        unsafe { self.metadata() }
    }

    fn should_handle(&self, context: &PluginContext) -> bool {
        context.metadata.get("use_cpp")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }
}

/// C++ plugin loader
pub struct CppPluginLoader {
    plugins: dashmap::DashMap<String, Arc<dyn MessagePlugin>>,
}

impl CppPluginLoader {
    pub fn new() -> Self {
        Self {
            plugins: dashmap::DashMap::new(),
        }
    }

    pub unsafe fn load_plugin(&mut self, path: &str) -> Result<(), PluginError> {
        // Load the dynamic library
        let lib = libloading::Library::new(path)
            .map_err(|e| PluginError::Initialization(format!("Failed to load library: {}", e)))?;

        // Get the plugin interface
        let get_plugin_interface: libloading::Symbol<extern "C" fn() -> *mut CPluginInterface> = unsafe {
            lib.get(b"get_plugin_interface")
                .map_err(|e| PluginError::Initialization(format!("Failed to get plugin interface: {}", e)))?
        };

        let interface = unsafe { get_plugin_interface() };
        if interface.is_null() {
            return Err(PluginError::Initialization("Plugin interface is null".to_string()));
        }

        // Create wrapper
        let wrapper = CppPluginWrapper::new(interface);
        let plugin: Arc<dyn MessagePlugin> = Arc::new(wrapper);

        // Store plugin
        let metadata = plugin.metadata();
        self.plugins.insert(metadata.name.clone(), plugin);

        Ok(())
    }

    pub fn get_plugin(&self, name: &str) -> Option<Arc<dyn MessagePlugin>> {
        self.plugins.get(name).map(|p| p.clone())
    }

    pub fn list_plugins(&self) -> Vec<String> {
        self.plugins.iter().map(|entry| entry.key().clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_c_string_conversion() {
        let original = "Hello, World!";
        let c_string = CString::from_str(original);
        let converted = unsafe { c_string.to_string() };
        assert_eq!(original, converted);
    }

    #[test]
    fn test_message_conversion() {
        let original = Message {
            role: "user".to_string(),
            content: "Hello".to_string(),
        };

        let c_message = CMessage::from(&original);
        let converted = Message::from(c_message);
        
        assert_eq!(original.role, converted.role);
        assert_eq!(original.content, converted.content);
    }

    #[test]
    fn test_stream_chunk_conversion() {
        let original = StreamChunk {
            content: "Response".to_string(),
            is_final: true,
            metadata: serde_json::json!({"key": "value"}),
        };

        let c_chunk = CStreamChunk::from(&original);
        let converted = StreamChunk::from(c_chunk);
        
        assert_eq!(original.content, converted.content);
        assert_eq!(original.is_final, converted.is_final);
    }
}
