//! Virtual machine: executes compiled opcodes using a stack-based execution model.

pub mod vm;
pub mod builtins;

pub use vm::ZendVM;
