# RPHP: Rust PHP 解释器设计文档

**日期**: 2026-02-27
**版本**: 0.1.0
**目标**: 生产可用的 PHP 8.2/8.3/8.4 解释器

## 1. 项目概述

### 1.1 目标

RPHP 是一个用 Rust 实现的 PHP 解释器，目标是：

- 完整兼容 PHP 8.2/8.3/8.4 语言特性
- 参考 php-src（Zend Engine）的架构设计
- 使用 PHP 的引用计数内存管理模型
- 实现可扩展的扩展系统
- 提供生产环境可用的质量和性能

### 1.2 设计原则

1. **兼容性优先**: 紧密跟随 php-src 的架构，确保行为一致性
2. **渐进式开发**: 先打通端到端流程，再逐步添加完整特性
3. **可扩展性**: 设计良好的扩展系统架构
4. **测试驱动**: 参考 PHP 官方测试套件，确保正确性

## 2. 整体架构

### 2.1 架构层次

```
PHP 源码 → Lexer → Parser → AST → Compiler → Opcodes → Zend VM → 执行
```

完整的数据流转：

1. **词法分析（Lexer）**: 源代码 → Token 流
2. **语法分析（Parser）**: Token 流 → AST
3. **编译（Compiler）**: AST → Opcode 数组
4. **执行（VM）**: Opcode → 执行结果

### 2.2 模块结构

```
rphp/
├── src/
│   ├── zend/              # Zend Engine 核心
│   │   ├── lexer/         # 词法分析器
│   │   ├── parser/        # 语法分析器
│   │   ├── ast/           # 抽象语法树
│   │   ├── compiler/      # 字节码编译器
│   │   ├── vm/            # Zend 虚拟机
│   │   └── types/         # Zval 和类型系统
│   ├── sapi/              # Server API（CLI, CGI, etc.）
│   ├── ext/               # 扩展系统
│   └── main/              # 主入口和运行时
├── tests/                 # 测试套件
└── docs/                  # 文档
```

## 3. 核心类型系统

### 3.1 Zval 设计

Zval（Zend Value）是 PHP 所有值的统一表示：

```rust
/// PHP 值的类型标记
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ZvalType {
    Undef,      // 未定义
    Null,       // null
    Bool,       // boolean
    Long,       // integer
    Double,     // float
    String,     // string
    Array,      // array
    Object,     // object
    Resource,   // resource
    Reference,  // reference
}

/// Zval 的值部分
pub enum ZvalValue {
    Undef,
    Null,
    Bool(bool),
    Long(i64),
    Double(f64),
    String(Rc<RefCell<ZendString>>),
    Array(Rc<RefCell<ZendArray>>),
    Object(Rc<RefCell<ZendObject>>),
    Resource(Rc<RefCell<ZendResource>>),
    Reference(Rc<RefCell<Zval>>),
}

/// 主要的 Zval 结构
pub struct Zval {
    value: ZvalValue,
    type_info: ZvalType,
    refcount: u32,           // 引用计数
    is_ref: bool,            // 是否是引用
}
```

### 3.2 复合类型

**ZendString**: 带长度和哈希缓存的字符串
```rust
pub struct ZendString {
    val: String,
    hash: Option<u64>,  // 缓存的哈希值
}
```

**ZendArray**: 有序哈希表（保持插入顺序）
```rust
pub struct ZendArray {
    elements: Vec<(ArrayKey, Zval)>,  // 保持插入顺序
    next_index: usize,                // 下一个数字索引
}

pub enum ArrayKey {
    Long(i64),
    String(String),
}
```

### 3.3 内存管理

- 使用 `Rc<RefCell<T>>` 实现共享所有权
- 手动维护 `refcount` 字段，模拟 PHP 引用计数语义
- 后续添加循环检测 GC 处理循环引用

## 4. 词法分析器

### 4.1 Token 定义

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    // 字面量
    TLNumber(i64),
    TDNumber(f64),
    TString(String),
    TConstantEncapsedString(String),

    // 关键字
    TIf, TElse, TElseif, TWhile, TFor, TForeach,
    TFunction, TReturn, TClass, TPublic, TPrivate, TProtected,
    // ... PHP 8.x 的所有关键字

    // 操作符
    TPlus, TMinus, TMul, TDiv,
    TAssign, TDoubleArrow, TObjectOperator, TNullsafeObjectOperator,

    // 特殊符号
    TOpenParen, TCloseParen, TOpenBrace, TCloseBrace, TSemicolon,

    // 其他
    TEof, TWhitespace,
}

