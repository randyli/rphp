# Include/Require & Namespaces Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add `include`/`require`/`include_once`/`require_once` file loading and PHP namespace support with `use` imports.

**Architecture:** Runtime file inclusion — the VM encounters an `IncludeOrEval` opcode, reads the file, runs it through the full pipeline (Lexer → Parser → Compiler), merges classes/functions into global tables, and executes top-level code in a shared-scope frame. Namespaces are resolved at compile time — the compiler qualifies names with the current namespace and resolves `use` imports, so the VM only sees fully-qualified names.

**Tech Stack:** Rust, RPHP interpreter pipeline (Lexer → Parser → Compiler → VM)

---

## Part 1: Include/Require

### Task 1: Add include/require tokens and backslash token to lexer

**Files:**
- Modify: `src/zend/lexer/token.rs:42-43` (add new token variants)
- Modify: `src/zend/lexer/mod.rs:237` (add backslash char handler)
- Modify: `src/zend/lexer/mod.rs:400-402` (add keyword mappings)

**Step 1: Add token variants**

In `src/zend/lexer/token.rs`, add after the `Trait` line (line 43):

```rust
    Include,      // include
    IncludeOnce,  // include_once
    Require,      // require
    RequireOnce,  // require_once
    Namespace,    // namespace keyword
    As,           // as keyword (already exists for foreach, reuse)
    Backslash,    // \ namespace separator
```

Note: `As` already exists (line 16). We only need to add `Include`, `IncludeOnce`, `Require`, `RequireOnce`, `Namespace`, and `Backslash`.

**Step 2: Add backslash character handler in lexer**

In `src/zend/lexer/mod.rs`, add a new match arm before the `_ =>` fallthrough (before line 237):

```rust
            '\\' => {
                self.advance();
                TokenType::Backslash
            }
```

**Step 3: Add keyword mappings**

In `src/zend/lexer/mod.rs` `scan_identifier_or_keyword()`, add after `"trait" => TokenType::Trait,` (line 402):

```rust
            "include" => TokenType::Include,
            "include_once" => TokenType::IncludeOnce,
            "require" => TokenType::Require,
            "require_once" => TokenType::RequireOnce,
            "namespace" => TokenType::Namespace,
```

**Step 4: Verify it compiles**

Run: `cargo check`
Expected: Warnings about unused variants, but no errors.

**Step 5: Commit**

```bash
git add src/zend/lexer/
git commit -m "feat(lexer): add include/require, namespace, and backslash tokens"
```

---

### Task 2: Add AST nodes for include/require and namespace/use

**Files:**
- Modify: `src/zend/ast/mod.rs:9-68` (add new StatementKind variants)
- Modify: `src/zend/ast/mod.rs:155-174` (add new ExprKind variant)

**Step 1: Add Include expression to ExprKind**

In `src/zend/ast/mod.rs`, add a new variant after `ArrowFunction` (after line 228):

```rust
    /// Include/require expression: include "file.php"
    Include {
        path: Box<Expr>,
        include_type: IncludeType,
    },
```

**Step 2: Add IncludeType enum**

In `src/zend/ast/mod.rs`, add after the `UnaryOp` enum (after line 285):

```rust
/// Include type
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IncludeType {
    Include,
    IncludeOnce,
    Require,
    RequireOnce,
}
```

**Step 3: Add Namespace and UseImport statement variants**

In `src/zend/ast/mod.rs`, add new variants in `StatementKind` enum after `Trait` (after line 67):

```rust
    /// Namespace declaration: namespace App\Models;
    NamespaceDecl {
        name: String,  // e.g. "App\\Models"
    },
    /// Use import: use App\Models\User; or use App\Models\User as UserModel;
    UseImport {
        fqn: String,            // Fully qualified name: "App\\Models\\User"
        alias: Option<String>,  // Optional alias: "UserModel"
    },
```

**Step 4: Update collect_variables_from_statement for new variants**

In `src/zend/compiler/mod.rs`, in the `collect_variables_from_statement` function, add match arms:

```rust
        StatementKind::NamespaceDecl { .. } | StatementKind::UseImport { .. } => {
            // No variables to collect
        }
```

