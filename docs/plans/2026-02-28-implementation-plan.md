# RPHP 功能完善实施计划

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** 实现 break/continue 控制流、运行时错误行号信息、以及 5 个新的数组函数

**Architecture:**
- Phase 1: 在 AST/Compiler/VM 中添加行号跟踪，扩展错误类型
- Phase 2: 实现简单数组函数（array_sum, array_reverse）
- Phase 3: 实现 call_user_function 并添加回调支持的数组函数
- Phase 4: 添加 pass_two 架构并实现 break/continue

**Tech Stack:** Rust, 无外部依赖

---

## Phase 1: 运行时错误信息增强

### Task 1.1: 扩展 Instruction 添加行号字段

**Files:**
- Modify: `src/zend/compiler/opcode.rs`

**Step 1: 在 Instruction 结构体中添加 lineno 字段**

在 `src/zend/compiler/opcode.rs` 中找到 `Instruction` 结构体，添加 `lineno` 字段：

```rust
pub struct Instruction {
    pub opcode: Opcode,
    pub operand1: Option<Operand>,
    pub operand2: Option<Operand>,
    pub result: Option<Operand>,
    pub lineno: u32,  // 新增：源代码行号
}
```

**Step 2: 更新 Instruction 的 Default 实现**

如果存在 `Default` 实现，更新它：

```rust
impl Default for Instruction {
    fn default() -> Self {
        Self {
            opcode: Opcode::Nop,
            operand1: None,
            operand2: None,
            result: None,
            lineno: 0,
        }
    }
}
```

如果没有 Default 实现，需要在所有创建 Instruction 的地方添加 `lineno: 0`。

**Step 3: 编译项目确保无语法错误**

Run: `cargo build`
Expected: 编译失败，提示缺少 `lineno` 字段的初始化

**Step 4: 修复所有编译错误**

在整个 `src/zend/compiler/mod.rs` 中，找到所有创建 `Instruction` 的地方，添加 `lineno: 0` 或 `..Default::default()`。

使用 grep 查找：
```bash
cd src/zend/compiler
grep -n "Instruction {" mod.rs
```

对每个位置，确保添加了 `lineno` 字段或使用 `..Default::default()`。

**Step 5: 再次编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 6: Commit**

```bash
git add src/zend/compiler/opcode.rs src/zend/compiler/mod.rs
git commit -m "feat: add lineno field to Instruction struct"
```

---

### Task 1.2: 扩展 AST 节点添加行号字段

**Files:**
- Modify: `src/zend/ast/mod.rs`

**Step 1: 在 Statement 结构体中添加行号字段**

找到 `Statement` 结构体并添加：

```rust
pub struct Statement {
    pub kind: StatementKind,
    pub line: u32,
    pub column: u32,
}
```

**Step 2: 在 Expr 结构体中添加行号字段**

找到 `Expr` 结构体并添加：

```rust
pub struct Expr {
    pub kind: ExprKind,
    pub line: u32,
    pub column: u32,
}
```

**Step 3: 编译项目**

Run: `cargo build`
Expected: 编译失败，Parser 中所有创建 Statement/Expr 的地方报错

**Step 4: Commit AST 修改**

```bash
git add src/zend/ast/mod.rs
git commit -m "feat: add line/column fields to AST nodes"
```

---

### Task 1.3: 更新 Parser 传递行号信息

**Files:**
- Modify: `src/zend/parser/mod.rs`
- Modify: `src/zend/lexer/token.rs` (如果 Token 没有 line/column)

**Step 1: 确认 Token 有 line/column 字段**

检查 `src/zend/lexer/token.rs`，确认 `Token` 结构体有：

```rust
pub struct Token {
    pub token_type: TokenType,
    pub lexeme: String,
    pub line: u32,
    pub column: u32,
}
```

如果没有，需要先添加并修复 Lexer。

**Step 2: 修改 Parser 的 parse_statement 方法**

在所有创建 `Statement` 的地方，从当前 token 获取行号：

```rust
fn parse_statement(&mut self) -> Result<Statement, ParseError> {
    let line = self.current_token().line;
    let column = self.current_token().column;

    let kind = match self.current_token().token_type {
        TokenType::Echo => {
            self.advance();
            let exprs = self.parse_expression_list()?;
            StatementKind::Echo(exprs)
        }
        // ... 其他分支 ...
    };

    Ok(Statement { kind, line, column })
}
```

**Step 3: 修改 Parser 的 parse_expression 方法**

类似地，在所有创建 `Expr` 的地方添加行号：

```rust
fn parse_primary(&mut self) -> Result<Expr, ParseError> {
    let line = self.current_token().line;
    let column = self.current_token().column;

    let kind = match self.current_token().token_type {
        TokenType::IntLiteral => {
            let value = /* ... */;
            self.advance();
            ExprKind::Literal(Literal::Integer(value))
        }
        // ... 其他分支 ...
    };

    Ok(Expr { kind, line, column })
}
```

**Step 4: 修复所有 parse_* 方法**

