# Closures & Anonymous Functions Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add full closure/anonymous function support to RPHP, including traditional anonymous functions with `use()` variable capture and PHP 7.4+ arrow functions.

**Architecture:** Closures are compiled as standalone instruction sequences (like functions) but stored as `Zval::Closure` values at runtime. A new `ClosureData` struct holds the compiled body + captured variables. The VM resolves closure calls by detecting when a variable holds a `Closure` value during `DoFcall`.

**Tech Stack:** Rust, existing RPHP compiler/VM infrastructure

---

### Task 1: Add Closure type to Zval system

**Files:**
- Modify: `src/zend/types/zval.rs`
- Modify: `src/zend/compiler/opcode.rs`

**Step 1: Add ClosureData struct and Zval variants**

In `src/zend/compiler/opcode.rs`, add after `ClassEntry`:

```rust
/// Closure data - compiled anonymous function with captured variables
#[derive(Debug, Clone)]
pub struct ClosureData {
    pub params: Vec<String>,
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
    pub use_vars: Vec<String>,  // names of variables to capture at creation time
}
```

In `src/zend/types/zval.rs`, add to `ZvalType` enum:

```rust
Closure,    // closure/anonymous function
```

Add to `ZvalValue` enum:

```rust
Closure(Rc<RefCell<ClosureValue>>),
```

Add new struct (in `zval.rs` or a new file):

```rust
/// Runtime closure value - holds compiled body + captured variable values
#[derive(Debug, Clone)]
pub struct ClosureValue {
    pub params: Vec<String>,
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
    pub captured_vars: HashMap<String, Zval>,  // captured values from use()
}
```

Add constructor:

```rust
pub fn new_closure(closure_val: ClosureValue) -> Self {
    Zval {
        type_info: ZvalType::Closure,
        value: ZvalValue::Closure(Rc::new(RefCell::new(closure_val))),
    }
}
```

Update `to_string()` to handle Closure:

```rust
ZvalValue::Closure(_) => "Closure".to_string(),
```

**Step 2: Verify it compiles**

Run: `cargo check`
Expected: Compiles with warnings only

**Step 3: Commit**

```bash
git add src/zend/types/zval.rs src/zend/compiler/opcode.rs
git commit -m "feat: add Closure type to Zval system"
```

---

### Task 2: Add Lexer tokens for `fn` and `use`

**Files:**
- Modify: `src/zend/lexer/token.rs`
- Modify: `src/zend/lexer/mod.rs`

**Step 1: Add new tokens**

In `src/zend/lexer/token.rs`, add to `TokenType` enum:

```rust
Fn,          // fn (arrow function keyword)
Use,         // use (closure variable capture)
```

**Step 2: Add keyword recognition**

In `src/zend/lexer/mod.rs`, in the keyword match block (where "abstract", "interface" etc are matched), add:

```rust
"fn" => TokenType::Fn,
"use" => TokenType::Use,
```

**Step 3: Verify it compiles**

Run: `cargo check`
Expected: Compiles (warnings OK)

**Step 4: Commit**

```bash
git add src/zend/lexer/token.rs src/zend/lexer/mod.rs
git commit -m "feat: add fn and use keyword tokens for closures"
```

---

### Task 3: Add AST nodes for closures

**Files:**
- Modify: `src/zend/ast/mod.rs`

**Step 1: Add ExprKind variants**

In `src/zend/ast/mod.rs`, add to `ExprKind` enum:

```rust
/// Anonymous function: function($x, $y) use ($z) { ... }
Closure {
    params: Vec<Parameter>,
    return_type: Option<TypeDeclaration>,
    use_vars: Vec<String>,
    body: Vec<Statement>,
},
/// Arrow function: fn($x) => $x * 2
ArrowFunction {
    params: Vec<Parameter>,
    return_type: Option<TypeDeclaration>,
    expr: Box<Expr>,
},
```

**Step 2: Verify it compiles**

Run: `cargo check`
Expected: Compiles (with "unused variant" warnings, which is fine)

**Step 3: Commit**

