# RPHP 功能完善设计方案

**日期**: 2026-02-28
**版本**: v1.0
**状态**: 设计阶段

## 概述

本设计文档涵盖 RPHP 项目的三个主要功能增强：

1. **break/continue 跳转逻辑实现**（基于多 Pass 架构）
2. **运行时错误信息增强**（添加行号定位）
3. **数组函数扩展**（新增 5 个核心数组函数）

这些增强将显著提升 RPHP 的功能完整性、可调试性和实用性。

---

## 第一部分：break/continue 实现

### 1.1 设计目标

实现 PHP 的 `break` 和 `continue` 语句，用于循环控制：
- `break`：立即跳出当前循环
- `continue`：跳过当前迭代，继续下一次迭代

**实现范围**：
- ✅ 基础实现：支持单层循环的 `break;` 和 `continue;`
- ✅ 嵌套循环：通过循环上下文栈支持多层嵌套
- ❌ 带参数的 break/continue（如 `break 2;`）：留待后续实现

### 1.2 架构选择：多 Pass 编译

**选择理由**：
- 与 Zend Engine 保持一致（PHP 官方实现）
- 为未来的编译优化（常量折叠、死代码消除等）打好基础
- 清晰分离编译阶段职责

**编译流程**：
```
源代码 → Pass One (AST → 字节码) → Pass Two (解析跳转) → 可执行字节码
```

### 1.3 PHP 官方实现分析

通过分析 php-src 代码，我们了解到：

1. **伪 Opcode**：`ZEND_BRK` (254) 和 `ZEND_CONT` (255) 是编译时专用的伪 opcode
2. **编译时数据结构**：`zend_brk_cont_element` 存储循环的跳转信息
3. **Pass Two 转换**：在 pass_two 阶段，伪 opcode 被替换为真实的 `ZEND_JMP`
4. **嵌套支持**：通过 `parent` 链支持多层嵌套循环

### 1.4 数据结构设计

#### BrkContElement

```rust
/// 循环/switch 的 break/continue 跳转信息
#[derive(Debug, Clone)]
pub struct BrkContElement {
    pub start: usize,       // 循环开始位置（用于 live range 分析）
    pub cont: usize,        // continue 跳转目标（循环条件判断位置）
    pub brk: usize,         // break 跳转目标（循环结束位置）
    pub parent: i32,        // 父循环索引（-1 表示无父循环）
    pub is_switch: bool,    // 是否是 switch 语句（暂时未用）
}
```

#### Compiler 扩展

```rust
pub struct Compiler {
    // ... 现有字段 ...

    // Break/Continue 支持
    brk_cont_array: Vec<BrkContElement>,  // 所有循环的跳转信息
    current_brk_cont: i32,                // 当前循环索引（-1 表示不在循环中）
}
```

#### Opcode 扩展

```rust
pub enum Opcode {
    // ... 现有 opcodes ...

    // 伪 opcode（仅用于编译时，pass_two 会转换为 Jmp）
    Brk,    // break 语句
    Cont,   // continue 语句
}
```

#### Instruction 扩展

```rust
pub struct Instruction {
    pub opcode: Opcode,
    pub operand1: Option<Operand>,
    pub operand2: Option<Operand>,
    pub result: Option<Operand>,

    // 用于 Brk/Cont
    pub brk_cont_index: i32,    // 对应的 brk_cont_array 索引
    pub nest_levels: usize,      // 嵌套层数（如 break 2，基础实现固定为 1）
}
```

### 1.5 编译流程详解

#### 步骤 1：进入循环

```rust
impl Compiler {
    fn begin_loop(&mut self) -> usize {
        let parent = self.current_brk_cont;
        let index = self.brk_cont_array.len();

        self.brk_cont_array.push(BrkContElement {
            start: self.instructions.len(),
            cont: 0,  // 稍后回填
            brk: 0,   // 稍后回填
            parent,
            is_switch: false,
        });

        self.current_brk_cont = index as i32;
        index
    }
}
```

**说明**：
- 创建新的 `BrkContElement` 并加入数组
- 保存父循环索引，支持嵌套
- 更新 `current_brk_cont` 为当前循环索引

#### 步骤 2：编译 break/continue