需要修改的方法包括：
- `parse_expression`
- `parse_assignment`
- `parse_ternary`
- `parse_logical_or`
- `parse_logical_and`
- `parse_equality`
- `parse_comparison`
- `parse_concat`
- `parse_additive`
- `parse_multiplicative`
- `parse_unary`
- `parse_postfix`
- `parse_primary`

对每个方法，在创建 `Expr` 时添加 `line` 和 `column`。

**Step 5: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 6: 运行现有测试**

Run: `./run_tests.sh`
Expected: 所有 28 个测试通过

**Step 7: Commit**

```bash
git add src/zend/parser/mod.rs
git commit -m "feat: parser passes line/column info to AST nodes"
```

---

### Task 1.4: Compiler 跟踪当前行号

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: 在 Compiler 添加 current_line 字段**

```rust
pub struct Compiler {
    // ... 现有字段 ...
    current_line: u32,
}

impl Compiler {
    pub fn new() -> Self {
        Self {
            // ... 现有字段初始化 ...
            current_line: 1,
        }
    }
}
```

**Step 2: 修改 emit_instruction 方法**

```rust
fn emit_instruction(&mut self, mut instruction: Instruction) -> usize {
    if instruction.lineno == 0 {
        instruction.lineno = self.current_line;
    }
    let idx = self.instructions.len();
    self.instructions.push(instruction);
    idx
}
```

**Step 3: 在 compile_statement 中更新 current_line**

```rust
fn compile_statement(&mut self, stmt: &Statement) -> Result<(), CompileError> {
    self.current_line = stmt.line;

    match &stmt.kind {
        // ... 现有逻辑 ...
    }
}
```

**Step 4: 在 compile_expr 中更新 current_line**

```rust
fn compile_expr(&mut self, expr: &Expr) -> Result<usize, CompileError> {
    self.current_line = expr.line;

    match &expr.kind {
        // ... 现有逻辑 ...
    }
}
```

**Step 5: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 6: 运行测试**

Run: `./run_tests.sh`
Expected: 所有测试通过

**Step 7: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat: compiler tracks current line number in instructions"
```

---

### Task 1.5: 扩展 RuntimeError 支持行号

**Files:**
- Modify: `src/error/mod.rs`

**Step 1: 修改 RphpError 枚举**

将 `RuntimeError(String)` 改为结构体变体：

```rust
#[derive(Debug)]
pub enum RphpError {
    LexerError(String),

    ParseError {
        message: String,
        line: u32,
        column: u32,
    },

    CompileError(String),

    RuntimeError {
        message: String,
        line: u32,
        file: Option<String>,
    },
}
```

**Step 2: 更新 Display 实现**

```rust
impl std::fmt::Display for RphpError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            RphpError::LexerError(msg) => {
                write!(f, "Lexer error: {}", msg)
            }

            RphpError::ParseError { message, line, column } => {
                write!(f, "Parse error at line {}, column {}: {}", line, column, message)
            }

            RphpError::CompileError(msg) => {
                write!(f, "Compile error: {}", msg)
            }

            RphpError::RuntimeError { message, line, file } => {
                if let Some(file) = file {
                    write!(f, "Runtime error in {} at line {}: {}", file, line, message)
                } else {
                    write!(f, "Runtime error at line {}: {}", line, message)
                }
            }
        }
    }
}
```

**Step 3: 更新 std::error::Error 实现（如果有）**

确保 `source()` 方法也正确处理新的 RuntimeError 结构。

**Step 4: 编译查看错误**

Run: `cargo build`
Expected: 编译失败，VM 中所有返回 RuntimeError 的地方报错

**Step 5: Commit 错误类型修改**

```bash
git add src/error/mod.rs
git commit -m "feat: extend RuntimeError to include line number"
```

---

### Task 1.6: 更新 VM 使用新的 RuntimeError

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: 修复 execute 方法中的错误创建**

找到所有 `Err(RphpError::RuntimeError(...))` 并更新为新格式。

示例修改：

```rust
// 原来：
return Err(RphpError::RuntimeError("Division by zero".to_string()));