```bash
git add src/zend/ast/mod.rs
git commit -m "feat: add Closure and ArrowFunction AST nodes"
```

---

### Task 4: Parser - anonymous function expressions

**Files:**
- Modify: `src/zend/parser/mod.rs`

**Step 1: Add closure parsing to parse_primary**

In `parse_primary()`, add a new match arm before the final `_` catch-all. When we see `TokenType::Function` in expression position (not statement), parse it as an anonymous function:

```rust
TokenType::Function => {
    // Anonymous function: function($x) use ($y) { ... }
    self.advance(); // consume 'function'
    self.consume(&TokenType::OpenParen, "Expected '(' after 'function'")?;

    let mut params = Vec::new();
    if !self.match_token(&TokenType::CloseParen) {
        loop {
            let type_decl = if self.is_type_keyword() {
                Some(self.parse_type_declaration()?)
            } else {
                None
            };
            match &self.current_token().token_type {
                TokenType::Variable(var_name) => {
                    let param_name = var_name.clone();
                    self.advance();
                    params.push(Parameter {
                        name: param_name,
                        type_decl,
                        default_value: None,
                    });
                }
                _ => return Err(self.error("Expected parameter name")),
            }
            if !self.match_token(&TokenType::Comma) {
                break;
            }
            self.advance();
        }
    }
    self.consume(&TokenType::CloseParen, "Expected ')' after parameters")?;

    // Parse return type
    let return_type = if self.match_token(&TokenType::Colon) {
        self.advance();
        Some(self.parse_type_declaration()?)
    } else {
        None
    };

    // Parse use clause: use ($x, $y)
    let mut use_vars = Vec::new();
    if self.match_token(&TokenType::Use) {
        self.advance(); // consume 'use'
        self.consume(&TokenType::OpenParen, "Expected '(' after 'use'")?;
        loop {
            match &self.current_token().token_type {
                TokenType::Variable(var_name) => {
                    use_vars.push(var_name.clone());
                    self.advance();
                }
                _ => return Err(self.error("Expected variable name in use clause")),
            }
            if !self.match_token(&TokenType::Comma) {
                break;
            }
            self.advance();
        }
        self.consume(&TokenType::CloseParen, "Expected ')' after use clause")?;
    }

    let body = self.parse_block()?;

    Ok(Expr {
        kind: ExprKind::Closure {
            params,
            return_type,
            use_vars,
            body,
        },
        line,
        column,
    })
}
```

**Important:** This conflicts with `TokenType::Function` in `parse_statement`. The statement parser matches `Function` first for function declarations. In `parse_primary`, we only reach `Function` when it appears in expression context (e.g., `$fn = function(...) {...};`). Since `parse_statement` tries `parse_expression_statement` as fallback, and `parse_expression` -> `parse_primary` will see the `Function` token, this should work correctly. The key insight: named function declarations start with `function name(`, while anonymous functions start with `function(` (no name).

**Step 2: Add arrow function parsing**

Add another match arm in `parse_primary()` for `TokenType::Fn`:

```rust
TokenType::Fn => {
    // Arrow function: fn($x) => $x * 2
    self.advance(); // consume 'fn'
    self.consume(&TokenType::OpenParen, "Expected '(' after 'fn'")?;

    let mut params = Vec::new();
    if !self.match_token(&TokenType::CloseParen) {
        loop {
            let type_decl = if self.is_type_keyword() {
                Some(self.parse_type_declaration()?)
            } else {
                None
            };
            match &self.current_token().token_type {
                TokenType::Variable(var_name) => {
                    let param_name = var_name.clone();
                    self.advance();
                    params.push(Parameter {
                        name: param_name,
                        type_decl,
                        default_value: None,
                    });
                }
                _ => return Err(self.error("Expected parameter name")),
            }
            if !self.match_token(&TokenType::Comma) {
                break;
            }
            self.advance();
        }
    }
    self.consume(&TokenType::CloseParen, "Expected ')' after parameters")?;

    // Parse optional return type
    let return_type = if self.match_token(&TokenType::Colon) {
        self.advance();
        Some(self.parse_type_declaration()?)
    } else {
        None
    };

    self.consume(&TokenType::DoubleArrow, "Expected '=>' after arrow function parameters")?;

    let expr = self.parse_expression()?;

    Ok(Expr {
        kind: ExprKind::ArrowFunction {
            params,
            return_type,
            expr: Box::new(expr),
        },
        line,
        column,
    })
}
```