```rust
impl Compiler {
    fn compile_break(&mut self) -> Result<(), CompileError> {
        if self.current_brk_cont == -1 {
            return Err(CompileError::new(
                "'break' not in the 'loop' or 'switch' context"
            ));
        }

        self.emit_instruction(Instruction {
            opcode: Opcode::Brk,
            brk_cont_index: self.current_brk_cont,
            nest_levels: 1,  // 基础实现固定为 1
            ..Default::default()
        });

        Ok(())
    }

    fn compile_continue(&mut self) -> Result<(), CompileError> {
        if self.current_brk_cont == -1 {
            return Err(CompileError::new(
                "'continue' not in the 'loop' or 'switch' context"
            ));
        }

        self.emit_instruction(Instruction {
            opcode: Opcode::Cont,
            brk_cont_index: self.current_brk_cont,
            nest_levels: 1,
            ..Default::default()
        });

        Ok(())
    }
}
```

**说明**：
- 检查是否在循环上下文中
- 生成伪 opcode（`Brk` 或 `Cont`）
- 记录当前循环索引和嵌套层数

#### 步骤 3：离开循环

```rust
impl Compiler {
    fn end_loop(&mut self, loop_index: usize, cont_target: usize) {
        let brk_target = self.instructions.len();

        if let Some(element) = self.brk_cont_array.get_mut(loop_index) {
            element.cont = cont_target;  // 回填 continue 目标
            element.brk = brk_target;     // 回填 break 目标
        }

        // 恢复父循环上下文
        if loop_index < self.brk_cont_array.len() {
            self.current_brk_cont = self.brk_cont_array[loop_index].parent;
        }
    }
}
```

**说明**：
- 回填 `cont` 和 `brk` 跳转地址
- 恢复父循环上下文

#### 步骤 4：Pass Two 转换

```rust
impl Compiler {
    /// Pass Two: 解析跳转地址，将伪 opcode 转换为真实 opcode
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

                    // 替换为 Jmp 指令
                    self.instructions[i] = Instruction {
                        opcode: Opcode::Jmp,
                        operand1: Some(Operand::JumpTarget(target)),
                        ..Default::default()
                    };
                }
                _ => {}
            }
        }

        Ok(())
    }

    fn get_brk_cont_target(
        &self,
        opcode: &Opcode,
        brk_cont_index: i32,
        mut nest_levels: usize
    ) -> Result<usize, CompileError> {
        let mut index = brk_cont_index as usize;

        // 遍历父链，找到目标循环
        while nest_levels > 1 {
            if let Some(element) = self.brk_cont_array.get(index) {
                if element.parent == -1 {
                    return Err(CompileError::new(
                        "Cannot break/continue that many levels"
                    ));
                }
                index = element.parent as usize;
                nest_levels -= 1;
            } else {
                return Err(CompileError::new("Invalid brk_cont_index"));
            }
        }

        // 返回目标地址
        if let Some(element) = self.brk_cont_array.get(index) {
            Ok(match opcode {
                Opcode::Brk => element.brk,
                Opcode::Cont => element.cont,
                _ => unreachable!()
            })
        } else {
            Err(CompileError::new("Invalid brk_cont_index"))
        }
    }
}
```

**说明**：
- 遍历所有指令，查找 `Brk` 和 `Cont`
- 根据 `brk_cont_index` 和 `nest_levels` 计算真实跳转地址
- 将伪 opcode 替换为 `Jmp`

### 1.6 循环编译示例

以 `while` 循环为例：

```rust
fn compile_while(&mut self, condition: &Expr, body: &Statement)
    -> Result<(), CompileError> {

    // 开始循环
    let loop_index = self.begin_loop();

    let loop_start = self.instructions.len();

    // 编译条件
    self.compile_expr(condition)?;
    let cond_temp = self.allocate_temp();

    // 条件为假则跳出循环（占位符）
    let jmpz_placeholder = self.instructions.len();
    self.emit_jmpz(cond_temp, 0);  // 0 是占位符

    // 编译循环体
    self.compile_statement(body)?;

    // 跳回循环开始
    self.emit_jmp(loop_start);

    // 回填条件跳转和结束循环
    let loop_end = self.instructions.len();
    self.instructions[jmpz_placeholder].operand1 =
        Some(Operand::JumpTarget(loop_end));

    // 结束循环，cont_target 是 loop_start（continue 跳到条件判断）
    self.end_loop(loop_index, loop_start);

    Ok(())
}
```

**循环结构**：
```
loop_start:
    evaluate condition
    JmpZ loop_end        ; 条件为假则跳出
    ... loop body ...
    [可能有 Brk/Cont]
    Jmp loop_start       ; 跳回条件判断
loop_end:
```

