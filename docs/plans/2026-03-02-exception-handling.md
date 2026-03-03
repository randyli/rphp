# Exception Handling Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Implement PHP exception handling with try/catch/finally, throw, built-in Exception class, custom exception classes, and multi-catch support.

**Architecture:** Exception table per compilation scope (main/function/method) maps try block PC ranges to catch/finally handlers. When throw occurs, VM searches current frame's exception table, then unwinds call stack until a matching handler is found or the stack is empty (uncaught exception → RuntimeError). Exceptions are regular PHP objects (instances of Exception or subclasses).

**Tech Stack:** Rust, existing RPHP pipeline (lexer → parser → compiler → VM)

---

### Task 1: Add lexer tokens for try/catch/finally/throw

**Files:**
- Modify: `src/zend/lexer/token.rs:34-38` (add after `Implements` line)
- Modify: `src/zend/lexer/mod.rs:393-397` (add keyword mappings)

**Step 1: Add token variants**

In `src/zend/lexer/token.rs`, add these 4 variants after `Implements` (line 36) and before `Fn` (line 37):

```rust
    Try,          // try keyword
    Catch,        // catch keyword
    Finally,      // finally keyword
    Throw,        // throw keyword
```

**Step 2: Add keyword recognition**

In `src/zend/lexer/mod.rs`, add these mappings after `"implements" => TokenType::Implements,` (line 395) and before `"fn" => TokenType::Fn,` (line 396):

```rust
            "try" => TokenType::Try,
            "catch" => TokenType::Catch,
            "finally" => TokenType::Finally,
            "throw" => TokenType::Throw,
```

**Step 3: Verify compilation**

Run: `cargo check`
Expected: Compiles with no errors (warnings about unused variants are fine)

**Step 4: Commit**

```bash
git add src/zend/lexer/token.rs src/zend/lexer/mod.rs
git commit -m "feat(lexer): add try/catch/finally/throw tokens"
```

---

### Task 2: Add AST nodes for try/catch and throw

**Files:**
- Modify: `src/zend/ast/mod.rs:40-55` (add new StatementKind variants)

**Step 1: Add CatchClause struct**

In `src/zend/ast/mod.rs`, add this struct after the `InterfaceMethod` struct (after line 94):

```rust
/// Catch clause in try/catch statement
#[derive(Debug, Clone)]
pub struct CatchClause {
    pub types: Vec<String>,       // Exception class names (multi-catch: Exception | RuntimeException)
    pub variable: String,          // The $e variable name
    pub body: Vec<Statement>,
}
```

**Step 2: Add StatementKind variants**

In `src/zend/ast/mod.rs`, add these variants to `StatementKind` enum after `Continue` (line 42) and before `Class` (line 43):

```rust
    TryCatch {
        try_block: Vec<Statement>,
        catches: Vec<CatchClause>,
        finally_block: Option<Vec<Statement>>,
    },
    Throw(Expr),
```

**Step 3: Verify compilation**

Run: `cargo check`
Expected: Compiles with no errors

**Step 4: Commit**

```bash
git add src/zend/ast/mod.rs
git commit -m "feat(ast): add TryCatch and Throw AST nodes"
```

---

### Task 3: Add exception table structs and new opcodes

**Files:**
- Modify: `src/zend/compiler/opcode.rs:79-80` (add opcodes)
- Modify: `src/zend/compiler/opcode.rs:146-203` (add exception table structs, add exception_table field to FunctionEntry, ClassMethod, CompiledScript)

**Step 1: Add opcodes**

In `src/zend/compiler/opcode.rs`, add these opcodes after `CreateClosure` (line 79) and before the closing `}`:

```rust
    // Exception handling
    Throw,          // Throw exception object
    EnterCatch,     // Store exception into catch variable
    EnterFinally,   // Enter finally block
    LeaveFinally,   // Leave finally block, may re-throw pending exception
```

**Step 2: Add exception table structs**

In `src/zend/compiler/opcode.rs`, add these structs after `ClosureData` (after line 193):

```rust
/// Catch entry in exception table
#[derive(Debug, Clone)]
pub struct CatchTableEntry {
    pub class_names: Vec<String>,  // Exception types to catch
    pub catch_start: usize,        // PC to jump to for this catch
    pub variable: String,           // Variable name for $e
}

/// Exception table entry - maps try block range to handlers
#[derive(Debug, Clone)]
pub struct ExceptionTableEntry {
    pub try_start: usize,                  // PC where try block starts
    pub try_end: usize,                    // PC where try block ends
    pub catch_entries: Vec<CatchTableEntry>, // Catch handlers
    pub finally_start: Option<usize>,       // PC where finally starts
    pub finally_end: Option<usize>,         // PC where finally ends
}
```

**Step 3: Add exception_table field to FunctionEntry**

In `src/zend/compiler/opcode.rs`, add to `FunctionEntry` struct (after `constants` field, line 152):

```rust
    pub exception_table: Vec<ExceptionTableEntry>,
```

**Step 4: Add exception_table field to ClassMethod**

In `src/zend/compiler/opcode.rs`, add to `ClassMethod` struct (after `constants` field, line 172):