**Step 5: Add Include to collect_variables in expressions**

In `src/zend/compiler/mod.rs`, in the `collect_variables` function, add a match arm:

```rust
        ExprKind::Include { path, .. } => {
            collect_variables(path, vars);
        }
```

**Step 6: Verify it compiles**

Run: `cargo check`
Expected: Warnings about non-exhaustive patterns (compiler and VM don't handle new variants yet), but no errors. If there are errors about non-exhaustive matches, add placeholder `todo!()` arms temporarily.

**Step 7: Commit**

```bash
git add src/zend/ast/ src/zend/compiler/mod.rs
git commit -m "feat(ast): add Include expression, NamespaceDecl, and UseImport AST nodes"
```

---

### Task 3: Add IncludeOrEval opcode and update CompiledScript

**Files:**
- Modify: `src/zend/compiler/opcode.rs:82-86` (add opcode)

**Step 1: Add IncludeOrEval opcode**

In `src/zend/compiler/opcode.rs`, add after `LeaveFinally` (line 85):

```rust
    // File inclusion
    IncludeOrEval,  // Include/require file at runtime
```

**Step 2: Verify it compiles**

Run: `cargo check`
Expected: No errors (new opcode variant just needs a handler in VM later).

**Step 3: Commit**

```bash
git add src/zend/compiler/opcode.rs
git commit -m "feat(opcode): add IncludeOrEval opcode"
```

---

### Task 4: Implement parser for include/require expressions

**Files:**
- Modify: `src/zend/parser/mod.rs` (add include/require parsing in expression parser)

**Step 1: Add include/require as expression starters**

Include/require in PHP are expressions (they return a value). They should be parsed in the expression parser. In `parse_statement`, add new match arms before the `_ =>` fallthrough (before line 67):

```rust
            TokenType::Include | TokenType::IncludeOnce |
            TokenType::Require | TokenType::RequireOnce => self.parse_expression_statement(),
```

This routes include/require to the expression parser. Now we need the expression parser to handle them.

**Step 2: Handle include/require in parse_primary**

Find the `parse_primary` method in the parser. At the start of its match, add:

```rust
            TokenType::Include | TokenType::IncludeOnce |
            TokenType::Require | TokenType::RequireOnce => {
                let line = self.current_token().line as u32;
                let column = self.current_token().column as u32;
                let include_type = match &self.current_token().token_type {
                    TokenType::Include => IncludeType::Include,
                    TokenType::IncludeOnce => IncludeType::IncludeOnce,
                    TokenType::Require => IncludeType::Require,
                    TokenType::RequireOnce => IncludeType::RequireOnce,
                    _ => unreachable!(),
                };
                self.advance(); // consume include/require keyword
                let path_expr = self.parse_expression()?;
                Ok(Expr {
                    kind: ExprKind::Include {
                        path: Box::new(path_expr),
                        include_type,
                    },
                    line,
                    column,
                })
            }
```

**Step 3: Add use statement for IncludeType**

Make sure `IncludeType` is imported from the AST module where needed.

**Step 4: Verify it compiles**

Run: `cargo check`

**Step 5: Commit**

```bash
git add src/zend/parser/
git commit -m "feat(parser): implement include/require expression parsing"
```

---

### Task 5: Implement compiler support for include/require

**Files:**
- Modify: `src/zend/compiler/mod.rs` (add include expression compilation)

**Step 1: Add IncludeOrEval compilation in compile_expr**

In `src/zend/compiler/mod.rs`, in `compile_expr()`, add a new match arm for `ExprKind::Include`:

```rust
            ExprKind::Include { path, include_type } => {
                // Compile the path expression (pushes filename onto stack)
                let path_tmp = self.compile_expr(path)?;

                // Encode include type as a constant
                let type_val = match include_type {
                    IncludeType::Include => 0i64,
                    IncludeType::IncludeOnce => 1i64,
                    IncludeType::Require => 2i64,
                    IncludeType::RequireOnce => 3i64,
                };
                let type_idx = self.add_constant(Zval::new_long(type_val));

                let result_tmp = self.alloc_temp();
                self.emit(
                    Instruction::new(Opcode::IncludeOrEval)
                        .with_operand1(Operand::Tmp(path_tmp))
                        .with_operand2(Operand::Const(type_idx))
                        .with_result(result_tmp),
                );

                Ok(result_tmp)
            }
```

**Step 2: Add placeholder match arms for namespace/use in compile_statement**

In `compile_statement()`, add:

```rust
            StatementKind::NamespaceDecl { .. } => {
                // Will be implemented in namespace task
                Ok(())
            }
            StatementKind::UseImport { .. } => {
                // Will be implemented in namespace task
                Ok(())
            }
```

**Step 3: Verify it compiles**

Run: `cargo check`

**Step 4: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat(compiler): compile include/require to IncludeOrEval opcode"
```

---

### Task 6: Refactor execute_script to support reuse by VM

**Files:**
- Modify: `src/lib.rs` (add compile_script function, make pipeline reusable)

**Step 1: Extract compilation to a separate function**

Modify `src/lib.rs` to expose the compilation pipeline separately so the VM can call it for included files:

```rust
pub mod zend;
pub mod sapi;
pub mod ext;
pub mod error;

use crate::zend::lexer::Lexer;
use crate::zend::parser::Parser;
use crate::zend::compiler::Compiler;
use crate::zend::compiler::CompiledScript;
use crate::zend::vm::ZendVM;

/// Compile PHP source code to a CompiledScript (without executing)
pub fn compile_script(source: &str) -> Result<CompiledScript, Box<dyn std::error::Error>> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize()?;
    let mut parser = Parser::new(tokens);
    let ast = parser.parse()?;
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

    let mut vm = ZendVM::new();
    vm.execute(compiled_script)?;

    Ok(())
}
```

**Step 2: Update main.rs to pass file path to VM**

Modify `src/main.rs` to pass the script path so include can resolve relative paths:

```rust
use rphp::{execute_script_with_path};
use std::env;
use std::fs;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("Usage: rphp <script.php>");
        std::process::exit(1);
    }

    let filename = &args[1];

    let source = fs::read_to_string(filename).unwrap_or_else(|e| {
        eprintln!("Error reading file {}: {}", filename, e);
        std::process::exit(1);
    });

    match execute_script_with_path(&source, filename) {
        Ok(_) => {}
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}
```

**Step 3: Add execute_script_with_path to lib.rs**

```rust
/// Execute a PHP script with a known file path (for include path resolution)
pub fn execute_script_with_path(source: &str, file_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let compiled_script = compile_script(source)?;

    if std::env::var("RPHP_DEBUG").is_ok() {
        // ... same debug output ...
    }

    let mut vm = ZendVM::new();
    vm.set_script_path(file_path);
    vm.execute(compiled_script)?;

    Ok(())
}
```

Keep the original `execute_script` function working for backward compatibility (tests use it).

**Step 4: Add script_path to VM**

In `src/zend/vm/vm.rs`, add to the `ZendVM` struct:

```rust
    // File path of the currently executing script (for include resolution)
    script_path: Option<String>,

    // Already-included files (for include_once/require_once)
    included_files: std::collections::HashSet<String>,