**cont 和 brk 目标**：
- `cont` → `loop_start`（重新判断条件）
- `brk` → `loop_end`（跳出循环）

### 1.7 调用 Pass Two

在编译入口修改：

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

### 1.8 测试用例

#### 测试 1：基础 break

```php
<?php
// tests/fixtures/34_break_basic.php
$i = 0;
while (true) {
    $i = $i + 1;
    if ($i == 5) {
        break;
    }
}
echo $i;  // 输出: 5
```

#### 测试 2：基础 continue

```php
<?php
// tests/fixtures/35_continue_basic.php
$sum = 0;
$i = 0;
while ($i < 10) {
    $i = $i + 1;
    if ($i % 2 == 0) {
        continue;
    }
    $sum = $sum + $i;
}
echo $sum;  // 输出: 25 (1+3+5+7+9)
```

#### 测试 3：嵌套循环

```php
<?php
// tests/fixtures/36_break_nested.php
$found = 0;
$i = 0;
while ($i < 5) {
    $j = 0;
    while ($j < 5) {
        if ($i == 2 && $j == 3) {
            $found = 1;
            break;  // 只跳出内层循环
        }
        $j = $j + 1;
    }
    if ($found == 1) {
        break;  // 跳出外层循环
    }
    $i = $i + 1;
}
echo $i;  // 输出: 2
echo "\n";
echo $j;  // 输出: 3
```

### 1.9 实现清单

**文件修改**：
- `src/zend/compiler/mod.rs`：添加 `BrkContElement`、`begin_loop`、`end_loop`、`pass_two`
- `src/zend/compiler/opcode.rs`：添加 `Opcode::Brk` 和 `Opcode::Cont`
- `src/zend/ast/mod.rs`：添加 `StatementKind::Break` 和 `StatementKind::Continue`
- `src/zend/parser/mod.rs`：实现 `parse_break` 和 `parse_continue`
- `src/zend/lexer/mod.rs`：确认已支持 `break` 和 `continue` 关键字（已存在）

**测试文件**：
- `tests/fixtures/34_break_basic.php`
- `tests/fixtures/35_continue_basic.php`
- `tests/fixtures/36_break_nested.php`

---

## 第二部分：运行时错误信息增强

### 2.1 设计目标

让运行时错误显示清晰的行号信息，便于调试：

```
Runtime error at line 15: Undefined variable $x
Runtime error at line 23: Division by zero
Runtime error at line 42: Cannot access property of non-object
```

### 2.2 核心思路

在字节码中存储**源代码行号映射**（Source Line Mapping），让每条指令都知道它对应源代码的哪一行。

**关键点**：
- 编译时：在 AST → 字节码时，将行号信息嵌入每条指令
- 运行时：VM 执行指令时，从指令中获取行号，报错时附带行号

### 2.3 数据结构设计

#### 扩展 Instruction

```rust
// src/zend/compiler/opcode.rs
pub struct Instruction {
    pub opcode: Opcode,
    pub operand1: Option<Operand>,
    pub operand2: Option<Operand>,
    pub result: Option<Operand>,
    pub brk_cont_index: i32,
    pub nest_levels: usize,

    // 新增：源代码行号
    pub lineno: u32,  // 这条指令对应的源代码行号
}

impl Default for Instruction {
    fn default() -> Self {
        Self {
            opcode: Opcode::Nop,
            operand1: None,
            operand2: None,
            result: None,
            brk_cont_index: -1,
            nest_levels: 0,
            lineno: 0,  // 0 表示未设置
        }
    }
}
```

#### 扩展 AST 节点

```rust
// src/zend/ast/mod.rs
pub struct Statement {
    pub kind: StatementKind,
    pub line: u32,      // 新增：语句所在行号
    pub column: u32,    // 可选：列号（用于更精确的错误）
}

pub struct Expr {
    pub kind: ExprKind,
    pub line: u32,      // 新增：表达式所在行号
    pub column: u32,
}
```

**注意**：Parser 在构建 AST 时需要从 Token 中获取行号并传递给 AST 节点。

### 2.4 Compiler 修改

#### 添加当前行号跟踪

```rust
pub struct Compiler {
    // ... 现有字段 ...
    current_line: u32,  // 当前正在编译的行号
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

#### 编译时记录行号

```rust
impl Compiler {
    fn emit_instruction(&mut self, mut instruction: Instruction) {
        // 如果指令没有设置行号，使用当前行号
        if instruction.lineno == 0 {
            instruction.lineno = self.current_line;
        }
        self.instructions.push(instruction);
    }