```rust
    pub exception_table: Vec<ExceptionTableEntry>,
```

**Step 5: Add exception_table field to CompiledScript**

In `src/zend/compiler/opcode.rs`, add to `CompiledScript` struct (after `closures` field, line 202):

```rust
    pub exception_table: Vec<ExceptionTableEntry>,
```

**Step 6: Export new types from compiler module**

In `src/zend/compiler/mod.rs` line 3, update the pub use to include the new types:

```rust
pub use opcode::{ClassEntry, ClassMethod, ClassProperty, CompiledScript, FunctionEntry, Instruction, Opcode, Operand, ExceptionTableEntry, CatchTableEntry};
```

**Step 7: Verify compilation**

Run: `cargo check`
Expected: Compile errors about missing `exception_table` fields in compiler/mod.rs where FunctionEntry, ClassMethod, CompiledScript are constructed. This is expected — we fix it in Task 4.

**Step 8: Commit**

```bash
git add src/zend/compiler/opcode.rs src/zend/compiler/mod.rs
git commit -m "feat(compiler): add exception handling opcodes and table structs"
```

---

### Task 4: Update compiler to initialize exception_table fields and compile try/catch/throw

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: Add exception_table to Compiler struct**

In `src/zend/compiler/mod.rs`, add to the `Compiler` struct (after `closures` field, around line 21):

```rust
    exception_table: Vec<opcode::ExceptionTableEntry>,
```

And initialize it in `Compiler::new()` (after `closures: Vec::new()`, around line 34):

```rust
            exception_table: Vec::new(),
```

**Step 2: Include exception_table in CompiledScript output**

In `compile()` method (around line 46-53), add exception_table to the CompiledScript construction:

```rust
        Ok(CompiledScript {
            instructions: self.instructions.clone(),
            constants: self.constants.clone(),
            functions: self.functions.clone(),
            classes: self.classes.clone(),
            closures: self.closures.clone(),
            exception_table: self.exception_table.clone(),
        })
```

**Step 3: Add exception_table to FunctionEntry in compile_function**

In `compile_function()` (around line 514-522), add exception_table to FunctionEntry construction:

```rust
        let func_entry = FunctionEntry {
            name: name.to_string(),
            params: params.iter().map(|p| p.name.clone()).collect(),
            instructions: func_compiler.instructions,
            constants: func_compiler.constants,
            exception_table: func_compiler.exception_table,
        };
```

**Step 4: Add exception_table to ClassMethod in compile_class**

In `compile_class()` (around line 580-587), add exception_table to ClassMethod construction:

```rust
            compiled_methods.push(ClassMethod {
                name: method.name.clone(),
                visibility: method.visibility,
                is_static: method.is_static,
                params: method.params.iter().map(|p| p.name.clone()).collect(),
                instructions: method_compiler.instructions,
                constants: method_compiler.constants,
                exception_table: method_compiler.exception_table,
            });
```

**Step 5: Add TryCatch and Throw to compile_statement match**

In `compile_statement()` (around line 55-145), add two new arms before the closing `}` of the match:

```rust
            StatementKind::TryCatch { try_block, catches, finally_block } => {
                self.compile_try_catch(try_block, catches, finally_block)?;
            }
            StatementKind::Throw(expr) => {
                let tmp = self.compile_expr(expr)?;
                self.emit(
                    Instruction::new(Opcode::Throw)
                        .with_operand1(Operand::Tmp(tmp)),
                );
            }
```

**Step 6: Implement compile_try_catch method**

Add this method to the `impl Compiler` block (after `compile_interface`, around line 622):

```rust
    fn compile_try_catch(
        &mut self,
        try_block: &[Statement],
        catches: &[crate::zend::ast::CatchClause],
        finally_block: &Option<Vec<Statement>>,
    ) -> Result<(), CompileError> {
        let try_start = self.instructions.len();

        // Compile try block
        for stmt in try_block {
            self.compile_statement(stmt)?;
        }

        // Emit jump to skip catch/finally on normal path
        let jmp_after_try = self.instructions.len();
        self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0))); // placeholder

        let try_end = self.instructions.len();

        // Compile catch blocks
        let mut catch_entries = Vec::new();
        let mut jmp_to_end_positions = vec![jmp_after_try]; // All jumps that need patching to end

        for catch_clause in catches {
            let catch_start = self.instructions.len();

            // EnterCatch: stores exception into the catch variable
            self.emit(
                Instruction::new(Opcode::EnterCatch)
                    .with_operand1(Operand::Var(catch_clause.variable.clone())),
            );

            // Compile catch body
            for stmt in &catch_clause.body {
                self.compile_statement(stmt)?;
            }

            // Jump to end (past finally if exists)
            let jmp_pos = self.instructions.len();
            self.emit(Instruction::new(Opcode::Jmp).with_operand1(Operand::JumpTarget(0))); // placeholder
            jmp_to_end_positions.push(jmp_pos);

            catch_entries.push(opcode::CatchTableEntry {
                class_names: catch_clause.types.clone(),
                catch_start,
                variable: catch_clause.variable.clone(),
            });
        }

        // Compile finally block if present
        let finally_start;
        let finally_end;

        if let Some(finally_stmts) = finally_block {
            finally_start = Some(self.instructions.len());
            self.emit(Instruction::new(Opcode::EnterFinally));

            for stmt in finally_stmts {
                self.compile_statement(stmt)?;
            }

            self.emit(Instruction::new(Opcode::LeaveFinally));
            finally_end = Some(self.instructions.len());
        } else {
            finally_start = None;
            finally_end = None;
        }

        // Patch all jumps to end
        let end_pos = self.instructions.len();
        for jmp_pos in jmp_to_end_positions {
            // If there's a finally block, jump to finally first; otherwise jump to end
            let target = finally_start.unwrap_or(end_pos);
            if let Some(Operand::JumpTarget(_)) = &mut self.instructions[jmp_pos].operand1 {
                self.instructions[jmp_pos].operand1 = Some(Operand::JumpTarget(target));
            }
        }

        // Add exception table entry
        self.exception_table.push(opcode::ExceptionTableEntry {
            try_start,
            try_end,
            catch_entries,
            finally_start,
            finally_end,
        });

        Ok(())
    }
```