// 改为：
return Err(RphpError::RuntimeError {
    message: "Division by zero".to_string(),
    line: instruction.lineno,
    file: None,
});
```

**Step 2: 系统性修改所有错误点**

需要修改的典型错误场景：
- Division by zero (Div opcode)
- Undefined variable (LoadVar opcode)
- Invalid operands (算术操作)
- Array access on non-array (ArrayFetch)
- Property access on non-object (FetchProperty)
- Undefined function (DoFcall)
- Undefined class (NewObject)

使用 grep 找到所有位置：
```bash
cd src/zend/vm
grep -n "RuntimeError" vm.rs
```

**Step 3: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 4: 运行测试**

Run: `./run_tests.sh`
Expected: 所有 28 个测试通过

**Step 5: Commit**

```bash
git add src/zend/vm/vm.rs
git commit -m "feat: VM uses RuntimeError with line numbers"
```

---

### Task 1.7: 添加错误测试用例

**Files:**
- Create: `tests/fixtures/37_error_undefined_var.php`
- Create: `tests/fixtures/38_error_division_by_zero.php`
- Create: `tests/fixtures/39_error_non_array.php`
- Modify: `tests/test_config.txt`

**Step 1: 创建未定义变量测试**

Create `tests/fixtures/37_error_undefined_var.php`:

```php
<?php
echo $undefined_variable;
```

**Step 2: 创建除零错误测试**

Create `tests/fixtures/38_error_division_by_zero.php`:

```php
<?php
$x = 10;
$y = 0;
$z = $x / $y;
```

**Step 3: 创建非数组访问测试**

Create `tests/fixtures/39_error_non_array.php`:

```php
<?php
$x = 42;
echo $x[0];
```

**Step 4: 手动测试错误信息**

Run: `cargo run tests/fixtures/37_error_undefined_var.php 2>&1 | grep "line"`
Expected: 输出包含 "Runtime error at line 2"

Run: `cargo run tests/fixtures/38_error_division_by_zero.php 2>&1 | grep "line"`
Expected: 输出包含 "Runtime error at line 4"

Run: `cargo run tests/fixtures/39_error_non_array.php 2>&1 | grep "line"`
Expected: 输出包含 "Runtime error at line 3"

**Step 5: Commit 测试文件**

```bash
git add tests/fixtures/37_error_undefined_var.php
git add tests/fixtures/38_error_division_by_zero.php
git add tests/fixtures/39_error_non_array.php
git commit -m "test: add error message test cases"
```

---

## Phase 2: 简单数组函数实现

### Task 2.1: 实现 array_sum()

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: 添加 array_sum 实现**

在 `ZendVM` impl 块中添加：

```rust
fn builtin_array_sum(&self, args: Vec<Zval>) -> Result<Zval, RphpError> {
    if args.len() != 1 {
        return Err(RphpError::RuntimeError {
            message: "array_sum() expects exactly 1 parameter".to_string(),
            line: 0,
            file: None,
        });
    }

    let array = match &args[0].value {
        ZvalValue::Array(arr) => arr,
        _ => return Err(RphpError::RuntimeError {
            message: "array_sum() expects parameter 1 to be array".to_string(),
            line: 0,
            file: None,
        }),
    };

    let mut sum = 0i64;
    let mut has_float = false;
    let mut float_sum = 0.0f64;

    for (_, val) in &array.elements {
        match &val.value {
            ZvalValue::Long(n) => {
                if has_float {
                    float_sum += *n as f64;
                } else {
                    sum += n;
                }
            }
            ZvalValue::Double(f) => {
                if !has_float {
                    float_sum = sum as f64;
                    has_float = true;
                }
                float_sum += f;
            }
            ZvalValue::Bool(b) => {
                let val = if *b { 1 } else { 0 };
                if has_float {
                    float_sum += val as f64;
                } else {
                    sum += val;
                }
            }
            _ => {}
        }
    }

    if has_float {
        Ok(Zval::from_double(float_sum))
    } else {
        Ok(Zval::from_long(sum))
    }
}
```

**Step 2: 在 execute_builtin_function 中注册**

找到 `execute_builtin_function` 方法，在 match 语句中添加：

```rust
"array_sum" => self.builtin_array_sum(args),
```

**Step 3: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 4: 创建测试文件**

Create `tests/fixtures/29_array_sum.php`:

```php
<?php
$numbers = [1, 2, 3, 4, 5];
echo array_sum($numbers);
echo "\n";
$mixed = [1, 2.5, 3];
echo array_sum($mixed);
```

**Step 5: 更新 test_config.txt**

在 `tests/test_config.txt` 末尾添加：

```
29_array_sum.php:15\n6.5
```

**Step 6: 运行测试**

Run: `cargo run tests/fixtures/29_array_sum.php`
Expected: 输出 `15\n6.5`

Run: `./run_tests.sh`
Expected: 29/29 测试通过

**Step 7: Commit**

```bash
git add src/zend/vm/vm.rs tests/fixtures/29_array_sum.php tests/test_config.txt
git commit -m "feat: implement array_sum() builtin function"
```

---

### Task 2.2: 实现 array_reverse()

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: 添加 array_reverse 实现**

```rust
fn builtin_array_reverse(&self, args: Vec<Zval>) -> Result<Zval, RphpError> {
    if args.len() != 1 {
        return Err(RphpError::RuntimeError {
            message: "array_reverse() expects exactly 1 parameter".to_string(),
            line: 0,
            file: None,
        });
    }

    let array = match &args[0].value {
        ZvalValue::Array(arr) => arr,
        _ => return Err(RphpError::RuntimeError {
            message: "array_reverse() expects parameter 1 to be array".to_string(),
            line: 0,
            file: None,
        }),
    };

    let mut reversed = ZendArray::new();

    for (key, val) in array.elements.iter().rev() {
        reversed.elements.push((key.clone(), val.clone()));
    }

    if array.elements.iter().all(|(k, _)| matches!(k, ArrayKey::Index(_))) {
        reversed.elements = reversed.elements
            .into_iter()
            .enumerate()
            .map(|(i, (_, v))| (ArrayKey::Index(i), v))
            .collect();
        reversed.next_index = reversed.elements.len();
    }

    Ok(Zval::from_array(reversed))
}
```

**Step 2: 注册函数**

```rust
"array_reverse" => self.builtin_array_reverse(args),
```

**Step 3: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 4: 创建测试**

Create `tests/fixtures/30_array_reverse.php`:

```php
<?php
$arr = [1, 2, 3, 4, 5];
$reversed = array_reverse($arr);
echo $reversed[0];
echo "\n";
echo $reversed[4];
```

Update `tests/test_config.txt`:

```
30_array_reverse.php:5\n1
```

**Step 5: 运行测试**

Run: `cargo run tests/fixtures/30_array_reverse.php`
Expected: 输出 `5\n1`

Run: `./run_tests.sh`
Expected: 30/30 测试通过

**Step 6: Commit**

```bash
git add src/zend/vm/vm.rs tests/fixtures/30_array_reverse.php tests/test_config.txt
git commit -m "feat: implement array_reverse() builtin function"
```

---

## Phase 3: 回调支持的数组函数

### Task 3.1: 实现 call_user_function 辅助方法

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: 添加 call_user_function 方法**

在 `ZendVM` impl 块中添加：

```rust
fn call_user_function(
    &mut self,
    func_name: &str,
    args: Vec<Zval>
) -> Result<Zval, RphpError> {
    let func_entry = self.functions.get(func_name).cloned()
        .ok_or_else(|| RphpError::RuntimeError {
            message: format!("Call to undefined function {}", func_name),
            line: 0,
            file: None,
        })?;

    if args.len() != func_entry.params.len() {
        return Err(RphpError::RuntimeError {
            message: format!(
                "{}() expects exactly {} parameters, {} given",
                func_name, func_entry.params.len(), args.len()
            ),
            line: 0,
            file: None,
        });
    }

    let mut new_frame = ExecutionFrame::new(
        func_entry.instructions.clone(),
        func_entry.constants.clone(),
    );

    for (param_name, arg_val) in func_entry.params.iter().zip(args.iter()) {
        new_frame.symbol_table.insert(param_name.clone(), arg_val.clone());
    }

    self.call_stack.push(std::mem::replace(&mut self.current_frame, new_frame));

    let result = self.execute();

    let mut called_frame = self.call_stack.pop().unwrap();
    std::mem::swap(&mut self.current_frame, &mut called_frame);

    result?;
    Ok(called_frame.return_value.unwrap_or_else(Zval::null))
}
```

**Step 2: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 3: Commit**

```bash
git add src/zend/vm/vm.rs
git commit -m "feat: add call_user_function helper method"
```

---

### Task 3.2: 实现 array_map()

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: 添加 array_map 实现**

```rust
fn builtin_array_map(&mut self, args: Vec<Zval>) -> Result<Zval, RphpError> {
    if args.len() != 2 {
        return Err(RphpError::RuntimeError {
            message: "array_map() expects exactly 2 parameters".to_string(),
            line: 0,
            file: None,
        });
    }

    let func_name = match &args[0].value {
        ZvalValue::String(s) => s.value.clone(),
        _ => return Err(RphpError::RuntimeError {
            message: "array_map() expects parameter 1 to be a valid callback".to_string(),
            line: 0,
            file: None,
        }),
    };

    let array = match &args[1].value {
        ZvalValue::Array(arr) => arr,
        _ => return Err(RphpError::RuntimeError {
            message: "array_map() expects parameter 2 to be array".to_string(),
            line: 0,
            file: None,
        }),
    };

    if !self.functions.contains_key(&func_name) {
        return Err(RphpError::RuntimeError {
            message: format!("array_map(): callback function '{}' not found", func_name),
            line: 0,
            file: None,
        });
    }

    let mut result = ZendArray::new();

    for (key, val) in &array.elements {
        let mapped_val = self.call_user_function(&func_name, vec![val.clone()])?;
        result.elements.push((key.clone(), mapped_val));
    }

    result.next_index = array.next_index;

    Ok(Zval::from_array(result))
}
```

**Step 2: 注册函数**

```rust
"array_map" => self.builtin_array_map(args),
```

**Step 3: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 4: 创建测试**

Create `tests/fixtures/31_array_map.php`:

```php
<?php
function double($n) {
    return $n * 2;
}