    fn compile_statement(&mut self, stmt: &Statement) -> Result<(), CompileError> {
        // 更新当前行号
        self.current_line = stmt.line;

        match &stmt.kind {
            StatementKind::Echo(exprs) => {
                for expr in exprs {
                    self.compile_expr(expr)?;
                    let temp = self.allocate_temp();
                    self.emit_instruction(Instruction {
                        opcode: Opcode::Echo,
                        operand1: Some(Operand::Temp(temp)),
                        lineno: expr.line,  // 使用表达式的行号
                        ..Default::default()
                    });
                }
            }

            StatementKind::If { condition, then_branch, else_branch } => {
                self.compile_expr(condition)?;
                // ... 编译 if 语句 ...
            }

            // ... 其他语句类型 ...
        }
        Ok(())
    }

    fn compile_expr(&mut self, expr: &Expr) -> Result<(), CompileError> {
        // 更新当前行号（表达式可能跨多行）
        self.current_line = expr.line;

        match &expr.kind {
            ExprKind::Binary { op, left, right } => {
                self.compile_expr(left)?;
                self.compile_expr(right)?;

                let opcode = match op {
                    BinaryOp::Add => Opcode::Add,
                    BinaryOp::Sub => Opcode::Sub,
                    BinaryOp::Mul => Opcode::Mul,
                    BinaryOp::Div => Opcode::Div,
                    // ...
                };

                self.emit_instruction(Instruction {
                    opcode,
                    lineno: expr.line,
                    ..Default::default()
                });
            }

            // ... 其他表达式类型 ...
        }
        Ok(())
    }
}
```

### 2.5 Parser 修改

Parser 需要在构建 AST 时传递行号：

```rust
// src/zend/parser/mod.rs
impl Parser {
    fn parse_statement(&mut self) -> Result<Statement, ParseError> {
        let token = self.current_token();
        let line = token.line;
        let column = token.column;

        let kind = match token.token_type {
            TokenType::Echo => {
                self.advance();
                let exprs = self.parse_expression_list()?;
                StatementKind::Echo(exprs)
            }

            TokenType::If => {
                self.advance();
                // ... 解析 if 语句 ...
            }

            // ... 其他语句类型 ...
        };

        Ok(Statement { kind, line, column })
    }

    fn parse_expression(&mut self) -> Result<Expr, ParseError> {
        let token = self.current_token();
        let line = token.line;
        let column = token.column;

        // ... 解析表达式 ...

        Ok(Expr { kind, line, column })
    }
}
```

### 2.6 错误类型扩展

```rust
// src/error/mod.rs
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
        line: u32,              // 错误发生的行号
        file: Option<String>,   // 文件名（可选）
    },
}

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

### 2.7 VM 修改

在执行指令时获取行号并在错误时使用：

```rust
// src/zend/vm/vm.rs
impl ZendVM {
    pub fn execute(&mut self) -> Result<(), RphpError> {
        while self.current_frame.pc < self.current_frame.instructions.len() {
            let instruction = &self.current_frame.instructions[self.current_frame.pc];
            let lineno = instruction.lineno;

            match instruction.opcode {
                Opcode::Add => {
                    let right = self.current_frame.temp_vars.pop().unwrap();
                    let left = self.current_frame.temp_vars.pop().unwrap();

                    // 类型检查
                    if !left.is_numeric() || !right.is_numeric() {
                        return Err(RphpError::RuntimeError {
                            message: "Invalid operands for addition".to_string(),
                            line: lineno,
                            file: None,
                        });
                    }

                    // ... 执行加法 ...
                }

                Opcode::Div => {
                    let right = self.current_frame.temp_vars.pop().unwrap();
                    let left = self.current_frame.temp_vars.pop().unwrap();

                    let right_val = right.to_long();

                    // 除零检查
                    if right_val == 0 {
                        return Err(RphpError::RuntimeError {
                            message: "Division by zero".to_string(),
                            line: lineno,
                            file: None,
                        });
                    }

                    // ... 执行除法 ...
                }

                Opcode::LoadVar => {
                    let var_name = if let Some(Operand::Constant(idx)) = instruction.operand1 {
                        match &self.constants[idx].value {
                            ZvalValue::String(s) => s.value.clone(),
                            _ => return Err(RphpError::RuntimeError {
                                message: "Invalid variable name".to_string(),
                                line: lineno,
                                file: None,
                            }),
                        }
                    } else {
                        return Err(RphpError::RuntimeError {
                            message: "Invalid LoadVar operand".to_string(),
                            line: lineno,
                            file: None,
                        });
                    };

                    // 未定义变量检查
                    if !self.current_frame.symbol_table.contains_key(&var_name)
                       && !self.global_symbol_table.contains_key(&var_name) {
                        return Err(RphpError::RuntimeError {
                            message: format!("Undefined variable ${}", var_name),
                            line: lineno,
                            file: None,
                        });
                    }

                    // ... 加载变量 ...
                }

                Opcode::ArrayFetch => {
                    // ... 数组访问 ...

                    // 如果不是数组
                    if !matches!(array.value, ZvalValue::Array(_)) {
                        return Err(RphpError::RuntimeError {
                            message: "Cannot use a non-array as array".to_string(),
                            line: lineno,
                            file: None,
                        });
                    }

                    // 数组越界
                    // ...
                }

                Opcode::FetchProperty => {
                    // ... 属性访问 ...

                    if !matches!(object.value, ZvalValue::Object(_)) {
                        return Err(RphpError::RuntimeError {
                            message: "Attempt to read property on non-object".to_string(),
                            line: lineno,
                            file: None,
                        });
                    }
                }

                // ... 其他 opcodes ...
            }

            self.current_frame.pc += 1;
        }

        Ok(())
    }
}
```