**Step 3: Verify it compiles**

Run: `cargo check`
Expected: Compiles

**Step 4: Commit**

```bash
git add src/zend/parser/mod.rs
git commit -m "feat: parse anonymous functions and arrow functions"
```

---

### Task 5: Add CreateClosure opcode

**Files:**
- Modify: `src/zend/compiler/opcode.rs`

**Step 1: Add opcode variant**

In `Opcode` enum:

```rust
CreateClosure,  // Create closure from compiled data
```

**Step 2: Add closures vec to CompiledScript**

In `CompiledScript`:

```rust
pub struct CompiledScript {
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
    pub functions: Vec<FunctionEntry>,
    pub classes: Vec<ClassEntry>,
    pub closures: Vec<ClosureData>,  // ADD THIS
}
```

**Step 3: Verify it compiles**

Run: `cargo check`
Expected: Compiles

**Step 4: Commit**

```bash
git add src/zend/compiler/opcode.rs
git commit -m "feat: add CreateClosure opcode and closures vec"
```

---

### Task 6: Compiler - compile closures

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: Add closures vec to Compiler struct**

```rust
pub struct Compiler {
    // ... existing fields ...
    closures: Vec<ClosureData>,  // ADD THIS
}
```

Initialize in `new()`:
```rust
closures: Vec::new(),
```

Include in `compile()` output:
```rust
Ok(CompiledScript {
    instructions: self.instructions.clone(),
    constants: self.constants.clone(),
    functions: self.functions.clone(),
    classes: self.classes.clone(),
    closures: self.closures.clone(),  // ADD THIS
})
```

**Step 2: Add ExprKind::Closure compilation**

In `compile_expr()` match block, add:

```rust
ExprKind::Closure { params, return_type: _, use_vars, body } => {
    // Compile closure body with independent compiler
    let mut closure_compiler = Compiler::new();
    for stmt in body {
        closure_compiler.compile_statement(stmt)?;
    }
    closure_compiler.emit(Instruction::new(Opcode::Return));

    let closure_idx = self.closures.len();
    self.closures.push(ClosureData {
        params: params.iter().map(|p| p.name.clone()).collect(),
        instructions: closure_compiler.instructions,
        constants: closure_compiler.constants,
        use_vars: use_vars.clone(),
    });

    let tmp = self.alloc_temp();
    self.emit(
        Instruction::new(Opcode::CreateClosure)
            .with_operand1(Operand::Const(closure_idx as usize))
            .with_result(tmp),
    );
    Ok(tmp)
}
```

**Step 3: Add ExprKind::ArrowFunction compilation**

Arrow functions are syntactic sugar. Compile the single expression as a return statement:

```rust
ExprKind::ArrowFunction { params, return_type: _, expr } => {
    let mut closure_compiler = Compiler::new();
    let expr_tmp = closure_compiler.compile_expr(expr)?;
    // Return the expression result
    closure_compiler.emit(
        Instruction::new(Opcode::Return)
            .with_operand1(Operand::Tmp(expr_tmp)),
    );

    // Arrow functions auto-capture: collect all Variable references in the expr
    let mut use_vars = Vec::new();
    collect_variables(expr, &mut use_vars);
    // Remove parameters from use_vars (they are not captures)
    let param_names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
    use_vars.retain(|v| !param_names.contains(v));

    let closure_idx = self.closures.len();
    self.closures.push(ClosureData {
        params: param_names,
        instructions: closure_compiler.instructions,
        constants: closure_compiler.constants,
        use_vars,
    });

    let tmp = self.alloc_temp();
    self.emit(
        Instruction::new(Opcode::CreateClosure)
            .with_operand1(Operand::Const(closure_idx as usize))
            .with_result(tmp),
    );
    Ok(tmp)
}
```