$numbers = [1, 2, 3, 4, 5];
$doubled = array_map('double', $numbers);
echo $doubled[0];
echo "\n";
echo $doubled[4];
```

Update `tests/test_config.txt`:

```
31_array_map.php:2\n10
```

**Step 5: 运行测试**

Run: `cargo run tests/fixtures/31_array_map.php`
Expected: 输出 `2\n10`

Run: `./run_tests.sh`
Expected: 31/31 测试通过

**Step 6: Commit**

```bash
git add src/zend/vm/vm.rs tests/fixtures/31_array_map.php tests/test_config.txt
git commit -m "feat: implement array_map() with callback support"
```

---

### Task 3.3: 实现 array_filter()

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: 添加 array_filter 实现**

```rust
fn builtin_array_filter(&mut self, args: Vec<Zval>) -> Result<Zval, RphpError> {
    if args.is_empty() || args.len() > 2 {
        return Err(RphpError::RuntimeError {
            message: "array_filter() expects 1 or 2 parameters".to_string(),
            line: 0,
            file: None,
        });
    }

    let array = match &args[0].value {
        ZvalValue::Array(arr) => arr,
        _ => return Err(RphpError::RuntimeError {
            message: "array_filter() expects parameter 1 to be array".to_string(),
            line: 0,
            file: None,
        }),
    };

    let mut result = ZendArray::new();

    if args.len() == 1 {
        for (key, val) in &array.elements {
            if val.to_bool() {
                result.elements.push((key.clone(), val.clone()));
            }
        }
    } else {
        let func_name = match &args[1].value {
            ZvalValue::String(s) => s.value.clone(),
            _ => return Err(RphpError::RuntimeError {
                message: "array_filter() expects parameter 2 to be a valid callback".to_string(),
                line: 0,
                file: None,
            }),
        };

        if !self.functions.contains_key(&func_name) {
            return Err(RphpError::RuntimeError {
                message: format!("array_filter(): callback function '{}' not found", func_name),
                line: 0,
                file: None,
            });
        }

        for (key, val) in &array.elements {
            let filter_result = self.call_user_function(&func_name, vec![val.clone()])?;
            if filter_result.to_bool() {
                result.elements.push((key.clone(), val.clone()));
            }
        }
    }

    result.next_index = array.next_index;

    Ok(Zval::from_array(result))
}
```

**Step 2: 注册函数**

```rust
"array_filter" => self.builtin_array_filter(args),
```

**Step 3: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 4: 创建测试**

Create `tests/fixtures/32_array_filter.php`:

```php
<?php
function is_even($n) {
    return $n % 2 == 0;
}