### 2.8 错误优先级

**高优先级**（必须实现）：
- ✅ 未定义变量：`Undefined variable $x`
- ✅ 除零错误：`Division by zero`
- ✅ 数组访问错误：`Cannot use a non-array as array`
- ✅ 对象属性访问错误：`Attempt to read property on non-object`
- ✅ 函数未定义：`Call to undefined function foo`

**中优先级**（建议实现）：
- ⚠️ 类型错误：`Invalid operands for addition`
- ⚠️ 参数数量不匹配：`foo() expects 2 parameters, 1 given`

**低优先级**（可选）：
- 💡 内存错误
- 💡 内部 VM 错误

### 2.9 调试功能

添加调试工具，可以打印字节码和行号的映射：

```rust
impl Compiler {
    pub fn dump_instructions_with_lines(&self) {
        println!("Bytecode with line numbers:");
        println!("{:=>60}", "");
        for (i, inst) in self.instructions.iter().enumerate() {
            println!("{:04} [Line {:3}] {:?}", i, inst.lineno, inst.opcode);
        }
        println!("{:=>60}", "");
    }
}
```

使用示例：
```bash
RPHP_DEBUG=1 cargo run test.php
```

### 2.10 测试用例

#### 测试 1：未定义变量

```php
<?php
// tests/fixtures/37_error_undefined_var.php
echo $undefined_variable;
```

期望输出：
```
Runtime error at line 2: Undefined variable $undefined_variable
```

#### 测试 2：除零错误

```php
<?php
// tests/fixtures/38_error_division_by_zero.php
$x = 10;
$y = 0;
$z = $x / $y;
```

期望输出：
```
Runtime error at line 4: Division by zero
```

#### 测试 3：非数组访问

```php
<?php
// tests/fixtures/39_error_non_array.php
$x = 42;
echo $x[0];
```

期望输出：
```
Runtime error at line 3: Cannot use a non-array as array
```

### 2.11 实现清单

**文件修改**：
- `src/zend/compiler/opcode.rs`：`Instruction` 添加 `lineno` 字段
- `src/zend/compiler/mod.rs`：添加 `current_line`，修改 `emit_instruction`
- `src/zend/ast/mod.rs`：`Statement` 和 `Expr` 添加 `line`、`column` 字段
- `src/zend/parser/mod.rs`：在构建 AST 时传递行号
- `src/error/mod.rs`：扩展 `RuntimeError` 支持行号
- `src/zend/vm/vm.rs`：在所有错误点添加行号信息

**测试文件**：
- `tests/fixtures/37_error_undefined_var.php`
- `tests/fixtures/38_error_division_by_zero.php`
- `tests/fixtures/39_error_non_array.php`

---

## 第三部分：数组函数扩展

### 3.1 设计目标

添加 5 个核心数组函数来扩充标准库：

1. `array_map($callback, $array)` - 对数组每个元素应用回调
2. `array_filter($array, $callback)` - 过滤数组元素
3. `array_reduce($array, $callback, $initial)` - 归约数组为单个值
4. `array_sum($array)` - 数组求和
5. `array_reverse($array)` - 反转数组