**Step 4: Add collect_variables helper**

Add a free function (outside impl block, at the bottom of `src/zend/compiler/mod.rs`):

```rust
/// Recursively collect all variable names referenced in an expression
fn collect_variables(expr: &Expr, vars: &mut Vec<String>) {
    match &expr.kind {
        ExprKind::Variable(name) => {
            if !vars.contains(name) {
                vars.push(name.clone());
            }
        }
        ExprKind::Binary { left, right, .. } => {
            collect_variables(left, vars);
            collect_variables(right, vars);
        }
        ExprKind::Call { args, .. } => {
            for arg in args {
                collect_variables(arg, vars);
            }
        }
        ExprKind::Assign { target, value } => {
            collect_variables(target, vars);
            collect_variables(value, vars);
        }
        ExprKind::UnaryNot(inner) => {
            collect_variables(inner, vars);
        }
        ExprKind::Ternary { condition, then_expr, else_expr } => {
            collect_variables(condition, vars);
            collect_variables(then_expr, vars);
            collect_variables(else_expr, vars);
        }
        _ => {} // Literals and other expressions don't reference variables
    }
}
```

**Step 5: Verify it compiles**

Run: `cargo check`
Expected: Compiles

**Step 6: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat: compile closures and arrow functions to CreateClosure opcode"
```

---

### Task 7: VM - execute closures

**Files:**
- Modify: `src/zend/vm/vm.rs`

This is the largest task. Three changes:

**Step 1: Store closures in VM and handle CreateClosure opcode**

In `ZendVM` struct, add field:

```rust
closures: Vec<ClosureData>,
```

In `execute()` method, after registering functions/classes, add:

```rust
for closure_data in &script.closures {
    self.closures.push(closure_data.clone());
}
```

In the main opcode match in `run()`, add handler for `CreateClosure`:

```rust
Opcode::CreateClosure => {
    if let (Some(Operand::Const(closure_idx)), Some(result_idx)) =
        (&inst.operand1, inst.result)
    {
        let closure_data = self.closures[*closure_idx].clone();

        // Capture variables from current scope
        let mut captured = HashMap::new();
        for var_name in &closure_data.use_vars {
            if let Some(val) = self.current_frame.symbol_table.get(var_name) {
                captured.insert(var_name.clone(), val.clone());
            } else if let Some(val) = self.global_symbol_table.get(var_name) {
                captured.insert(var_name.clone(), val.clone());
            }
        }

        let closure_val = ClosureValue {
            params: closure_data.params.clone(),
            instructions: closure_data.instructions.clone(),
            constants: closure_data.constants.clone(),
            captured_vars: captured,
        };

        self.set_temp(result_idx, Zval::new_closure(closure_val));
    }
}
```

**Step 2: Modify call_function to detect closure variables**

In `call_function()`, before the "User-defined function" lookup, add closure detection:

```rust
// Check if name is a variable holding a closure
let closure_val = self.current_frame.symbol_table.get(name).cloned()
    .or_else(|| self.global_symbol_table.get(name).cloned());

