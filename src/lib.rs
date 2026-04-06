pub mod error;
pub mod ext;
pub mod sapi;
pub mod zend;

use crate::zend::compiler::CompiledScript;
use crate::zend::compiler::Compiler;
use crate::zend::lexer::Lexer;
use crate::zend::parser::Parser;
use crate::zend::vm::ZendVM;
use std::sync::Arc;

// Re-export web types for server usage
pub use crate::ext::Extension;
pub use crate::zend::vm::{WebContext, WebResponse};

/// Compile PHP source code to a CompiledScript (without executing)
pub fn compile_script(source: &str) -> Result<CompiledScript, Box<dyn std::error::Error>> {
    // 1. Lexical analysis
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize()?;

    // 2. Syntax analysis
    let mut parser = Parser::new(tokens);
    let ast = parser.parse()?;

    // 3. Compilation
    let mut compiler = Compiler::new();
    let compiled_script = compiler.compile(&ast)?;

    Ok(compiled_script)
}

pub fn execute_script(source: &str) -> Result<(), Box<dyn std::error::Error>> {
    let compiled_script = compile_script(source)?;

    // Debug: Print compiled script
    if std::env::var("RPHP_DEBUG").is_ok() {
        eprintln!("=== Compiled Script ===");
        eprintln!("Instructions:");
        for (i, inst) in compiled_script.instructions.iter().enumerate() {
            eprintln!("  [{:3}] {:?}", i, inst);
        }
        eprintln!("\nConstants:");
        for (i, constant) in compiled_script.constants.iter().enumerate() {
            eprintln!("  [{:3}] {:?}", i, constant);
        }
        eprintln!("\nFunctions: {}", compiled_script.functions.len());
        eprintln!("======================\n");
    }

    // 4. Execution
    let mut vm = ZendVM::new();
    vm.execute(compiled_script)?;

    Ok(())
}

/// Execute a PHP script with a known file path (for include path resolution)
pub fn execute_script_with_path(
    source: &str,
    file_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let compiled_script = compile_script(source)?;

    // Debug: Print compiled script
    if std::env::var("RPHP_DEBUG").is_ok() {
        eprintln!("=== Compiled Script ===");
        eprintln!("Instructions:");
        for (i, inst) in compiled_script.instructions.iter().enumerate() {
            eprintln!("  [{:3}] {:?}", i, inst);
        }
        eprintln!("\nConstants:");
        for (i, constant) in compiled_script.constants.iter().enumerate() {
            eprintln!("  [{:3}] {:?}", i, constant);
        }
        eprintln!("\nFunctions: {}", compiled_script.functions.len());
        eprintln!("======================\n");
    }

    // 4. Execution
    let mut vm = ZendVM::new();
    vm.set_script_path(file_path);
    vm.execute(compiled_script)?;

    Ok(())
}

/// Execute a PHP script in web mode with a WebContext, returning the response.
pub fn execute_web(
    source: &str,
    file_path: &str,
    ctx: WebContext,
) -> Result<WebResponse, Box<dyn std::error::Error>> {
    let compiled_script = compile_script(source)?;

    let mut vm = ZendVM::new();
    vm.set_script_path(file_path);
    vm.with_web_context(ctx);
    let response = vm.execute_web(compiled_script)?;

    Ok(response)
}

/// Execute a PHP script in web mode with extensions, returning the response.
pub fn execute_web_with_extensions(
    source: &str,
    file_path: &str,
    ctx: WebContext,
    extensions: Vec<Arc<dyn Extension>>,
) -> Result<WebResponse, Box<dyn std::error::Error>> {
    let compiled_script = compile_script(source)?;

    let mut vm = ZendVM::new();
    vm.set_script_path(file_path);
    vm.with_extensions(extensions);
    vm.with_web_context(ctx);
    let response = vm.execute_web(compiled_script)?;

    Ok(response)
}