```

Add a method:

```rust
    pub fn set_script_path(&mut self, path: &str) {
        self.script_path = Some(path.to_string());
    }
```

Initialize both fields in `ZendVM::new()`:

```rust
    script_path: None,
    included_files: std::collections::HashSet::new(),
```

**Step 5: Verify it compiles, run all tests**

Run: `cargo check && ./run_tests.sh`
Expected: 64/64 tests pass (no behavioral change yet).

**Step 6: Commit**

```bash
git add src/lib.rs src/main.rs src/zend/vm/vm.rs
git commit -m "refactor: extract compile_script, add script path tracking to VM"
```

---

### Task 7: Implement VM handler for IncludeOrEval opcode

**Files:**
- Modify: `src/zend/vm/vm.rs` (add opcode handler)

**Step 1: Add the IncludeOrEval handler in execute_instruction**

In `src/zend/vm/vm.rs`, in `execute_instruction()`, add a new match arm before the closing `}` of the match (before line 939):

```rust
            Opcode::IncludeOrEval => {
                if let (Some(Operand::Tmp(path_idx)), Some(Operand::Const(type_idx))) =
                    (&inst.operand1, &inst.operand2)
                {
                    let path_zval = self.get_temp(*path_idx, inst.lineno)?;
                    let file_path_raw = path_zval.to_string();

                    let type_val = self.current_frame.constants[*type_idx].to_long();
                    let is_require = type_val == 2 || type_val == 3;
                    let is_once = type_val == 1 || type_val == 3;

                    // Resolve file path relative to current script
                    let resolved_path = self.resolve_include_path(&file_path_raw);

                    // For _once variants, check if already included
                    if is_once {
                        if self.included_files.contains(&resolved_path) {
                            // Already included, return true
                            if let Some(result_idx) = inst.result {
                                self.set_temp(result_idx, Zval::new_bool(true));
                            }
                            return Ok(());
                        }
                    }

                    // Read the file
                    let source = match std::fs::read_to_string(&resolved_path) {
                        Ok(source) => source,
                        Err(_) => {
                            if is_require {
                                return Err(RuntimeError::new(
                                    format!("require(): Failed opening required '{}' (resolved to '{}')",
                                        file_path_raw, resolved_path),
                                    inst.lineno,
                                ));
                            } else {
                                // include returns false on failure
                                if let Some(result_idx) = inst.result {
                                    self.set_temp(result_idx, Zval::new_bool(false));
                                }
                                return Ok(());
                            }
                        }
                    };

                    // Track included file
                    self.included_files.insert(resolved_path.clone());

                    // Compile the included file
                    let compiled = match crate::compile_script(&source) {
                        Ok(script) => script,
                        Err(e) => {
                            return Err(RuntimeError::new(
                                format!("Error compiling '{}': {}", file_path_raw, e),
                                inst.lineno,
                            ));
                        }
                    };

                    // Register included file's functions and classes into VM's global tables
                    for func in compiled.functions {
                        self.functions.insert(func.name.clone(), func);
                    }
                    for class in compiled.classes {
                        self.classes.insert(class.name.clone(), class);
                    }
                    for closure_data in &compiled.closures {
                        self.closures.push(closure_data.clone());
                    }

                    // Execute the included file's top-level instructions
                    // Included code shares the caller's variable scope
                    let old_script_path = self.script_path.clone();
                    self.script_path = Some(resolved_path);

                    let mut include_frame = ExecutionFrame::new();
                    include_frame.instructions = compiled.instructions;
                    include_frame.constants = compiled.constants;
                    include_frame.exception_table = compiled.exception_table;
                    // Share caller's symbol table
                    include_frame.symbol_table = self.current_frame.symbol_table.clone();

                    let old_frame = std::mem::replace(&mut self.current_frame, include_frame);
                    self.call_stack.push(old_frame);

                    self.run()?;

                    // Get return value from included file
                    let return_value = self.current_frame.return_value.clone()
                        .unwrap_or_else(|| Zval::new_bool(true));

                    // Merge any variable changes back to caller
                    let included_symbols = self.current_frame.symbol_table.clone();

                    // Restore caller frame
                    if let Some(caller_frame) = self.call_stack.pop() {
                        self.current_frame = caller_frame;
                    }

                    // Merge included file's variable changes back into caller scope
                    for (k, v) in included_symbols {
                        if !k.starts_with("__foreach_idx_") {
                            self.current_frame.symbol_table.insert(k, v);
                        }
                    }

                    // Restore script path
                    self.script_path = old_script_path;

                    // Check for pending exception from included file
                    if self.current_exception.is_some() {
                        let handled = self.handle_exception()?;
                        if !handled {
                            self.current_frame.pc = self.current_frame.instructions.len();
                        }
                        return Ok(());
                    }

                    if let Some(result_idx) = inst.result {
                        self.set_temp(result_idx, return_value);
                    }
                }
            }