$numbers = [1, 2, 3, 4, 5, 6];
$evens = array_filter($numbers, 'is_even');
echo count($evens);
```

Update `tests/test_config.txt`:

```
32_array_filter.php:3
```

**Step 5: 运行测试**

Run: `cargo run tests/fixtures/32_array_filter.php`
Expected: 输出 `3`

Run: `./run_tests.sh`
Expected: 32/32 测试通过

**Step 6: Commit**

```bash
git add src/zend/vm/vm.rs tests/fixtures/32_array_filter.php tests/test_config.txt
git commit -m "feat: implement array_filter() with optional callback"
```

---

### Task 3.4: 实现 array_reduce()

**Files:**
- Modify: `src/zend/vm/vm.rs`

**Step 1: 添加 array_reduce 实现**

```rust
fn builtin_array_reduce(&mut self, args: Vec<Zval>) -> Result<Zval, RphpError> {
    if args.len() < 2 || args.len() > 3 {
        return Err(RphpError::RuntimeError {
            message: "array_reduce() expects 2 or 3 parameters".to_string(),
            line: 0,
            file: None,
        });
    }

    let array = match &args[0].value {
        ZvalValue::Array(arr) => arr,
        _ => return Err(RphpError::RuntimeError {
            message: "array_reduce() expects parameter 1 to be array".to_string(),
            line: 0,
            file: None,
        }),
    };

    let func_name = match &args[1].value {
        ZvalValue::String(s) => s.value.clone(),
        _ => return Err(RphpError::RuntimeError {
            message: "array_reduce() expects parameter 2 to be a valid callback".to_string(),
            line: 0,
            file: None,
        }),
    };

    if !self.functions.contains_key(&func_name) {
        return Err(RphpError::RuntimeError {
            message: format!("array_reduce(): callback function '{}' not found", func_name),
            line: 0,
            file: None,
        });
    }

    let mut accumulator = if args.len() == 3 {
        args[2].clone()
    } else {
        Zval::null()
    };

    for (_, val) in &array.elements {
        accumulator = self.call_user_function(
            &func_name,
            vec![accumulator, val.clone()]
        )?;
    }

    Ok(accumulator)
}
```

**Step 2: 注册函数**

```rust
"array_reduce" => self.builtin_array_reduce(args),
```

**Step 3: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 4: 创建测试**

Create `tests/fixtures/33_array_reduce.php`:

```php
<?php
function add($carry, $item) {
    return $carry + $item;
}

$numbers = [1, 2, 3, 4, 5];
$sum = array_reduce($numbers, 'add', 0);
echo $sum;
```

Update `tests/test_config.txt`:

```
33_array_reduce.php:15
```

**Step 5: 运行测试**

Run: `cargo run tests/fixtures/33_array_reduce.php`
Expected: 输出 `15`

Run: `./run_tests.sh`
Expected: 33/33 测试通过

**Step 6: Commit**

```bash
git add src/zend/vm/vm.rs tests/fixtures/33_array_reduce.php tests/test_config.txt
git commit -m "feat: implement array_reduce() with callback"
```

---

## Phase 4: break/continue 实现

### Task 4.1: 添加 Brk 和 Cont 伪 Opcode

**Files:**
- Modify: `src/zend/compiler/opcode.rs`

**Step 1: 在 Opcode 枚举中添加 Brk 和 Cont**

```rust
pub enum Opcode {
    // ... 现有 opcodes ...