pub struct Token {
    pub token_type: TokenType,
    pub line: usize,
    pub column: usize,
}
```

### 4.2 扫描器实现

```rust
pub struct Lexer {
    input: Vec<char>,
    position: usize,
    line: usize,
    column: usize,
}

impl Lexer {
    pub fn next_token(&mut self) -> Result<Token, LexerError> {
        // 跳过空白字符
        // 根据当前字符分发到不同的扫描函数
        // 返回识别的 Token
    }

    fn scan_number(&mut self) -> Result<Token, LexerError> {
        // 支持十进制、十六进制（0x）、八进制（0o）、二进制（0b）
    }

    fn scan_identifier_or_keyword(&mut self) -> Result<Token, LexerError> {
        // 扫描标识符，检查是否是关键字
    }
}
```

## 5. 语法分析器

### 5.1 AST 结构

```rust
#[derive(Debug, Clone)]
pub struct Program {
    pub statements: Vec<Statement>,
}

#[derive(Debug, Clone)]
pub enum Statement {
    Expression(Expr),
    Echo(Vec<Expr>),
    If {
        condition: Expr,
        then_block: Vec<Statement>,
        elseif_blocks: Vec<(Expr, Vec<Statement>)>,
        else_block: Option<Vec<Statement>>,
    },
    While {
        condition: Expr,
        body: Vec<Statement>,
    },
    For {
        init: Option<Expr>,
        condition: Option<Expr>,
        increment: Option<Expr>,
        body: Vec<Statement>,
    },
    Function {
        name: String,
        params: Vec<Parameter>,
        return_type: Option<Type>,
        body: Vec<Statement>,
    },
    Class {
        name: String,
        extends: Option<String>,
        implements: Vec<String>,
        members: Vec<ClassMember>,
    },
    Return(Option<Expr>),
    Break,
    Continue,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Literal(Literal),
    Variable(String),
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Assign {
        target: Box<Expr>,
        value: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    ArrayAccess {
        array: Box<Expr>,
        index: Box<Expr>,
    },
    PropertyAccess {
        object: Box<Expr>,
        property: String,
        nullsafe: bool,  // ?-> 操作符
    },
    Array(Vec<ArrayElement>),
    Ternary {
        condition: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
}
```

### 5.2 递归下降解析器

```rust
pub struct Parser {
    lexer: Lexer,
    current_token: Token,
    peek_token: Token,
}

impl Parser {
    pub fn parse(&mut self) -> Result<Program, ParseError> {
        let mut statements = Vec::new();
        while !self.is_at_end() {
            statements.push(self.parse_statement()?);
        }
        Ok(Program { statements })
    }

    fn parse_statement(&mut self) -> Result<Statement, ParseError> {
        // 根据当前 token 类型分发到具体的语句解析函数
    }

    fn parse_expression(&mut self) -> Result<Expr, ParseError> {
        // 按优先级解析表达式
        self.parse_assignment()
    }

    // 按优先级实现各种表达式解析
    fn parse_assignment(&mut self) -> Result<Expr, ParseError> { /* ... */ }
    fn parse_logical_or(&mut self) -> Result<Expr, ParseError> { /* ... */ }
    fn parse_logical_and(&mut self) -> Result<Expr, ParseError> { /* ... */ }
    fn parse_equality(&mut self) -> Result<Expr, ParseError> { /* ... */ }
    fn parse_comparison(&mut self) -> Result<Expr, ParseError> { /* ... */ }
    fn parse_additive(&mut self) -> Result<Expr, ParseError> { /* ... */ }
    fn parse_multiplicative(&mut self) -> Result<Expr, ParseError> { /* ... */ }
    fn parse_unary(&mut self) -> Result<Expr, ParseError> { /* ... */ }
    fn parse_postfix(&mut self) -> Result<Expr, ParseError> { /* ... */ }
    fn parse_primary(&mut self) -> Result<Expr, ParseError> { /* ... */ }
}
```

## 6. 编译器

### 6.1 Opcode 定义

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Opcode {
    // 字面量和变量
    Nop,
    ConstLong,       // 加载整数常量
    ConstDouble,     // 加载浮点常量
    ConstString,     // 加载字符串常量
    LoadVar,         // 加载变量
    StoreVar,        // 存储变量

    // 算术运算
    Add, Sub, Mul, Div, Mod,

    // 比较运算
    IsEqual, IsNotEqual, IsIdentical, IsNotIdentical,
    IsLess, IsGreater,

    // 控制流
    Jmp,             // 无条件跳转
    JmpZ,            // 条件跳转（零/false）
    JmpNZ,           // 条件跳转（非零/true）

    // 函数调用
    InitFcallByName, // 初始化函数调用
    SendVal,         // 传递参数
    DoFcall,         // 执行函数调用
    Return,          // 返回

    // 输出
    Echo,

    // 数组操作
    InitArray, AddArrayElement, FetchArrayR, FetchArrayW,

    // 对象操作
    New, InitMethodCall, FetchObjR, FetchObjW,
}

#[derive(Debug, Clone)]
pub struct Instruction {
    pub opcode: Opcode,
    pub operand1: Option<Operand>,
    pub operand2: Option<Operand>,
    pub result: Option<u32>,     // 结果存储位置（临时变量索引）
}

#[derive(Debug, Clone)]
pub enum Operand {
    Const(usize),      // 常量池索引
    Var(String),       // 变量名
    Tmp(u32),          // 临时变量索引
    Literal(i64),      // 立即数
    JumpTarget(usize), // 跳转目标（指令索引）
}
```

### 6.2 编译器结构

```rust
pub struct Compiler {
    instructions: Vec<Instruction>,
    constants: Vec<Zval>,           // 常量池
    temp_counter: u32,              // 临时变量计数器
    function_table: HashMap<String, FunctionEntry>,
    class_table: HashMap<String, ClassEntry>,
}

impl Compiler {
    pub fn compile(&mut self, program: &Program) -> Result<CompiledScript, CompileError> {
        for stmt in &program.statements {
            self.compile_statement(stmt)?;
        }

        Ok(CompiledScript {
            instructions: self.instructions.clone(),
            constants: self.constants.clone(),
            function_table: self.function_table.clone(),
            class_table: self.class_table.clone(),
        })
    }

    fn compile_statement(&mut self, stmt: &Statement) -> Result<(), CompileError> {
        // 将语句编译为 opcode 序列
    }

    fn compile_expr(&mut self, expr: &Expr) -> Result<u32, CompileError> {
        // 将表达式编译为 opcode 序列，返回结果所在的临时变量索引
    }
}
```

## 7. 虚拟机

### 7.1 VM 结构

```rust
pub struct ZendVM {
    // 执行上下文
    call_stack: Vec<ExecutionFrame>,
    current_frame: ExecutionFrame,

    // 全局状态
    global_symbol_table: HashMap<String, Zval>,
    function_table: HashMap<String, FunctionEntry>,
    class_table: HashMap<String, ClassEntry>,

    // 常量池
    constants: Vec<Zval>,

    // 扩展管理器
    extension_manager: ExtensionManager,
}

pub struct ExecutionFrame {
    // 当前执行的指令
    instructions: Vec<Instruction>,
    pc: usize,  // 程序计数器

    // 局部变量和临时变量
    symbol_table: HashMap<String, Zval>,
    temp_vars: Vec<Zval>,

    // 函数信息
    function_name: Option<String>,
    return_value: Option<Zval>,
}
```

### 7.2 执行循环

```rust
impl ZendVM {
    pub fn execute(&mut self, script: CompiledScript) -> Result<(), RuntimeError> {
        // 初始化
        self.constants = script.constants;
        self.function_table = script.function_table;
        self.class_table = script.class_table;
        self.current_frame.instructions = script.instructions;

        // 执行主循环
        self.run()
    }

    fn run(&mut self) -> Result<(), RuntimeError> {
        loop {
            if self.current_frame.pc >= self.current_frame.instructions.len() {
                break;
            }

            let instruction = self.current_frame.instructions[self.current_frame.pc].clone();
            self.current_frame.pc += 1;

            self.execute_instruction(instruction)?;
        }

        Ok(())
    }

    fn execute_instruction(&mut self, inst: Instruction) -> Result<(), RuntimeError> {
        match inst.opcode {
            Opcode::Add => {
                // 取出两个操作数，执行加法，存储结果
            }
            Opcode::Echo => {
                // 输出值
            }
            Opcode::Jmp => {
                // 跳转
            }
            // ... 其他 opcode 的处理
        }
    }
}
```

## 8. 扩展系统

### 8.1 扩展接口

```rust
/// 扩展特质 - 所有扩展必须实现
pub trait Extension {
    fn name(&self) -> &str;
    fn version(&self) -> &str;

    fn register_functions(&self) -> Vec<FunctionRegistration>;
    fn register_classes(&self) -> Vec<ClassRegistration> { Vec::new() }
    fn register_constants(&self) -> Vec<ConstantRegistration> { Vec::new() }

    fn module_startup(&mut self, _vm: &mut ZendVM) -> Result<(), ExtensionError> { Ok(()) }
    fn module_shutdown(&mut self, _vm: &mut ZendVM) -> Result<(), ExtensionError> { Ok(()) }
    fn request_startup(&mut self, _vm: &mut ZendVM) -> Result<(), ExtensionError> { Ok(()) }
    fn request_shutdown(&mut self, _vm: &mut ZendVM) -> Result<(), ExtensionError> { Ok(()) }
}

/// 原生函数类型
pub type NativeFunction = fn(&mut ZendVM, &[Zval]) -> Result<Zval, RuntimeError>;

/// 函数注册信息
pub struct FunctionRegistration {
    pub name: String,
    pub handler: NativeFunction,
    pub min_args: usize,
    pub max_args: Option<usize>,
}
```

### 8.2 标准扩展示例

```rust
pub struct StandardExtension;

impl Extension for StandardExtension {
    fn name(&self) -> &str { "standard" }
    fn version(&self) -> &str { "8.4.0" }

    fn register_functions(&self) -> Vec<FunctionRegistration> {
        vec![
            FunctionRegistration {
                name: "echo".to_string(),
                handler: php_echo,
                min_args: 1,
                max_args: None,
            },
            FunctionRegistration {
                name: "var_dump".to_string(),
                handler: php_var_dump,
                min_args: 1,
                max_args: None,
            },
            // ... 更多函数
        ]
    }
}

fn php_echo(vm: &mut ZendVM, args: &[Zval]) -> Result<Zval, RuntimeError> {
    for arg in args {
        print!("{}", vm.zval_to_string(arg));
    }
    Ok(Zval::new_null())
}
```

## 9. SAPI 层

### 9.1 SAPI 接口

```rust
/// SAPI 特质 - 不同的运行环境实现此接口
pub trait Sapi {
    fn name(&self) -> &str;
    fn read_input(&mut self) -> Result<Vec<u8>, SapiError>;
    fn write_output(&mut self, data: &[u8]) -> Result<(), SapiError>;
    fn write_error(&mut self, data: &[u8]) -> Result<(), SapiError>;
    fn get_env(&self, name: &str) -> Option<String>;
    fn set_header(&mut self, name: &str, value: &str) -> Result<(), SapiError> { Ok(()) }
    fn get_request_info(&self) -> Option<RequestInfo> { None }
}
```

### 9.2 CLI SAPI

```rust
pub struct CliSapi {
    stdin: io::Stdin,
    stdout: io::Stdout,
    stderr: io::Stderr,
}

impl Sapi for CliSapi {
    fn name(&self) -> &str { "cli" }

    fn read_input(&mut self) -> Result<Vec<u8>, SapiError> {
        let mut buffer = Vec::new();
        self.stdin.read_to_end(&mut buffer)?;
        Ok(buffer)
    }

    fn write_output(&mut self, data: &[u8]) -> Result<(), SapiError> {
        self.stdout.write_all(data)?;
        self.stdout.flush()?;
        Ok(())
    }

    fn get_env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}
```

## 10. 错误处理

### 10.1 错误类型层次

```rust
/// 词法分析错误
pub enum LexerError {
    UnexpectedChar(char),
    UnterminatedString,
    InvalidNumber(String),
    InvalidEscapeSequence(String),
}

/// 语法分析错误
pub enum ParseError {
    UnexpectedToken { expected: String, found: String, line: usize, column: usize },
    UnexpectedEof,
    InvalidSyntax(String),
}

/// 编译错误
pub enum CompileError {
    UndefinedVariable(String),
    DuplicateFunction(String),
    DuplicateClass(String),
    InvalidBreak,
    InvalidContinue,
}

/// 运行时错误
pub enum RuntimeError {
    UndefinedVariable(String),
    UndefinedFunction(String),
    UndefinedClass(String),
    TypeError { expected: String, found: String },
    ArgumentError(String),
    DivisionByZero,
    InvalidArrayKey,
    StackOverflow,
}
```

## 11. 第一阶段实现范围

### 11.1 支持的语法

**可以执行的 PHP 代码示例：**

```php
<?php
// 变量和算术运算
$x = 10;
$y = 20;
$z = $x + $y * 2;
echo $z;  // 输出: 50

// 函数定义和调用
function add($a, $b) {
    return $a + $b;
}

$result = add(5, 3);
echo $result;  // 输出: 8

// 简单的条件语句
if ($x > 5) {
    echo "x is greater than 5";
}

// 简单的循环
$i = 0;
while ($i < 5) {
    echo $i;
    $i = $i + 1;
}
```

### 11.2 实现的组件

- ✓ 词法分析器（基础 Token 支持）
- ✓ 语法分析器（变量、运算、函数、基本控制流）
- ✓ AST 定义
- ✓ 字节码编译器
- ✓ 虚拟机执行引擎
- ✓ 基础 Zval 类型系统
- ✓ 扩展系统架构
- ✓ CLI SAPI
- ✓ 标准扩展（echo, var_dump）

### 11.3 不支持的特性（后续阶段）

- 类和对象
- 数组操作（除基本字面量）
- 字符串函数
- 文件 I/O
- 异常处理
- 命名空间
- Trait
- 生成器
- 异步特性
- Match 表达式
- 枚举

## 12. 开发路线图

### 阶段 1：核心基础（当前）
- 词法分析器、语法分析器、编译器、虚拟机
- 基础类型系统和扩展系统
- 支持：变量、算术运算、函数、基本控制流
- **目标**: 能执行简单的 PHP 脚本

### 阶段 2：数组和字符串
- 数组类型完整实现（有序哈希表）
- 字符串操作函数
- 数组操作函数
- foreach 循环
- 字符串插值

### 阶段 3：面向对象
- 类和对象、继承、接口、Trait
- 魔术方法
- 属性和方法的可见性

### 阶段 4：高级特性
- 命名空间
- 异常处理
- 生成器
- 闭包和匿名函数
- 类型声明

### 阶段 5：PHP 8.x 现代特性
- 命名参数、联合类型
- Match 表达式
- Nullsafe 操作符
- 构造器属性提升
- 枚举、只读属性
- Fiber

### 阶段 6：标准库扩展
- 文件系统、网络、JSON
- 正则表达式（PCRE）
- 日期/时间、加密/哈希

### 阶段 7：性能优化
- Opcode 缓存
- JIT 编译
- 内存池管理
- 循环引用 GC

### 阶段 8：生产就绪
- CGI/FastCGI SAPI
- Web 服务器集成
- 配置系统（php.ini）
- 错误报告和日志
- 调试支持

## 13. 测试策略

### 13.1 单元测试
- 每个模块都有对应的单元测试
- 测试边界条件和错误情况

### 13.2 集成测试
- 端到端测试完整的执行流程
- 测试各个阶段的集成

### 13.3 兼容性测试
- 参考 PHP 官方测试套件（.phpt 格式）
- 确保与官方 PHP 行为一致

### 13.4 性能测试
- 使用 Criterion 进行基准测试
- 对比官方 PHP 的性能

## 14. 参考资料

- **php-src 源码**: https://github.com/php/php-src
- **PHP 语言规范**: https://github.com/php/php-langspec
- **Zend Engine 文档**: php-src/Zend/ 目录
- **PHP 8.x 特性**: https://www.php.net/releases/

## 15. 开发建议

1. **参考 php-src**: 紧密跟随官方实现，理解设计决策
2. **测试驱动**: 先写测试，确保正确性
3. **渐进式开发**: 每个阶段保持可运行状态
4. **性能后置**: 初期专注正确性，后期优化性能
5. **文档完善**: 记录设计决策和实现细节

---

**文档版本**: 1.0
**最后更新**: 2026-02-27
**作者**: RPHP 开发团队
