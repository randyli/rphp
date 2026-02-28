use rphp::zend::lexer::Lexer;
use rphp::zend::parser::Parser;
use rphp::zend::compiler::Compiler;

fn main() {
    let source = r#"<?php
class Person {
    public $name;
    
    public function greet() {
        echo "Hello";
    }
}

$p = new Person();
$p->greet();
"#;

    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize().unwrap();
    
    let mut parser = Parser::new(tokens);
    let program = parser.parse().unwrap();
    
    let mut compiler = Compiler::new();
    let script = compiler.compile(&program).unwrap();

    println!("=== 主程序指令 ===");
    for (i, inst) in script.instructions.iter().enumerate() {
        println!("[{}] {:?}", i, inst);
    }

    println!("\n=== 常量池 ===");
    for (i, c) in script.constants.iter().enumerate() {
        println!("[{}] {:?}", i, c);
    }

    println!("\n=== 类定义 ===");
    for class in &script.classes {
        println!("Class: {}", class.name);
        for method in &class.methods {
            println!("  Method: {}", method.name);
            println!("    Instructions:");
            for (i, inst) in method.instructions.iter().enumerate() {
                println!("      [{}] {:?}", i, inst);
            }
        }
    }
}
