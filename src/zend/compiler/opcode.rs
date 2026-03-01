use crate::zend::types::Zval;

/// Opcode 定义
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Opcode {
    // 字面量和变量
    Nop,
    ConstLong,
    ConstDouble,
    ConstString,
    ConstBool,
    ConstNull,
    LoadVar,
    StoreVar,

    // 算术运算
    Add,
    Sub,
    Mul,
    Div,
    Mod,

    // 比较运算
    IsEqual,
    IsNotEqual,
    IsIdentical,
    IsNotIdentical,
    IsLess,
    IsGreater,
    IsLessOrEqual,
    IsGreaterOrEqual,

    // 逻辑运算
    BoolNot,
    BoolAnd,
    BoolOr,

    // 字符串运算
    Concat,

    // 控制流
    Jmp,
    JmpZ,
    JmpNZ,
    Break,      // 跳出循环
    Continue,   // 继续下一次循环

    // 函数调用
    InitFcall,
    SendVal,
    DoFcall,
    Return,

    // 输出
    Echo,

    // 数组操作
    InitArray,      // 创建空数组
    AddArrayElement, // 添加数组元素 (value)
    AddArrayKeyValue, // 添加键值对 (key, value)
    ArrayFetch,     // 读取数组元素 $arr[index]
    ArrayStore,     // 写入数组元素 $arr[index] = value

    // 对象操作
    NewObject,      // 创建对象实例 new ClassName()
    InitProperty,   // 初始化对象属性
    FetchProperty,  // 读取对象属性 $obj->property
    StoreProperty,  // 写入对象属性 $obj->property = value
    InitMethod,     // 初始化方法调用
    DoMethodCall,   // 执行方法调用
}

/// 指令操作数
#[derive(Debug, Clone)]
pub enum Operand {
    Const(usize),      // 常量池索引
    Var(String),       // 变量名
    Tmp(u32),          // 临时变量索引
    JumpTarget(usize), // 跳转目标（指令索引）
    Literal(i64),      // 立即数
}

/// 指令
#[derive(Debug, Clone)]
pub struct Instruction {
    pub opcode: Opcode,
    pub operand1: Option<Operand>,
    pub operand2: Option<Operand>,
    pub result: Option<u32>,
    pub lineno: u32,  // 源代码行号
}

impl Instruction {
    pub fn new(opcode: Opcode) -> Self {
        Instruction {
            opcode,
            operand1: None,
            operand2: None,
            result: None,
            lineno: 0,
        }
    }

    pub fn with_operand1(mut self, operand: Operand) -> Self {
        self.operand1 = Some(operand);
        self
    }

    pub fn with_operand2(mut self, operand: Operand) -> Self {
        self.operand2 = Some(operand);
        self
    }

    pub fn with_result(mut self, result: u32) -> Self {
        self.result = Some(result);
        self
    }

    pub fn with_lineno(mut self, lineno: u32) -> Self {
        self.lineno = lineno;
        self
    }
}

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

/// 函数入口
#[derive(Debug, Clone)]
pub struct FunctionEntry {
    pub name: String,
    pub params: Vec<String>,
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
}

/// 类属性
#[derive(Debug, Clone)]
pub struct ClassProperty {
    pub name: String,
    pub visibility: crate::zend::ast::Visibility,
    pub default_value: Option<Zval>,
}

/// 类方法
#[derive(Debug, Clone)]
pub struct ClassMethod {
    pub name: String,
    pub visibility: crate::zend::ast::Visibility,
    pub params: Vec<String>,
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
}

/// 类入口
#[derive(Debug, Clone)]
pub struct ClassEntry {
    pub name: String,
    pub parent: Option<String>,  // 父类名称
    pub properties: Vec<ClassProperty>,
    pub methods: Vec<ClassMethod>,
}

/// 编译后的脚本
#[derive(Debug, Clone)]
pub struct CompiledScript {
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Zval>,
    pub functions: Vec<FunctionEntry>,
    pub classes: Vec<ClassEntry>,
}