```

**Step 2: Add resolve_include_path helper**

Add this method to the `ZendVM` impl block:

```rust
    fn resolve_include_path(&self, path: &str) -> String {
        use std::path::{Path, PathBuf};

        let path_obj = Path::new(path);

        // If absolute path, use as-is
        if path_obj.is_absolute() {
            return path.to_string();
        }

        // Resolve relative to current script's directory
        if let Some(ref script_path) = self.script_path {
            let script_dir = Path::new(script_path)
                .parent()
                .unwrap_or_else(|| Path::new("."));
            let resolved = script_dir.join(path);
            // Canonicalize if possible, otherwise use joined path
            resolved.canonicalize()
                .unwrap_or(resolved)
                .to_string_lossy()
                .to_string()
        } else {
            // No script path, resolve relative to CWD
            let resolved = PathBuf::from(path);
            resolved.canonicalize()
                .unwrap_or(resolved)
                .to_string_lossy()
                .to_string()
        }
    }
```

**Step 3: Verify it compiles**

Run: `cargo check`

**Step 4: Commit**

```bash
git add src/zend/vm/vm.rs
git commit -m "feat(vm): implement IncludeOrEval opcode handler with file loading"
```

---

### Task 8: Create include/require tests

**Files:**
- Create: `tests/fixtures/65_include_basic.php`
- Create: `tests/fixtures/65_include_helper.php`
- Create: `tests/fixtures/66_require_once.php`
- Create: `tests/fixtures/66_require_helper.php`
- Modify: `tests/test_config.txt`

**Step 1: Create helper file for basic include test**

Create `tests/fixtures/65_include_helper.php`:
```php
<?php
function greet($name) {
    return "Hello " . $name;
}