### 3.2 实现挑战：回调函数支持

`array_map`、`array_filter`、`array_reduce` 需要接受**回调函数**作为参数。

**问题**：目前 rphp 还不支持函数作为一等公民（first-class functions）或闭包。

**解决方案**（分阶段）：

**阶段 1（当前实现）**：
- 只支持**函数名字符串**作为回调
- 例如：`array_map('double', $array)`
- VM 根据字符串查找函数并调用
- 优点：实现简单，快速可用
- 缺点：不支持匿名函数和闭包

**阶段 2（未来扩展）**：
- 实现函数引用类型（Callable）
- 支持匿名函数：`array_map(function($x) { return $x * 2; }, $array)`
- 支持闭包：捕获外部变量
- 需要扩展类型系统和编译器

### 3.3 函数详细设计

#### 3.3.1 array_sum() - 数组求和

**签名**：
```php
array_sum(array $array): int|float
```

**行为**：
- 对数组中的所有数值元素求和
- 自动处理整数和浮点数混合
- 布尔值：`true` = 1，`false` = 0
- 非数值类型被忽略

**实现**：

```rust
fn builtin_array_sum(&mut self, args: Vec<Zval>) -> Result<Zval, RphpError> {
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
            _ => {} // 忽略非数值类型
        }
    }

    if has_float {
        Ok(Zval::from_double(float_sum))
    } else {
        Ok(Zval::from_long(sum))
    }
}
```

**测试用例**：
```php
<?php
$numbers = [1, 2, 3, 4, 5];
echo array_sum($numbers);  // 15

$mixed = [1, 2.5, 3];
echo array_sum($mixed);  // 6.5
```

#### 3.3.2 array_reverse() - 反转数组

**签名**：
```php
array_reverse(array $array): array
```

**行为**：
- 反转数组元素顺序
- 数字索引数组：重新索引（0, 1, 2, ...）
- 关联数组：保持键名

**实现**：

```rust
fn builtin_array_reverse(&mut self, args: Vec<Zval>) -> Result<Zval, RphpError> {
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

    // 反转元素顺序
    for (key, val) in array.elements.iter().rev() {
        reversed.elements.push((key.clone(), val.clone()));
    }

    // 对于纯数字索引数组，重新索引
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

**测试用例**：
```php
<?php
$arr = [1, 2, 3, 4, 5];
$reversed = array_reverse($arr);
echo $reversed[0];  // 5
echo $reversed[4];  // 1
```

#### 3.3.3 array_map() - 映射数组

**签名**：
```php
array_map(string $callback, array $array): array
```

**行为**：
- 对数组每个元素应用回调函数
- 返回新数组，原数组不变
- 保持数组键名

**实现**：

```rust
fn builtin_array_map(&mut self, args: Vec<Zval>) -> Result<Zval, RphpError> {
    if args.len() != 2 {
        return Err(RphpError::RuntimeError {
            message: "array_map() expects exactly 2 parameters".to_string(),
            line: 0,
            file: None,
        });
    }

    // 第一个参数是函数名（字符串）
    let func_name = match &args[0].value {
        ZvalValue::String(s) => s.value.clone(),
        _ => return Err(RphpError::RuntimeError {
            message: "array_map() expects parameter 1 to be a valid callback".to_string(),
            line: 0,
            file: None,
        }),
    };

    // 第二个参数是数组
    let array = match &args[1].value {
        ZvalValue::Array(arr) => arr,
        _ => return Err(RphpError::RuntimeError {
            message: "array_map() expects parameter 2 to be array".to_string(),
            line: 0,
            file: None,
        }),
    };

    // 检查函数是否存在
    if !self.functions.contains_key(&func_name) {
        return Err(RphpError::RuntimeError {
            message: format!("array_map(): callback function '{}' not found", func_name),
            line: 0,
            file: None,
        });
    }

    let mut result = ZendArray::new();

    // 对每个元素调用回调函数
    for (key, val) in &array.elements {
        let mapped_val = self.call_user_function(&func_name, vec![val.clone()])?;
        result.elements.push((key.clone(), mapped_val));
    }

    result.next_index = array.next_index;

    Ok(Zval::from_array(result))
}
```

**测试用例**：
```php
<?php
function double($n) {
    return $n * 2;
}