if let Some(ref zval) = closure_val {
    if let ZvalValue::Closure(closure_rc) = &zval.value {
        let closure = closure_rc.borrow();
        return self.call_closure(&closure, args, lineno);
    }
}
```

Add new method `call_closure`:

```rust
fn call_closure(&mut self, closure: &ClosureValue, args: Vec<Zval>, _lineno: u32) -> Result<Zval, RuntimeError> {
    let mut new_frame = ExecutionFrame::new();
    new_frame.instructions = closure.instructions.clone();
    new_frame.constants = closure.constants.clone();

    // Inject captured variables first
    for (name, val) in &closure.captured_vars {
        new_frame.symbol_table.insert(name.clone(), val.clone());
    }

    // Bind parameters (can override captured vars if same name)
    for (i, param_name) in closure.params.iter().enumerate() {
        if let Some(arg) = args.get(i) {
            new_frame.symbol_table.insert(param_name.clone(), arg.clone());
        }
    }

    let old_frame = std::mem::replace(&mut self.current_frame, new_frame);
    self.call_stack.push(old_frame);

    self.run()?;

    let return_value = self.current_frame.return_value.clone().unwrap_or_else(|| Zval::new_null());

    if let Some(caller_frame) = self.call_stack.pop() {
        self.current_frame = caller_frame;
    }

    Ok(return_value)
}
```

**Step 3: Add call_closure_zval helper for builtin callbacks**

This is used by `array_map`/`array_filter`/`array_reduce` to call a `Zval::Closure`:

```rust
fn call_closure_zval(&mut self, closure_zval: &Zval, args: Vec<Zval>, lineno: u32) -> Result<Zval, RuntimeError> {
    if let ZvalValue::Closure(closure_rc) = &closure_zval.value {
        let closure = closure_rc.borrow();
        self.call_closure(&closure, args, lineno)
    } else {
        Err(RuntimeError::new("Expected closure".to_string(), lineno))
    }
}
```

**Step 4: Verify it compiles**

Run: `cargo check`
Expected: Compiles

**Step 5: Commit**

```bash
git add src/zend/vm/vm.rs
git commit -m "feat: VM support for creating and calling closures"
```

---

### Task 8: Adapt array_map/array_filter/array_reduce for closures

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: Update array_map to accept closures**

Change the callback extraction in `array_map` handler from:

```rust
let func_name = match &args[0].value {
    ZvalValue::String(s) => s.borrow().val.clone(),
    _ => return Err(...),
};
```

To:

```rust
let callback = args[0].clone();
let is_closure = matches!(&callback.value, ZvalValue::Closure(_));
let func_name = if !is_closure {
    match &callback.value {
        ZvalValue::String(s) => Some(s.borrow().val.clone()),
        _ => return Err(RuntimeError::new(
            "array_map() expects parameter 1 to be a valid callback".to_string(),
            lineno
        )),
    }
} else {
    None
};
```

Then in the mapping loop, change `call_user_function` to:

```rust
let mapped_val = if is_closure {
    self.call_closure_zval(&callback, vec![val.clone()], lineno)?
} else {
    self.call_user_function(func_name.as_ref().unwrap(), vec![val.clone()])?
};
```

**Step 2: Apply same pattern to array_filter**

Same dual-path approach: check if callback is closure or string, call appropriately.

**Step 3: Apply same pattern to array_reduce**

Same dual-path approach.

**Step 4: Verify it compiles and existing tests pass**

Run: `cargo check && ./run_tests.sh`
Expected: All 50 tests still pass

**Step 5: Commit**

```bash
git add src/zend/vm/vm.rs
git commit -m "feat: array_map/filter/reduce accept closures as callbacks"
```

---

### Task 9: Test - basic anonymous function

**Files:**
- Create: `tests/fixtures/51_closure_basic.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
$double = function($x) {
    return $x * 2;
};

$greet = function($name) {
    return "Hello " . $name;
};

echo $double(5);
echo $greet("World");
```

Expected output: `10Hello World`

**Step 2: Add to test config**

Add line: `51_closure_basic.php:10Hello World`

**Step 3: Run test**

Run: `cargo run tests/fixtures/51_closure_basic.php`
Expected: `10Hello World`

Run: `./run_tests.sh`
Expected: 51/51 passing

**Step 4: Commit**

```bash
git add tests/fixtures/51_closure_basic.php tests/test_config.txt
git commit -m "test: basic anonymous function test"
```

---

### Task 10: Test - closure use() variable capture

**Files:**
- Create: `tests/fixtures/52_closure_use.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
$prefix = "Hello";
$separator = " ";

$greet = function($name) use ($prefix, $separator) {
    return $prefix . $separator . $name;
};

echo $greet("World");