    // 伪 opcode（仅用于编译时）
    Brk,
    Cont,
}
```

**Step 2: 在 Instruction 中添加 brk_cont 相关字段**

```rust
pub struct Instruction {
    pub opcode: Opcode,
    pub operand1: Option<Operand>,
    pub operand2: Option<Operand>,
    pub result: Option<Operand>,
    pub lineno: u32,

    // 用于 Brk/Cont
    pub brk_cont_index: i32,
    pub nest_levels: usize,
}
```

**Step 3: 更新 Default 实现**

```rust
impl Default for Instruction {
    fn default() -> Self {
        Self {
            opcode: Opcode::Nop,
            operand1: None,
            operand2: None,
            result: None,
            lineno: 0,
            brk_cont_index: -1,
            nest_levels: 0,
        }
    }
}
```

**Step 4: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 5: Commit**

```bash
git add src/zend/compiler/opcode.rs
git commit -m "feat: add Brk and Cont pseudo opcodes"
```

---

### Task 4.2: 添加 BrkContElement 数据结构

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: 在 compiler/mod.rs 顶部添加 BrkContElement 结构体**

```rust
#[derive(Debug, Clone)]
pub struct BrkContElement {
    pub start: usize,
    pub cont: usize,
    pub brk: usize,
    pub parent: i32,
    pub is_switch: bool,
}
```

**Step 2: 在 Compiler 中添加字段**

```rust
pub struct Compiler {
    // ... 现有字段 ...

    // Break/Continue 支持
    brk_cont_array: Vec<BrkContElement>,
    current_brk_cont: i32,
}
```

**Step 3: 在 Compiler::new() 中初始化**

```rust
impl Compiler {
    pub fn new() -> Self {
        Self {
            // ... 现有字段 ...
            brk_cont_array: Vec::new(),
            current_brk_cont: -1,
        }
    }
}
```

**Step 4: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 5: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat: add BrkContElement and fields to Compiler"
```

---

### Task 4.3: 实现 begin_loop 和 end_loop

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: 添加 begin_loop 方法**

```rust
impl Compiler {
    fn begin_loop(&mut self) -> usize {
        let parent = self.current_brk_cont;
        let index = self.brk_cont_array.len();

        self.brk_cont_array.push(BrkContElement {
            start: self.instructions.len(),
            cont: 0,
            brk: 0,
            parent,
            is_switch: false,
        });

        self.current_brk_cont = index as i32;
        index
    }
}
```

**Step 2: 添加 end_loop 方法**

```rust
impl Compiler {
    fn end_loop(&mut self, loop_index: usize, cont_target: usize) {
        let brk_target = self.instructions.len();

        if let Some(element) = self.brk_cont_array.get_mut(loop_index) {
            element.cont = cont_target;
            element.brk = brk_target;
        }

        if loop_index < self.brk_cont_array.len() {
            self.current_brk_cont = self.brk_cont_array[loop_index].parent;
        }
    }
}
```

**Step 3: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 4: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat: implement begin_loop and end_loop methods"
```

---

### Task 4.4: 在 AST 中添加 Break 和 Continue

**Files:**
- Modify: `src/zend/ast/mod.rs`

**Step 1: 在 StatementKind 中添加变体**

```rust
pub enum StatementKind {
    // ... 现有变体 ...
    Break,
    Continue,
}
```

**Step 2: 编译验证**

Run: `cargo build`
Expected: 编译失败，Parser 需要处理这些新变体

**Step 3: Commit**

```bash
git add src/zend/ast/mod.rs
git commit -m "feat: add Break and Continue to StatementKind"
```

---

### Task 4.5: Parser 支持 break 和 continue

**Files:**
- Modify: `src/zend/parser/mod.rs`

**Step 1: 在 parse_statement 中添加 break/continue 解析**

```rust
fn parse_statement(&mut self) -> Result<Statement, ParseError> {
    let line = self.current_token().line;
    let column = self.current_token().column;

    let kind = match self.current_token().token_type {
        // ... 现有分支 ...

        TokenType::Break => {
            self.advance();
            self.expect(TokenType::Semicolon)?;
            StatementKind::Break
        }

        TokenType::Continue => {
            self.advance();
            self.expect(TokenType::Semicolon)?;
            StatementKind::Continue
        }

        // ... 其他分支 ...
    };

    Ok(Statement { kind, line, column })
}
```

**Step 2: 编译验证**

Run: `cargo build`
Expected: 编译失败，Compiler 需要处理新的语句类型

**Step 3: Commit**

```bash
git add src/zend/parser/mod.rs
git commit -m "feat: parser supports break and continue statements"
```

---

### Task 4.6: Compiler 编译 break 和 continue

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: 添加 compile_break 方法**

```rust
impl Compiler {
    fn compile_break(&mut self) -> Result<(), CompileError> {
        if self.current_brk_cont == -1 {
            return Err(CompileError::new(
                "'break' not in the 'loop' or 'switch' context".to_string()
            ));
        }

        self.emit_instruction(Instruction {
            opcode: Opcode::Brk,
            brk_cont_index: self.current_brk_cont,
            nest_levels: 1,
            lineno: self.current_line,
            ..Default::default()
        });

        Ok(())
    }
}
```

**Step 2: 添加 compile_continue 方法**

```rust
impl Compiler {
    fn compile_continue(&mut self) -> Result<(), CompileError> {
        if self.current_brk_cont == -1 {
            return Err(CompileError::new(
                "'continue' not in the 'loop' or 'switch' context".to_string()
            ));
        }

        self.emit_instruction(Instruction {
            opcode: Opcode::Cont,
            brk_cont_index: self.current_brk_cont,
            nest_levels: 1,
            lineno: self.current_line,
            ..Default::default()
        });

        Ok(())
    }
}
```

**Step 3: 在 compile_statement 中调用**

```rust
fn compile_statement(&mut self, stmt: &Statement) -> Result<(), CompileError> {
    self.current_line = stmt.line;

    match &stmt.kind {
        // ... 现有分支 ...

        StatementKind::Break => {
            self.compile_break()?;
        }

        StatementKind::Continue => {
            self.compile_continue()?;
        }

        // ... 其他分支 ...
    }

    Ok(())
}
```

**Step 4: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 5: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat: compiler supports break and continue statements"
```