$numbers = [1, 2, 3, 4, 5];
$doubled = array_map('double', $numbers);
echo $doubled[0];  // 2
echo $doubled[4];  // 10
```

#### 3.3.4 array_filter() - 过滤数组

**签名**：
```php
array_filter(array $array, ?string $callback = null): array
```

**行为**：
- 使用回调函数过滤数组元素
- 如果没有回调函数，过滤掉 false 值（null, 0, "", false）
- 保持数组键名

**实现**：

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
        // 没有回调函数，过滤掉 false 值
        for (key, val) in &array.elements {
            if val.to_bool() {
                result.elements.push((key.clone(), val.clone()));
            }
        }
    } else {
        // 有回调函数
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

**测试用例**：
```php
<?php
function is_even($n) {
    return $n % 2 == 0;
}

$numbers = [1, 2, 3, 4, 5, 6];
$evens = array_filter($numbers, 'is_even');
echo count($evens);  // 3
```

#### 3.3.5 array_reduce() - 归约数组

**签名**：
```php
array_reduce(array $array, string $callback, mixed $initial = null): mixed
```

**行为**：
- 使用回调函数迭代地将数组归约为单个值
- 回调函数签名：`function($carry, $item): mixed`
- `$carry`：累积值
- `$item`：当前元素

**实现**：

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

    // 初始值
    let mut accumulator = if args.len() == 3 {
        args[2].clone()
    } else {
        Zval::null()
    };

    // 对每个元素调用回调函数：callback($carry, $item)
    for (_, val) in &array.elements {
        accumulator = self.call_user_function(
            &func_name,
            vec![accumulator, val.clone()]
        )?;
    }

    Ok(accumulator)
}
```

**测试用例**：
```php
<?php
function add($carry, $item) {
    return $carry + $item;
}

$numbers = [1, 2, 3, 4, 5];
$sum = array_reduce($numbers, 'add', 0);
echo $sum;  // 15
```

### 3.4 辅助方法：call_user_function

需要一个通用的方法来调用用户定义的函数：

```rust
impl ZendVM {
    /// 调用用户定义的函数
    fn call_user_function(
        &mut self,
        func_name: &str,
        args: Vec<Zval>
    ) -> Result<Zval, RphpError> {
        // 获取函数定义
        let func_entry = self.functions.get(func_name).cloned()
            .ok_or_else(|| RphpError::RuntimeError {
                message: format!("Call to undefined function {}", func_name),
                line: 0,
                file: None,
            })?;

        // 检查参数数量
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

        // 创建新的执行帧
        let mut new_frame = ExecutionFrame::new(
            func_entry.instructions.clone(),
            func_entry.constants.clone(),
        );

        // 绑定参数
        for (param_name, arg_val) in func_entry.params.iter().zip(args.iter()) {
            new_frame.symbol_table.insert(param_name.clone(), arg_val.clone());
        }

        // 保存当前帧并切换
        self.call_stack.push(std::mem::replace(&mut self.current_frame, new_frame));

        // 执行函数
        let result = self.execute();

        // 恢复调用者帧
        let mut called_frame = self.call_stack.pop().unwrap();
        std::mem::swap(&mut self.current_frame, &mut called_frame);

        // 返回结果
        result?;
        Ok(called_frame.return_value.unwrap_or_else(Zval::null))
    }
}
```

### 3.5 注册内置函数

在 `execute_builtin_function` 中添加新函数：

```rust
impl ZendVM {
    fn execute_builtin_function(
        &mut self,
        name: &str,
        args: Vec<Zval>
    ) -> Result<Zval, RphpError> {
        match name {
            // ===== 现有的 18 个函数 =====
            "count" => self.builtin_count(args),
            "array_push" => self.builtin_array_push(args),
            "array_pop" => self.builtin_array_pop(args),
            "in_array" => self.builtin_in_array(args),
            "array_merge" => self.builtin_array_merge(args),
            "array_keys" => self.builtin_array_keys(args),
            "array_values" => self.builtin_array_values(args),
            "explode" => self.builtin_explode(args),
            "strlen" => self.builtin_strlen(args),
            "substr" => self.builtin_substr(args),
            "str_replace" => self.builtin_str_replace(args),
            "strtoupper" => self.builtin_strtoupper(args),
            "strtolower" => self.builtin_strtolower(args),
            "trim" => self.builtin_trim(args),
            "implode" => self.builtin_implode(args),
            "abs" => self.builtin_abs(args),
            "max" => self.builtin_max(args),
            "min" => self.builtin_min(args),
            "pow" => self.builtin_pow(args),

            // ===== 新增的 5 个数组函数 =====
            "array_map" => self.builtin_array_map(args),
            "array_filter" => self.builtin_array_filter(args),
            "array_reduce" => self.builtin_array_reduce(args),
            "array_sum" => self.builtin_array_sum(args),
            "array_reverse" => self.builtin_array_reverse(args),

            _ => Err(RphpError::RuntimeError {
                message: format!("Call to undefined function {}", name),
                line: 0,
                file: None,
            })
        }
    }
}
```