**Step 7: Verify compilation**

Run: `cargo check`
Expected: Compiles with no errors. Existing 55 tests should still pass.

**Step 8: Run all tests**

Run: `./run_tests.sh`
Expected: 55/55 passing

**Step 9: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat(compiler): implement try/catch/finally/throw compilation"
```

---

### Task 5: Add parser support for try/catch/finally and throw

**Files:**
- Modify: `src/zend/parser/mod.rs`

**Step 1: Add try/catch/finally and throw to parse_statement dispatch**

In `parse_statement()` (around line 30-66), add these arms before the `_ => self.parse_expression_statement()` default arm:

```rust
            TokenType::Try => self.parse_try_catch_statement(),
            TokenType::Throw => self.parse_throw_statement(),
```

**Step 2: Implement parse_throw_statement**

Add this method to `impl Parser`:

```rust
    fn parse_throw_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'throw'

        let expr = self.parse_expression()?;
        self.consume(&TokenType::Semicolon, "Expected ';' after throw expression")?;

        Ok(Statement {
            kind: StatementKind::Throw(expr),
            line,
            column,
        })
    }
```

**Step 3: Implement parse_try_catch_statement**

Add this method to `impl Parser`:

```rust
    fn parse_try_catch_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'try'

        // Parse try block
        self.consume(&TokenType::OpenBrace, "Expected '{' after 'try'")?;
        let mut try_block = Vec::new();
        while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
            try_block.push(self.parse_statement()?);
        }
        self.consume(&TokenType::CloseBrace, "Expected '}' after try block")?;

        // Parse catch clauses
        let mut catches = Vec::new();
        while self.check(&TokenType::Catch) {
            self.advance(); // consume 'catch'
            self.consume(&TokenType::OpenParen, "Expected '(' after 'catch'")?;

            // Parse exception type(s): catch (Exception | RuntimeException $e)
            let mut types = Vec::new();
            // First type name
            if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                types.push(name.clone());
                self.advance();
            } else {
                return Err(ParseError::UnexpectedToken {
                    expected: "exception class name".to_string(),
                    found: format!("{:?}", self.current_token().token_type),
                    line: self.current_token().line,
                    column: self.current_token().column,
                });
            }

            // Additional types with | separator
            while self.check(&TokenType::Pipe) {
                self.advance(); // consume '|'
                if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                    types.push(name.clone());
                    self.advance();
                } else {
                    return Err(ParseError::UnexpectedToken {
                        expected: "exception class name".to_string(),
                        found: format!("{:?}", self.current_token().token_type),
                        line: self.current_token().line,
                        column: self.current_token().column,
                    });
                }
            }

            // Parse variable name: $e
            let variable = if let TokenType::Variable(name) = &self.current_token().token_type.clone() {
                let v = name.clone();
                self.advance();
                v
            } else {
                return Err(ParseError::UnexpectedToken {
                    expected: "variable".to_string(),
                    found: format!("{:?}", self.current_token().token_type),
                    line: self.current_token().line,
                    column: self.current_token().column,
                });
            };

            self.consume(&TokenType::CloseParen, "Expected ')' after catch declaration")?;

            // Parse catch body
            self.consume(&TokenType::OpenBrace, "Expected '{' after catch declaration")?;
            let mut body = Vec::new();
            while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
                body.push(self.parse_statement()?);
            }
            self.consume(&TokenType::CloseBrace, "Expected '}' after catch block")?;

            catches.push(CatchClause { types, variable, body });
        }

        // Parse optional finally block
        let finally_block = if self.check(&TokenType::Finally) {
            self.advance(); // consume 'finally'
            self.consume(&TokenType::OpenBrace, "Expected '{' after 'finally'")?;
            let mut block = Vec::new();
            while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
                block.push(self.parse_statement()?);
            }
            self.consume(&TokenType::CloseBrace, "Expected '}' after finally block")?;
            Some(block)
        } else {
            None
        };

        // Validate: must have at least one catch or a finally
        if catches.is_empty() && finally_block.is_none() {
            return Err(ParseError::InvalidSyntax(
                "try must have at least one catch or finally block".to_string(),
            ));
        }

        Ok(Statement {
            kind: StatementKind::TryCatch {
                try_block,
                catches,
                finally_block,
            },
            line,
            column,
        })
    }