class Greeter {
    public function greet($name) {
        return "Hi " . $name;
    }
}
```

**Step 2: Create basic include test**

Create `tests/fixtures/65_include_basic.php`:
```php
<?php
include "65_include_helper.php";

echo greet("World");

$g = new Greeter();
echo $g->greet("PHP");
```

Expected output: `Hello WorldHi PHP`

**Step 3: Create helper file for require_once test**

Create `tests/fixtures/66_require_helper.php`:
```php
<?php
$counter = 0;

function getCounter() {
    return 42;
}
```

**Step 4: Create require_once test**

Create `tests/fixtures/66_require_once.php`:
```php
<?php
require_once "66_require_helper.php";
require_once "66_require_helper.php";
echo getCounter();
```

Expected output: `42`

(The second require_once is a no-op because the file was already loaded.)

**Step 5: Update test config**

Add to `tests/test_config.txt`:
```
# =============================================================================
# Include/Require (Tests 65-66)
# =============================================================================
# File inclusion and once-tracking

65_include_basic.php:Hello WorldHi PHP
66_require_once.php:42
```

**Step 6: Run tests**

Run: `cargo run tests/fixtures/65_include_basic.php`
Expected output: `Hello WorldHi PHP`

Run: `cargo run tests/fixtures/66_require_once.php`
Expected output: `42`

Run: `./run_tests.sh`
Expected: 66/66 tests pass

**Step 7: Commit**

```bash
git add tests/
git commit -m "test: add include/require and require_once tests (65-66)"
```

---

## Part 2: Namespaces

### Task 9: Implement parser for namespace declarations

**Files:**
- Modify: `src/zend/parser/mod.rs` (add namespace statement parsing)

**Step 1: Add namespace to parse_statement dispatch**

In `parse_statement()`, add before the `_ =>` fallthrough:

```rust
            TokenType::Namespace => self.parse_namespace_declaration(),
```

**Step 2: Implement parse_namespace_declaration**

Add this method to the Parser impl:

```rust
    fn parse_namespace_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'namespace'

        // Parse qualified name: Foo\Bar\Baz
        let name = self.parse_qualified_name()?;

        self.consume(&TokenType::Semicolon, "Expected ';' after namespace declaration")?;

        Ok(Statement {
            kind: StatementKind::NamespaceDecl { name },
            line,
            column,
        })
    }