### 3.6 测试用例

创建 5 个测试文件：

#### tests/fixtures/29_array_sum.php
```php
<?php
$numbers = [1, 2, 3, 4, 5];
echo array_sum($numbers);
echo "\n";
$mixed = [1, 2.5, 3];
echo array_sum($mixed);
```

**期望输出**：`15\n6.5`

#### tests/fixtures/30_array_reverse.php
```php
<?php
$arr = [1, 2, 3, 4, 5];
$reversed = array_reverse($arr);
echo $reversed[0];
echo "\n";
echo $reversed[4];
```

**期望输出**：`5\n1`

#### tests/fixtures/31_array_map.php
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

**期望输出**：`2\n10`

#### tests/fixtures/32_array_filter.php
```php
<?php
function is_even($n) {
    return $n % 2 == 0;
}

$numbers = [1, 2, 3, 4, 5, 6];
$evens = array_filter($numbers, 'is_even');
echo count($evens);
```

**期望输出**：`3`

#### tests/fixtures/33_array_reduce.php
```php
<?php
function add($carry, $item) {
    return $carry + $item;
}

$numbers = [1, 2, 3, 4, 5];
$sum = array_reduce($numbers, 'add', 0);
echo $sum;
```

**期望输出**：`15`

### 3.7 更新测试配置

在 `tests/test_config.txt` 中添加：

```
29_array_sum.php:15\n6.5
30_array_reverse.php:5\n1
31_array_map.php:2\n10
32_array_filter.php:3
33_array_reduce.php:15
```

### 3.8 实现清单

**文件修改**：
- `src/zend/vm/vm.rs`：
  - 添加 5 个内置函数实现
  - 添加 `call_user_function` 辅助方法
  - 在 `execute_builtin_function` 中注册新函数

**测试文件**：
- `tests/fixtures/29_array_sum.php`
- `tests/fixtures/30_array_reverse.php`
- `tests/fixtures/31_array_map.php`
- `tests/fixtures/32_array_filter.php`
- `tests/fixtures/33_array_reduce.php`
- `tests/test_config.txt`（更新）

---

## 总结

### 实现优先级

建议按以下顺序实现：

**第一阶段**：
1. ✅ 错误信息增强（最容易，收益最大）
2. ✅ array_sum 和 array_reverse（简单函数，无回调依赖）

**第二阶段**：
3. ✅ call_user_function 辅助方法
4. ✅ array_map、array_filter、array_reduce（需要回调支持）

**第三阶段**：
5. ✅ break/continue 实现（最复杂，需要 pass_two 架构）

### 文件改动统计

**新增文件**：
- `docs/plans/2026-02-28-rphp-enhancements-design.md`（本文档）
- 8 个测试文件（34-39 错误测试，29-33 数组函数测试）

**修改文件**：
- `src/zend/compiler/mod.rs`（约 +200 行）
- `src/zend/compiler/opcode.rs`（约 +20 行）
- `src/zend/ast/mod.rs`（约 +10 行）
- `src/zend/parser/mod.rs`（约 +50 行）
- `src/zend/vm/vm.rs`（约 +300 行）
- `src/error/mod.rs`（约 +20 行）
- `tests/test_config.txt`（+8 行）

**预计代码增量**：约 600 行

### 测试覆盖

完成后将有：
- 28 个现有测试 ✅
- 3 个 break/continue 测试 🆕
- 3 个错误测试 🆕
- 5 个数组函数测试 🆕

**总计**：39 个测试用例

### 未来扩展方向

完成本设计后，可以继续扩展：

1. **编译优化**：基于多 pass 架构实现常量折叠、死代码消除
2. **匿名函数和闭包**：扩展回调支持
3. **更多数组函数**：array_unique、array_diff、array_intersect
4. **堆栈跟踪**：完整的函数调用栈
5. **带参数的 break/continue**：`break 2;`、`continue 2;`

---

**设计完成日期**：2026-02-28
**预计实现时间**：3-5 天
**设计评审人**：待定