---

### Task 4.7: 修改循环编译使用 begin_loop/end_loop

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: 修改 compile_while 使用 begin_loop/end_loop**

找到 `compile_while` 方法并修改：

```rust
fn compile_while(&mut self, condition: &Expr, body: &Statement) -> Result<(), CompileError> {
    let loop_index = self.begin_loop();

    let loop_start = self.instructions.len();

    // 编译条件
    self.compile_expr(condition)?;
    let cond_temp = self.allocate_temp();

    // 条件为假则跳出
    let jmpz_idx = self.instructions.len();
    self.emit_instruction(Instruction {
        opcode: Opcode::JmpZ,
        operand1: Some(Operand::Temp(cond_temp)),
        operand2: Some(Operand::JumpTarget(0)),  // 占位符
        ..Default::default()
    });

    // 编译循环体
    self.compile_statement(body)?;

    // 跳回循环开始
    self.emit_instruction(Instruction {
        opcode: Opcode::Jmp,
        operand1: Some(Operand::JumpTarget(loop_start)),
        ..Default::default()
    });

    // 回填跳转
    let loop_end = self.instructions.len();
    self.instructions[jmpz_idx].operand2 = Some(Operand::JumpTarget(loop_end));

    // 结束循环
    self.end_loop(loop_index, loop_start);

    Ok(())
}
```

**Step 2: 类似修改 compile_for**

如果有 for 循环编译，也进行类似修改。

**Step 3: 类似修改 compile_foreach**

如果有 foreach 循环编译，也进行类似修改。

**Step 4: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 5: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat: use begin_loop/end_loop in while compilation"
```

---

### Task 4.8: 实现 pass_two

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: 添加 pass_two 方法**

```rust
impl Compiler {
    pub fn pass_two(&mut self) -> Result<(), CompileError> {
        for i in 0..self.instructions.len() {
            let instruction = &self.instructions[i];

            match instruction.opcode {
                Opcode::Brk | Opcode::Cont => {
                    let target = self.get_brk_cont_target(
                        &instruction.opcode,
                        instruction.brk_cont_index,
                        instruction.nest_levels
                    )?;

                    self.instructions[i] = Instruction {
                        opcode: Opcode::Jmp,
                        operand1: Some(Operand::JumpTarget(target)),
                        lineno: instruction.lineno,
                        ..Default::default()
                    };
                }
                _ => {}
            }
        }

        Ok(())
    }
}
```

**Step 2: 添加 get_brk_cont_target 方法**

```rust
impl Compiler {
    fn get_brk_cont_target(
        &self,
        opcode: &Opcode,
        brk_cont_index: i32,
        mut nest_levels: usize
    ) -> Result<usize, CompileError> {
        let mut index = brk_cont_index as usize;

        while nest_levels > 1 {
            if let Some(element) = self.brk_cont_array.get(index) {
                if element.parent == -1 {
                    return Err(CompileError::new(
                        "Cannot break/continue that many levels".to_string()
                    ));
                }
                index = element.parent as usize;
                nest_levels -= 1;
            } else {
                return Err(CompileError::new("Invalid brk_cont_index".to_string()));
            }
        }

        if let Some(element) = self.brk_cont_array.get(index) {
            Ok(match opcode {
                Opcode::Brk => element.brk,
                Opcode::Cont => element.cont,
                _ => unreachable!()
            })
        } else {
            Err(CompileError::new("Invalid brk_cont_index".to_string()))
        }
    }
}
```

**Step 3: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 4: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat: implement pass_two for break/continue resolution"
```