```

**Step 3: Implement parse_qualified_name helper**

This parses `Foo\Bar\Baz` into the string `"Foo\\Bar\\Baz"`:

```rust
    fn parse_qualified_name(&mut self) -> Result<String, ParseError> {
        let mut name = String::new();

        // Optional leading backslash for absolute names
        if self.check(&TokenType::Backslash) {
            name.push('\\');
            self.advance();
        }

        // First identifier
        if let TokenType::Identifier(ident) = &self.current_token().token_type.clone() {
            name.push_str(ident);
            self.advance();
        } else {
            return Err(self.error("Expected namespace name"));
        }

        // Subsequent \Identifier segments
        while self.check(&TokenType::Backslash) {
            self.advance(); // consume '\'
            name.push('\\');
            if let TokenType::Identifier(ident) = &self.current_token().token_type.clone() {
                name.push_str(ident);
                self.advance();
            } else {
                return Err(self.error("Expected identifier after '\\'"));
            }
        }

        Ok(name)
    }
```

**Step 4: Verify it compiles**

Run: `cargo check`

**Step 5: Commit**

```bash
git add src/zend/parser/
git commit -m "feat(parser): implement namespace declaration parsing"
```

---

### Task 10: Implement parser for use import statements

**Files:**
- Modify: `src/zend/parser/mod.rs`

**Step 1: Add use import parsing at top-level**

The `Use` token is already used for traits (inside class body) and closures (in function expressions). At the top-level scope, `use` means namespace import. In `parse_statement()`, we need to handle this context.

Add a case for `Use` in `parse_statement` (it currently falls through to `parse_expression_statement` which fails):

```rust
            TokenType::Use => {
                // Distinguish context: top-level use = namespace import
                // Inside class body: trait import (handled in parse_class_declaration)
                // Inside closure: variable capture (handled in parse_primary)
                self.parse_use_import_statement()
            }
```

**Step 2: Implement parse_use_import_statement**

```rust
    fn parse_use_import_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'use'

        // Parse the fully qualified name
        let fqn = self.parse_qualified_name()?;

        // Check for 'as Alias'
        let alias = if self.check(&TokenType::As) {
            self.advance(); // consume 'as'
            if let TokenType::Identifier(alias_name) = &self.current_token().token_type.clone() {
                let a = alias_name.clone();
                self.advance();
                Some(a)
            } else {
                return Err(self.error("Expected alias name after 'as'"));
            }
        } else {
            None
        };

        self.consume(&TokenType::Semicolon, "Expected ';' after use statement")?;

        Ok(Statement {
            kind: StatementKind::UseImport { fqn, alias },
            line,
            column,
        })
    }
```

**Step 3: Verify it compiles**

Run: `cargo check`

**Step 4: Commit**

```bash
git add src/zend/parser/
git commit -m "feat(parser): implement use import statement parsing"
```

---

### Task 11: Implement compiler namespace tracking and name resolution

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: Add namespace state to Compiler struct**

Add two fields to the `Compiler` struct:

```rust
    current_namespace: Option<String>,           // Current namespace context
    use_imports: HashMap<String, String>,         // Short name -> FQN mapping
```

Add `use std::collections::HashMap;` at top of file if not already imported.

Initialize in `Compiler::new()`:

```rust
    current_namespace: None,
    use_imports: HashMap::new(),
```

**Step 2: Add name resolution helper**

Add to the Compiler impl:

```rust
    /// Resolve a class/function name using namespace context and use imports.
    /// If the name starts with \, it's absolute. Otherwise:
    /// 1. Check use imports for the short name
    /// 2. Prepend current namespace
    fn resolve_name(&self, name: &str) -> String {
        // Absolute name (starts with \)
        if name.starts_with('\\') {
            return name[1..].to_string();
        }

        // Check use imports (match first segment)
        let first_segment = name.split('\\').next().unwrap_or(name);
        if let Some(fqn) = self.use_imports.get(first_segment) {
            if name.contains('\\') {
                // e.g., name = "User\Sub" and import maps "User" -> "App\Models\User"
                let rest = &name[first_segment.len()..];
                return format!("{}{}", fqn, rest);
            }
            return fqn.clone();
        }

        // Prepend current namespace
        if let Some(ref ns) = self.current_namespace {
            format!("{}\\{}", ns, name)
        } else {
            name.to_string()
        }
    }