```

**Step 4: Verify compilation**

Run: `cargo check`
Expected: Compiles with no errors

**Step 5: Run all tests**

Run: `./run_tests.sh`
Expected: 55/55 passing

**Step 6: Commit**

```bash
git add src/zend/parser/mod.rs
git commit -m "feat(parser): implement try/catch/finally/throw parsing"
```

---

### Task 6: Register built-in Exception class in VM

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: Add register_builtin_classes method**

Add this method to `impl ZendVM` (after the `new()` method, around line 92):

```rust
    fn register_builtin_classes(&mut self) {
        use crate::zend::compiler::{ClassEntry, ClassMethod, ClassProperty};
        use crate::zend::ast::Visibility;

        // Built-in Exception class
        let exception_class = ClassEntry {
            name: "Exception".to_string(),
            parent: None,
            interfaces: Vec::new(),
            is_abstract: false,
            properties: vec![
                ClassProperty {
                    name: "message".to_string(),
                    visibility: Visibility::Protected,
                    is_static: false,
                    default_value: Some(Zval::new_string("".to_string())),
                },
                ClassProperty {
                    name: "code".to_string(),
                    visibility: Visibility::Protected,
                    is_static: false,
                    default_value: Some(Zval::new_long(0)),
                },
            ],
            methods: vec![
                // __construct($message = "", $code = 0)
                ClassMethod {
                    name: "__construct".to_string(),
                    visibility: Visibility::Public,
                    is_static: false,
                    params: vec!["message".to_string(), "code".to_string()],
                    instructions: vec![
                        // $this->message = $message
                        Instruction::new(Opcode::LoadVar).with_operand1(Operand::Var("this".to_string())).with_result(0),
                        Instruction::new(Opcode::LoadVar).with_operand1(Operand::Var("message".to_string())).with_result(1),
                        Instruction::new(Opcode::StoreProperty).with_operand1(Operand::Tmp(0)).with_operand2(Operand::Const(0)).with_result(1),
                        // $this->code = $code
                        Instruction::new(Opcode::LoadVar).with_operand1(Operand::Var("this".to_string())).with_result(2),
                        Instruction::new(Opcode::LoadVar).with_operand1(Operand::Var("code".to_string())).with_result(3),
                        Instruction::new(Opcode::StoreProperty).with_operand1(Operand::Tmp(2)).with_operand2(Operand::Const(1)).with_result(3),
                        // return
                        Instruction::new(Opcode::Return),
                    ],
                    constants: vec![
                        Zval::new_string("message".to_string()),
                        Zval::new_string("code".to_string()),
                    ],
                    exception_table: Vec::new(),
                },
                // getMessage()
                ClassMethod {
                    name: "getMessage".to_string(),
                    visibility: Visibility::Public,
                    is_static: false,
                    params: vec![],
                    instructions: vec![
                        Instruction::new(Opcode::LoadVar).with_operand1(Operand::Var("this".to_string())).with_result(0),
                        Instruction::new(Opcode::FetchProperty).with_operand1(Operand::Tmp(0)).with_operand2(Operand::Const(0)).with_result(1),
                        Instruction::new(Opcode::Return).with_operand1(Operand::Tmp(1)),
                    ],
                    constants: vec![
                        Zval::new_string("message".to_string()),
                    ],
                    exception_table: Vec::new(),
                },
                // getCode()
                ClassMethod {
                    name: "getCode".to_string(),
                    visibility: Visibility::Public,
                    is_static: false,
                    params: vec![],
                    instructions: vec![
                        Instruction::new(Opcode::LoadVar).with_operand1(Operand::Var("this".to_string())).with_result(0),
                        Instruction::new(Opcode::FetchProperty).with_operand1(Operand::Tmp(0)).with_operand2(Operand::Const(0)).with_result(1),
                        Instruction::new(Opcode::Return).with_operand1(Operand::Tmp(1)),
                    ],
                    constants: vec![
                        Zval::new_string("code".to_string()),
                    ],
                    exception_table: Vec::new(),
                },
            ],
        };

        self.classes.insert("Exception".to_string(), exception_class);
    }
