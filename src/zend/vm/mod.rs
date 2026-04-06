//! Virtual machine: executes compiled opcodes using a stack-based execution model.

pub mod builtins;
pub mod vm;

pub use vm::ZendVM;

use std::collections::HashMap;

/// Context for a web request, injected into VM as superglobals.
#[derive(Debug, Clone, Default)]
pub struct WebContext {
    pub get: HashMap<String, String>,
    pub post: HashMap<String, String>,
    pub server: HashMap<String, String>,
    pub cookies: HashMap<String, String>,
}

/// Response produced by VM execution in web mode.
#[derive(Debug, Clone)]
pub struct WebResponse {
    pub body: Vec<u8>,
    pub status_code: u16,
    pub headers: Vec<(String, String)>,
}