```

**Step 3: Handle NamespaceDecl and UseImport in compile_statement**

Replace the placeholder arms:

```rust
            StatementKind::NamespaceDecl { name } => {
                self.current_namespace = Some(name.clone());
                Ok(())
            }
            StatementKind::UseImport { fqn, alias } => {
                // Extract short name from FQN: "App\Models\User" -> "User"
                let short_name = alias.clone().unwrap_or_else(|| {
                    fqn.split('\\').last().unwrap_or(fqn).to_string()
                });
                self.use_imports.insert(short_name, fqn.clone());
                Ok(())
            }
```

**Step 4: Apply resolve_name to class references**

In `compile_class()`, qualify the class name:

```rust
    fn compile_class(...) {
        let resolved_name = self.resolve_name(name);
        // Use resolved_name instead of name throughout this method
        // Especially in ClassEntry { name: resolved_name.clone(), ... }
```

Do the same for `parent` resolution:

```rust
        let resolved_parent = parent.map(|p| self.resolve_name(p));
```

In `compile_function()`, qualify the function name:

```rust
        let resolved_name = self.resolve_name(name);
        let func_entry = FunctionEntry {
            name: resolved_name,
            ...
        };
```

In `compile_interface()` and `compile_trait()`, qualify their names similarly.

**Step 5: Apply resolve_name to class usage in expressions**

In `compile_expr()`, for `ExprKind::New { class_name, args }`:

```rust
            ExprKind::New { class_name, args } => {
                let resolved_class = self.resolve_name(class_name);
                let class_name_idx = self.add_constant(Zval::new_string(resolved_class));
                // ... rest unchanged
```

For `ExprKind::StaticPropertyAccess { class_name, property }`:

```rust
                let resolved_class = if class_name == "self" {
                    "self".to_string()
                } else {
                    self.resolve_name(class_name)
                };
                let class_idx = self.add_constant(Zval::new_string(resolved_class));
```

Same pattern for `ExprKind::StaticMethodCall`.

For `ExprKind::Call { callee, args }`:
- Function calls should also try resolution, but we need to be careful: built-in functions shouldn't be qualified. The VM handles global fallback, so we can resolve all names here. If the function is built-in, the VM will find it by the resolved name; if not, it'll try the global name.

Actually, the simpler approach matching PHP behavior: resolve the name at compile time, and if the VM doesn't find it in the qualified form, fall back to the global form. We'll add the global fallback in Task 12.

```rust
            ExprKind::Call { callee, args } => {
                let resolved_callee = self.resolve_name(callee);
                self.emit(
                    Instruction::new(Opcode::InitFcall)
                        .with_operand1(Operand::Var(resolved_callee)),
                );
                // ... rest unchanged
```

**Step 6: Verify it compiles**

Run: `cargo check`

**Step 7: Run all existing tests**

Run: `./run_tests.sh`
Expected: 66/66 pass (no namespace used in existing tests, names resolve unchanged).

**Step 8: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat(compiler): implement namespace tracking and name resolution"
```

---

### Task 12: Add global namespace fallback in VM

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: Add fallback for function resolution**

In `call_function()`, the current code does a direct `self.functions.get(name)`. Add fallback: if not found and name contains `\`, try the last segment (global name):

```rust
    fn call_function(&mut self, name: &str, args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
        // ... existing closure check ...
        // ... existing builtin check ...

        // User-defined function: try exact name first, then global fallback
        let func = self.functions.get(name)
            .or_else(|| {
                // Global fallback: try unqualified name
                if name.contains('\\') {
                    let short_name = name.rsplit('\\').next().unwrap_or(name);
                    self.functions.get(short_name)
                } else {
                    None
                }
            })
            .ok_or_else(|| RuntimeError::new(format!("Call to undefined function {}()", name), lineno))?
            .clone();
        // ... rest unchanged
```

**Step 2: Add fallback for class resolution**

In the `NewObject` handler, add similar fallback for class lookup:

Replace the direct `self.classes.get(&class_name)` with:

```rust
                    let class_entry = self.classes.get(&class_name)
                        .or_else(|| {
                            if class_name.contains('\\') {
                                let short_name = class_name.rsplit('\\').next().unwrap_or(&class_name);
                                self.classes.get(short_name)
                            } else {
                                None
                            }
                        })
                        .cloned();

                    if let Some(class_entry) = class_entry {
                        // ... rest of handler
```

Do the same for class lookups in `call_method()` and `call_static_method()`.

**Step 3: Add fallback in builtin function check**

In `call_builtin_function()`, the name might be namespaced but the builtin is registered as a short name. The existing `call_builtin` function in builtins module uses the raw name. Add a fallback there too:

```rust
    fn call_builtin_function(&mut self, name: &str, args: Vec<Zval>, lineno: u32) -> Result<Option<Zval>, RuntimeError> {
        // Try exact name first
        if let Some(result) = builtins::call_builtin(name, args.clone(), lineno)? {
            return Ok(Some(result));
        }

        // Try global fallback for namespaced names
        if name.contains('\\') {
            let short_name = name.rsplit('\\').next().unwrap_or(name);
            if let Some(result) = builtins::call_builtin(short_name, args.clone(), lineno)? {
                return Ok(Some(result));
            }
        }

        // ... existing callback-based functions (array_map, etc.)
```

**Step 4: Verify it compiles, run tests**

Run: `cargo check && ./run_tests.sh`
Expected: 66/66 pass.

**Step 5: Commit**

```bash
git add src/zend/vm/vm.rs
git commit -m "feat(vm): add global namespace fallback for function and class resolution"
```

---

### Task 13: Create namespace tests

**Files:**
- Create: `tests/fixtures/67_namespace_basic.php`
- Create: `tests/fixtures/67_models.php`
- Create: `tests/fixtures/68_namespace_use.php`
- Create: `tests/fixtures/68_utils.php`
- Modify: `tests/test_config.txt`

**Step 1: Create model file for namespace test**

Create `tests/fixtures/67_models.php`:
```php
<?php
namespace App\Models;

class User {
    public $name;

    public function __construct($name) {
        $this->name = $name;
    }

    public function getName() {
        return $this->name;
    }
}
```

**Step 2: Create basic namespace test**

Create `tests/fixtures/67_namespace_basic.php`:
```php
<?php
require "67_models.php";

$user = new App\Models\User("Alice");
echo $user->getName();
```

Expected output: `Alice`

**Step 3: Create utils file for use import test**

Create `tests/fixtures/68_utils.php`:
```php
<?php
namespace App\Utils;

function formatName($name) {
    return "Mr. " . $name;
}
```

**Step 4: Create use import test**

Create `tests/fixtures/68_namespace_use.php`:
```php
<?php
require "67_models.php";
require "68_utils.php";

use App\Models\User;
use App\Utils\formatName;

$user = new User("Bob");
echo formatName($user->getName());
```

Expected output: `Mr. Bob`

**Step 5: Update test config**

Add to `tests/test_config.txt`:
```
# =============================================================================
# Namespaces (Tests 67-68)
# =============================================================================
# Namespace declarations and use imports

67_namespace_basic.php:Alice
68_namespace_use.php:Mr. Bob
```

**Step 6: Run tests**

Run: `cargo run tests/fixtures/67_namespace_basic.php`
Expected output: `Alice`

Run: `cargo run tests/fixtures/68_namespace_use.php`
Expected output: `Mr. Bob`

Run: `./run_tests.sh`
Expected: 68/68 tests pass

**Step 7: Commit**

```bash
git add tests/
git commit -m "test: add namespace and use import tests (67-68)"
```

---

### Task 14: Update documentation

**Files:**
- Modify: `README.md`
- Modify: `CLAUDE.md`

**Step 1: Update README.md**

- Update test count from 64 to 68
- Add include/require to Features section
- Add namespaces to Features section
- Mark Namespaces and use/import as completed in Phase 2 roadmap
- Add Include/Require and Namespace test sections to test results

**Step 2: Update CLAUDE.md**

- Add `include`/`require`/`include_once`/`require_once` to Fully Implemented
- Add Namespaces and `use` imports to Fully Implemented
- Remove "No namespaces" from Known Limitations
- Remove "No include/require" from Known Limitations

**Step 3: Commit**

```bash
git add README.md CLAUDE.md
git commit -m "docs: update documentation for include/require and namespace support"
```