```

**Step 2: Call register_builtin_classes in execute()**

In `execute()` method (around line 94), add the call at the beginning of the method body, before class registration:

```rust
    pub fn execute(&mut self, script: CompiledScript) -> Result<(), RuntimeError> {
        // Register built-in classes first
        self.register_builtin_classes();

        // Initialization
        self.constants = script.constants.clone();
        // ... rest of existing code
```

**Step 3: Handle default parameter values for Exception constructor**

The built-in Exception constructor takes optional params. In `call_method()` where parameters are bound (around line 1036-1040), the existing code already handles missing params by simply not inserting them. We need to ensure the constructor handles missing params by providing defaults.

Modify the parameter binding in the Exception __construct instructions above: instead of using opcodes, we'll handle defaults at the VM level. In `call_method()`, after parameter binding (line 1040), add default values for Exception constructor:

Actually, a simpler approach: handle it in the constructor instructions by checking if params were provided. But since our VM doesn't support default parameter values yet, the simplest approach is to handle it when calling `new Exception()` — if args are missing, provide defaults before the call.

The simplest approach: in `call_method()` around line 1036, when calling Exception.__construct, pad missing args with defaults:

```rust
        // Bind parameters (with default values for built-in Exception)
        let mut padded_args = args.clone();
        if class_name == "Exception" && method_name == "__construct" {
            while padded_args.len() < method.params.len() {
                if padded_args.len() == 0 {
                    padded_args.push(Zval::new_string("".to_string()));
                } else if padded_args.len() == 1 {
                    padded_args.push(Zval::new_long(0));
                }
            }
        }
        for (i, param_name) in method.params.iter().enumerate() {
            if let Some(arg) = padded_args.get(i) {
                new_frame.symbol_table.insert(param_name.clone(), arg.clone());
            }
        }
```

**Step 4: Verify compilation**

Run: `cargo check`
Expected: Compiles with no errors

**Step 5: Run all tests**

Run: `./run_tests.sh`
Expected: 55/55 passing

**Step 6: Commit**

```bash
git add src/zend/vm/vm.rs
git commit -m "feat(vm): register built-in Exception class"
```

---

### Task 7: Implement VM exception handling (throw, catch, finally, stack unwinding)

**Files:**
- Modify: `src/zend/vm/vm.rs`

This is the core task. We need to:
1. Add `current_exception` and `exception_table` fields to VM
2. Handle `Throw`, `EnterCatch`, `EnterFinally`, `LeaveFinally` opcodes
3. Implement `handle_exception()` for stack unwinding
4. Add `is_class_or_subclass()` helper for catch matching

**Step 1: Add exception state to ZendVM**

In `ZendVM` struct (around line 9-28), add:

```rust
    // Exception handling state
    current_exception: Option<Zval>,       // Currently thrown exception
    in_finally: bool,                       // Whether we're executing a finally block
```

And in `ExecutionFrame` struct (around line 30-44), add:

```rust
    // Exception table for this frame
    exception_table: Vec<opcode::ExceptionTableEntry>,
```

**Step 2: Initialize new fields**

In `ZendVM::new()` (around line 80-92), add:

```rust
            current_exception: None,
            in_finally: false,
```

In `ExecutionFrame::new()` (around line 64-76), add:

```rust
            exception_table: Vec::new(),
```

**Step 3: Load exception_table into main frame**

In `execute()` method, after setting frame instructions/constants (around line 113-114), add:

```rust
        self.current_frame.exception_table = script.exception_table;
```

**Step 4: Load exception_table when calling functions**

In `call_function()` (around line 935-937), when creating new_frame, add:

```rust
        new_frame.exception_table = func.exception_table.clone();
```

In `call_method()` (around line 1028-1030), when creating new_frame, add:

```rust
        new_frame.exception_table = method.exception_table.clone();
```

**Step 5: Add is_class_or_subclass helper**

Add this method to `impl ZendVM`:

```rust
    fn is_class_or_subclass(&self, object_class: &str, target_class: &str) -> bool {
        if object_class == target_class {
            return true;
        }
        // Walk parent chain
        let mut current = object_class.to_string();
        loop {
            if let Some(class_entry) = self.classes.get(&current) {
                if let Some(parent) = &class_entry.parent {
                    if parent == target_class {
                        return true;
                    }
                    current = parent.clone();
                } else {
                    return false;
                }
            } else {
                return false;
            }
        }
    }
```

**Step 6: Add handle_exception method**

This is the core unwinding logic. Add to `impl ZendVM`:

```rust
    fn handle_exception(&mut self) -> Result<(), RuntimeError> {
        // Get the exception object's class name
        let exception_class = if let Some(ref exc) = self.current_exception {
            if let ZvalValue::Object(obj_rc) = &exc.value {
                obj_rc.borrow().class_name.clone()
            } else {
                return Err(RuntimeError::new(
                    "throw value is not an object".to_string(),
                    0,
                ));
            }
        } else {
            return Ok(()); // No exception to handle
        };

        // Search current frame's exception table
        let throw_pc = self.current_frame.pc.saturating_sub(1);

        for entry in &self.current_frame.exception_table.clone() {
            if throw_pc >= entry.try_start && throw_pc < entry.try_end {
                // Found a matching try block. Check catch entries.
                for catch_entry in &entry.catch_entries {
                    for class_name in &catch_entry.class_names {
                        if self.is_class_or_subclass(&exception_class, class_name) {
                            // Match found! Jump to catch handler
                            self.current_frame.pc = catch_entry.catch_start;
                            // Exception will be stored by EnterCatch opcode
                            return Ok(());
                        }
                    }
                }

                // No matching catch, check for finally
                if let Some(finally_start) = entry.finally_start {
                    self.current_frame.pc = finally_start;
                    // Keep current_exception for re-throw after finally
                    return Ok(());
                }
            }
        }

        // No handler in current frame — unwind call stack
        if let Some(caller_frame) = self.call_stack.pop() {
            // Discard current frame, restore caller
            self.current_frame = caller_frame;
            // Recursively try to handle in the caller frame
            return self.handle_exception();
        }

        // No handler found anywhere — uncaught exception
        let message = if let Some(ref exc) = self.current_exception {
            if let ZvalValue::Object(obj_rc) = &exc.value {
                let obj = obj_rc.borrow();
                let msg = obj.properties.get("message")
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                format!("Uncaught {}: {}", obj.class_name, msg)
            } else {
                "Uncaught exception".to_string()
            }
        } else {
            "Uncaught exception".to_string()
        };

        self.current_exception = None;
        Err(RuntimeError::new(message, 0))
    }
```

**Step 7: Add opcode handlers for Throw, EnterCatch, EnterFinally, LeaveFinally**

In `execute_instruction()` match block (around line 139), add these arms:

```rust
            Opcode::Throw => {
                if let Some(Operand::Tmp(tmp_idx)) = inst.operand1 {
                    let exception = self.get_temp(tmp_idx, inst.lineno)?;
                    // Verify it's an object
                    if !matches!(&exception.value, ZvalValue::Object(_)) {
                        return Err(RuntimeError::new(
                            "Cannot throw a non-object".to_string(),
                            inst.lineno,
                        ));
                    }
                    self.current_exception = Some(exception);
                    self.handle_exception()?;
                }
            }

            Opcode::EnterCatch => {
                // Store exception into catch variable
                if let Some(Operand::Var(var_name)) = inst.operand1 {
                    if let Some(exception) = self.current_exception.take() {
                        self.current_frame.symbol_table.insert(var_name, exception);
                    }
                }
            }

            Opcode::EnterFinally => {
                self.in_finally = true;
            }

            Opcode::LeaveFinally => {
                self.in_finally = false;
                // If there's a pending exception, re-throw it
                if self.current_exception.is_some() {
                    self.handle_exception()?;
                }
            }
```

**Step 8: Propagate exceptions from function/method calls**

When `call_function()` calls `self.run()`, if an exception is thrown inside the function and not caught there, it needs to propagate. The current `run()` method returns `Result<(), RuntimeError>`. But with exception handling, `run()` might exit early because `handle_exception()` unwound past the current frame.

We need to modify `run()` to check for pending exceptions after each instruction. Actually, the current design already handles this: `handle_exception()` either jumps PC within current frame (catch found) or unwinds and returns `Err` (no handler). So `run()` will propagate the error naturally.

However, we need special handling in `call_function()` and `call_method()`: if the called function has an unhandled exception that unwinds back to the caller frame, we need to let the caller's exception handling take over.

Modify the error handling in `call_function()` around line 950-951:

Replace:
```rust
        // Execute function
        self.run()?;
```

With:
```rust
        // Execute function
        let run_result = self.run();

        // Check if there's a pending exception that unwound past this frame
        if self.current_exception.is_some() {
            // Restore caller frame first
            if let Some(caller_frame) = self.call_stack.pop() {
                self.current_frame = caller_frame;
            }
            // Let caller handle the exception
            return Err(RuntimeError::new("__exception_propagation__".to_string(), inst_lineno));
        }

        if let Err(e) = run_result {
            // Restore caller frame before propagating error
            if let Some(caller_frame) = self.call_stack.pop() {
                self.current_frame = caller_frame;
            }
            return Err(e);
        }
```

Wait, this gets complicated. Let me reconsider.

Actually the simpler approach: `handle_exception()` already handles unwinding. When it pops the current frame and recurses, it's already modifying `self.current_frame`. So after `self.run()` returns (either Ok or Err), the frame state is already correct.

The issue is: when `handle_exception()` unwinds past a function call frame, it pops that frame and sets `self.current_frame` to the caller. But `call_function()` still has its `old_frame` on the `call_stack` AND tries to pop and restore after `run()`.

Best approach: have `handle_exception()` NOT do the unwinding itself. Instead, have it return a special result that causes `run()` to exit, and let `call_function()` detect the pending exception and propagate it.

Let me redesign. `handle_exception()` should only search the CURRENT frame. If no handler found, set a flag and exit `run()`:

Replace the handle_exception method with:

```rust
    fn handle_exception(&mut self) -> Result<bool, RuntimeError> {
        // Returns Ok(true) if exception was handled (PC adjusted),
        //         Ok(false) if no handler found in current frame (caller must handle)

        let exception_class = if let Some(ref exc) = self.current_exception {
            if let ZvalValue::Object(obj_rc) = &exc.value {
                obj_rc.borrow().class_name.clone()
            } else {
                return Err(RuntimeError::new(
                    "throw value is not an object".to_string(),
                    0,
                ));
            }
        } else {
            return Ok(true); // No exception
        };

        let throw_pc = self.current_frame.pc.saturating_sub(1);

        for entry in &self.current_frame.exception_table.clone() {
            if throw_pc >= entry.try_start && throw_pc < entry.try_end {
                // Check catch entries
                for catch_entry in &entry.catch_entries {
                    for class_name in &catch_entry.class_names {
                        if self.is_class_or_subclass(&exception_class, class_name) {
                            self.current_frame.pc = catch_entry.catch_start;
                            return Ok(true);
                        }
                    }
                }

                // No matching catch, check for finally
                if let Some(finally_start) = entry.finally_start {
                    self.current_frame.pc = finally_start;
                    return Ok(true); // finally will re-throw via LeaveFinally
                }
            }
        }

        // No handler in current frame
        // Set PC to exit run() loop
        self.current_frame.pc = self.current_frame.instructions.len();
        Ok(false)
    }
```

Then in `call_function()`, after `self.run()`:

```rust
        // Execute function
        self.run()?;

        // Get return value
        let return_value = self.current_frame.return_value.clone().unwrap_or_else(|| Zval::new_null());

        // Restore caller frame
        if let Some(caller_frame) = self.call_stack.pop() {
            self.current_frame = caller_frame;
        }

        // Check if there's a pending unhandled exception from the function
        if self.current_exception.is_some() {
            // Try to handle in caller frame
            let handled = self.handle_exception()?;
            if !handled {
                // Uncaught — generate error
                let message = /* extract message from current_exception */;
                self.current_exception = None;
                return Err(RuntimeError::new(message, lineno));
            }
            // If handled, return a dummy value — the caller's PC has been redirected
            return Ok(Zval::new_null());
        }

        Ok(return_value)
```

Same pattern for `call_method()` and `call_closure()`.

This is getting complex but correct. Let me write the final version:

Replace the Throw opcode handler and handle_exception with this cleaner design:

```rust
            Opcode::Throw => {
                if let Some(Operand::Tmp(tmp_idx)) = inst.operand1 {
                    let exception = self.get_temp(tmp_idx, inst.lineno)?;
                    if !matches!(&exception.value, ZvalValue::Object(_)) {
                        return Err(RuntimeError::new(
                            "Cannot throw a non-object".to_string(),
                            inst.lineno,
                        ));
                    }
                    self.current_exception = Some(exception);
                    let handled = self.handle_exception()?;
                    if !handled {
                        // No handler in current frame, exit run() to unwind
                        self.current_frame.pc = self.current_frame.instructions.len();
                    }
                }
            }
```

**Step 9: Modify call_function to propagate exceptions**

In `call_function()`, replace the execution + restore section (approximately lines 946-971) with:

```rust
        // Save current frame, switch to new frame
        let old_frame = std::mem::replace(&mut self.current_frame, new_frame);
        self.call_stack.push(old_frame);

        // Execute function
        self.run()?;

        // Get return value (before restoring frame)
        let return_value = self.current_frame.return_value.clone().unwrap_or_else(|| Zval::new_null());

        // Restore caller frame
        if let Some(caller_frame) = self.call_stack.pop() {
            self.current_frame = caller_frame;
        }

        // Check for pending exception that wasn't handled in the function
        if self.current_exception.is_some() {
            let handled = self.handle_exception()?;
            if !handled {
                // Exit caller's run() too, to continue unwinding
                self.current_frame.pc = self.current_frame.instructions.len();
            }
            return Ok(Zval::new_null());
        }

        Ok(return_value)
```

Apply the same pattern to `call_method()` and `call_closure()` — after restoring the caller frame, check `self.current_exception` and call `handle_exception()`.

**Step 10: Verify compilation**

Run: `cargo check`
Expected: Compiles

**Step 11: Run all tests**

Run: `./run_tests.sh`
Expected: 55/55 passing

**Step 12: Commit**

```bash
git add src/zend/vm/vm.rs
git commit -m "feat(vm): implement exception handling with stack unwinding"
```

---

### Task 8: Create test 56 — basic try/catch

**Files:**
- Create: `tests/fixtures/56_try_catch_basic.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
// Basic try/catch with throw and getMessage()
try {
    echo "before";
    throw new Exception("something went wrong");
    echo "SHOULD_NOT_SEE";
} catch (Exception $e) {
    echo $e->getMessage();
}
echo "after";
```

Expected output: `beforesomething went wrongafter`

**Step 2: Add to test config**

Append to `tests/test_config.txt`:

```
# =============================================================================
# Exception Handling (Tests 56-60)
# =============================================================================
# Try/catch/finally, throw, exception hierarchy, and stack unwinding

56_try_catch_basic.php:beforesomething went wrongafter
```

**Step 3: Run test**

Run: `cargo run tests/fixtures/56_try_catch_basic.php`
Expected output: `beforesomething went wrongafter`

**Step 4: Run all tests**

Run: `./run_tests.sh`
Expected: 56/56 passing

**Step 5: Commit**

```bash
git add tests/fixtures/56_try_catch_basic.php tests/test_config.txt
git commit -m "test: add basic try/catch test (56)"
```

---

### Task 9: Create test 57 — try/catch/finally

**Files:**
- Create: `tests/fixtures/57_try_catch_finally.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
// Finally always runs - with exception
try {
    throw new Exception("error");
} catch (Exception $e) {
    echo "caught";
} finally {
    echo "finally1";
}

// Finally always runs - without exception
try {
    echo "ok";
} catch (Exception $e) {
    echo "SHOULD_NOT_SEE";
} finally {
    echo "finally2";
}
```

Expected output: `caughtfinally1okfinally2`

**Step 2: Add to test config**

```
57_try_catch_finally.php:caughtfinally1okfinally2
```

**Step 3: Run test**

Run: `cargo run tests/fixtures/57_try_catch_finally.php`
Expected: `caughtfinally1okfinally2`

**Step 4: Run all tests**

Run: `./run_tests.sh`
Expected: 57/57 passing

**Step 5: Commit**

```bash
git add tests/fixtures/57_try_catch_finally.php tests/test_config.txt
git commit -m "test: add try/catch/finally test (57)"
```

---

### Task 10: Create test 58 — exception hierarchy

**Files:**
- Create: `tests/fixtures/58_exception_hierarchy.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
// Custom exception class extending Exception
class MyException extends Exception {
}

// Catch by parent class
try {
    throw new MyException("custom error");
} catch (Exception $e) {
    echo $e->getMessage();
}

// Catch by exact class
try {
    throw new MyException("specific");
} catch (MyException $e) {
    echo $e->getMessage();
}
```

Expected output: `custom errorspecific`

**Step 2: Add to test config**

```
58_exception_hierarchy.php:custom errorspecific
```

**Step 3: Run test**

Run: `cargo run tests/fixtures/58_exception_hierarchy.php`
Expected: `custom errorspecific`

**Step 4: Run all tests**

Run: `./run_tests.sh`
Expected: 58/58 passing

**Step 5: Commit**

```bash
git add tests/fixtures/58_exception_hierarchy.php tests/test_config.txt
git commit -m "test: add exception hierarchy test (58)"
```

---

### Task 11: Create test 59 — multiple catch and multi-catch

**Files:**
- Create: `tests/fixtures/59_exception_multicatch.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
class TypeError extends Exception {
}

class ValueError extends Exception {
}

// Multiple catch blocks - first match wins
try {
    throw new TypeError("type error");
} catch (TypeError $e) {
    echo "TypeError";
} catch (Exception $e) {
    echo "SHOULD_NOT_SEE";
}

// Multi-catch with |
try {
    throw new ValueError("value error");
} catch (TypeError | ValueError $e) {
    echo $e->getMessage();
}
```

Expected output: `TypeErrorvalue error`

**Step 2: Add to test config**

```
59_exception_multicatch.php:TypeErrorvalue error
```

**Step 3: Run test**

Run: `cargo run tests/fixtures/59_exception_multicatch.php`
Expected: `TypeErrorvalue error`

**Step 4: Run all tests**

Run: `./run_tests.sh`
Expected: 59/59 passing

**Step 5: Commit**

```bash
git add tests/fixtures/59_exception_multicatch.php tests/test_config.txt
git commit -m "test: add multi-catch exception test (59)"
```

---

### Task 12: Create test 60 — rethrow and cross-function propagation

**Files:**
- Create: `tests/fixtures/60_exception_rethrow.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
function riskyFunction() {
    throw new Exception("deep error");
}

// Exception propagates across function calls
try {
    riskyFunction();
} catch (Exception $e) {
    echo $e->getMessage();
}

// Re-throw from catch block
function catchAndRethrow() {
    try {
        throw new Exception("original");
    } catch (Exception $e) {
        throw new Exception("rethrown");
    }
}

try {
    catchAndRethrow();
} catch (Exception $e) {
    echo $e->getMessage();
}
```

Expected output: `deep errorrethrown`

**Step 2: Add to test config**

```
60_exception_rethrow.php:deep errorrethrown
```

**Step 3: Run test**

Run: `cargo run tests/fixtures/60_exception_rethrow.php`
Expected: `deep errorrethrown`

**Step 4: Run all tests**

Run: `./run_tests.sh`
Expected: 60/60 passing

**Step 5: Commit**

```bash
git add tests/fixtures/60_exception_rethrow.php tests/test_config.txt
git commit -m "test: add exception rethrow and propagation test (60)"
```

---

### Task 13: Update documentation

**Files:**
- Modify: `README.md`
- Modify: `CLAUDE.md`

**Step 1: Update README.md**

- Update test count from 55/55 to 60/60
- In "Currently Supported Features", add an "Exception Handling" section:
  ```
  ### Exception Handling
  - ✅ **try/catch/finally**: Full exception handling blocks
  - ✅ **throw**: Throw exception objects
  - ✅ **Exception class**: Built-in Exception with message/code
  - ✅ **Custom exceptions**: User-defined exception classes extending Exception
  - ✅ **Multi-catch**: `catch (TypeError | ValueError $e)`
  - ✅ **Stack unwinding**: Exceptions propagate across function calls
  ```
- In Phase 3 roadmap, mark items as completed

**Step 2: Update CLAUDE.md**

- Add exception handling opcodes to the opcode list
- Add exception table description to compiler section
- Update current feature support list

**Step 3: Commit**

```bash
git add README.md CLAUDE.md
git commit -m "docs: update documentation for exception handling support"
```
