pub mod zend;
pub mod sapi;
pub mod ext;
pub mod error;

use crate::zend::lexer::Lexer;
use crate::zend::parser::Parser;
use crate::zend::compiler::Compiler;
use crate::zend::vm::ZendVM;

pub fn execute_script(source: &str) -> Result<(), Box<dyn std::error::Error>> {
    // 1. Lexical analysis
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize()?;

    // 2. Syntax analysis
    let mut parser = Parser::new(tokens);
    let ast = parser.parse()?;

    // 3. Compilation
    let mut compiler = Compiler::new();
    let compiled_script = compiler.compile(&ast)?;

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