// Verify value capture (not reference): changing $prefix after creation doesn't affect closure
$prefix = "Goodbye";
echo $greet("World");
```

Expected output: `Hello WorldHello World`

**Step 2: Add to test config**

Add line: `52_closure_use.php:Hello WorldHello World`

**Step 3: Run test**

Run: `cargo run tests/fixtures/52_closure_use.php`
Expected: `Hello WorldHello World`

Run: `./run_tests.sh`
Expected: 52/52 passing

**Step 4: Commit**

```bash
git add tests/fixtures/52_closure_use.php tests/test_config.txt
git commit -m "test: closure use() variable capture"
```

---

### Task 11: Test - arrow functions

**Files:**
- Create: `tests/fixtures/53_closure_arrow.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
$double = fn($x) => $x * 2;
echo $double(5);

$factor = 3;
$multiply = fn($x) => $x * $factor;
echo $multiply(4);

// Nested arrow function
$add = fn($a, $b) => $a + $b;
echo $add(10, 20);
```

Expected output: `101230`

**Step 2: Add to test config**

Add line: `53_closure_arrow.php:101230`

**Step 3: Run test**

Run: `cargo run tests/fixtures/53_closure_arrow.php`
Expected: `101230`

Run: `./run_tests.sh`
Expected: 53/53 passing

**Step 4: Commit**

```bash
git add tests/fixtures/53_closure_arrow.php tests/test_config.txt
git commit -m "test: arrow function support"
```

---

### Task 12: Test - closures as callbacks to builtins

**Files:**
- Create: `tests/fixtures/54_closure_callback.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
$numbers = [1, 2, 3, 4, 5];

// array_map with anonymous function
$doubled = array_map(function($x) { return $x * 2; }, $numbers);
echo array_sum($doubled);

// array_filter with arrow function
$evens = array_filter($numbers, fn($x) => $x % 2 == 0);
echo count($evens);

// array_reduce with anonymous function
$sum = array_reduce($numbers, function($carry, $item) { return $carry + $item; }, 0);
echo $sum;
```

Expected output: `30215`

**Step 2: Add to test config**

Add line: `54_closure_callback.php:30215`

**Step 3: Run test**

Run: `cargo run tests/fixtures/54_closure_callback.php`
Expected: `30215`

Run: `./run_tests.sh`
Expected: 54/54 passing

**Step 4: Commit**

```bash
git add tests/fixtures/54_closure_callback.php tests/test_config.txt
git commit -m "test: closures as callbacks to builtin functions"
```

---

### Task 13: Test - nested closures and higher-order functions

**Files:**
- Create: `tests/fixtures/55_closure_nested.php`
- Modify: `tests/test_config.txt`

**Step 1: Create test file**

```php
<?php
// Function returning a closure
function makeMultiplier($factor) {
    return function($x) use ($factor) {
        return $x * $factor;
    };
}

$triple = makeMultiplier(3);
echo $triple(5);

$double = makeMultiplier(2);
echo $double(7);

// Closure passed as argument to user function
function apply($fn, $value) {
    return $fn($value);
}

echo apply(fn($x) => $x + 100, 5);
```

Expected output: `1514105`

**Step 2: Add to test config**

Add line: `55_closure_nested.php:1514105`

**Step 3: Run test**

Run: `cargo run tests/fixtures/55_closure_nested.php`
Expected: `1514105`

Run: `./run_tests.sh`
Expected: 55/55 passing

**Step 4: Commit**

```bash
git add tests/fixtures/55_closure_nested.php tests/test_config.txt
git commit -m "test: nested closures and higher-order functions"
```

---

### Task 14: Update README and CLAUDE.md

**Files:**
- Modify: `README.md`
- Modify: `CLAUDE.md`

**Step 1: Update README**

- Update test count to 55/55
- Add closures to feature list under Functions section
- Add closure example to Examples section

**Step 2: Update CLAUDE.md**

- Remove "No anonymous functions/closures" from Known Limitations
- Add closure support to Fully Implemented section

**Step 3: Run final full test suite**

Run: `./run_tests.sh`
Expected: 55/55 passing (100%)

**Step 4: Commit**

```bash
git add README.md CLAUDE.md
git commit -m "docs: update documentation for closure support"
```