---

### Task 4.9: 在 compile 入口调用 pass_two

**Files:**
- Modify: `src/zend/compiler/mod.rs`

**Step 1: 找到 compile 函数或 Compiler::compile 方法**

在最后添加 pass_two 调用：

```rust
pub fn compile(ast: Vec<Statement>) -> Result<CompiledCode, CompileError> {
    let mut compiler = Compiler::new();

    // Pass One: 生成初始字节码
    for stmt in ast {
        compiler.compile_statement(&stmt)?;
    }

    // Pass Two: 解析跳转
    compiler.pass_two()?;

    Ok(CompiledCode {
        instructions: compiler.instructions,
        constants: compiler.constants,
        functions: compiler.functions,
        classes: compiler.classes,
    })
}
```

**Step 2: 编译验证**

Run: `cargo build`
Expected: 编译成功

**Step 3: 运行现有测试**

Run: `./run_tests.sh`
Expected: 所有 33 个测试通过

**Step 4: Commit**

```bash
git add src/zend/compiler/mod.rs
git commit -m "feat: integrate pass_two into compilation pipeline"
```

---

### Task 4.10: 添加 break/continue 测试

**Files:**
- Create: `tests/fixtures/34_break_basic.php`
- Create: `tests/fixtures/35_continue_basic.php`
- Create: `tests/fixtures/36_break_nested.php`
- Modify: `tests/test_config.txt`

**Step 1: 创建基础 break 测试**

Create `tests/fixtures/34_break_basic.php`:

```php
<?php
$i = 0;
while (true) {
    $i = $i + 1;
    if ($i == 5) {
        break;
    }
}
echo $i;
```

**Step 2: 创建基础 continue 测试**

Create `tests/fixtures/35_continue_basic.php`:

```php
<?php
$sum = 0;
$i = 0;
while ($i < 10) {
    $i = $i + 1;
    if ($i % 2 == 0) {
        continue;
    }
    $sum = $sum + $i;
}
echo $sum;
```

**Step 3: 创建嵌套循环测试**

Create `tests/fixtures/36_break_nested.php`:

```php
<?php
$found = 0;
$i = 0;
while ($i < 5) {
    $j = 0;
    while ($j < 5) {
        if ($i == 2 && $j == 3) {
            $found = 1;
            break;
        }
        $j = $j + 1;
    }
    if ($found == 1) {
        break;
    }
    $i = $i + 1;
}
echo $i;
echo "\n";
echo $j;
```

**Step 4: 更新 test_config.txt**

```
34_break_basic.php:5
35_continue_basic.php:25
36_break_nested.php:2\n3
```

**Step 5: 运行测试**

Run: `cargo run tests/fixtures/34_break_basic.php`
Expected: 输出 `5`

Run: `cargo run tests/fixtures/35_continue_basic.php`
Expected: 输出 `25`

Run: `cargo run tests/fixtures/36_break_nested.php`
Expected: 输出 `2\n3`

Run: `./run_tests.sh`
Expected: 36/36 测试通过

**Step 6: Commit**

```bash
git add tests/fixtures/34_break_basic.php tests/fixtures/35_continue_basic.php tests/fixtures/36_break_nested.php tests/test_config.txt
git commit -m "test: add break and continue test cases"
```

---

## 最终验证

### Task 5.1: 运行完整测试套件

**Step 1: 运行所有测试**

Run: `./run_tests.sh`
Expected: 36/36 测试全部通过

**Step 2: 手动测试错误信息**

Run: `cargo run tests/fixtures/37_error_undefined_var.php 2>&1`
Expected: 看到 "Runtime error at line 2: Undefined variable"

**Step 3: 测试新的数组函数**

创建临时测试文件验证所有 5 个新数组函数工作正常。

**Step 4: 检查代码质量**

Run: `cargo clippy`
Expected: 无警告或只有少量可忽略的警告

Run: `cargo fmt --check`
Expected: 代码格式正确

**Step 5: 生成最终报告**

创建一个简单的报告文档，总结实现的功能：
- 运行时错误增强：✅
- 5 个数组函数：✅
- break/continue：✅
- 测试覆盖：36/36 ✅

---

## 总结

**实现内容**：
1. ✅ 运行时错误信息增强（行号定位）
2. ✅ 5 个新的数组函数（array_sum, array_reverse, array_map, array_filter, array_reduce）
3. ✅ break/continue 控制流（基于多 pass 架构）
4. ✅ 11 个新测试用例（3 个错误测试 + 5 个数组函数测试 + 3 个 break/continue 测试）

**代码统计**：
- 修改文件：约 8 个
- 新增测试：11 个
- 代码增量：约 600-800 行

**测试覆盖**：
- 从 28 个测试增加到 36 个测试（不包括错误测试）
- 100% 通过率

**架构改进**：
- 多 pass 编译架构
- 完整的行号跟踪
- 回调函数支持基础设施
