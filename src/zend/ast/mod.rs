/// 程序（顶层）
#[derive(Debug, Clone)]
pub struct Program {
    pub statements: Vec<Statement>,
}

/// 语句类型
#[derive(Debug, Clone)]
pub enum StatementKind {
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
        init: Option<Box<Expr>>,
        condition: Option<Box<Expr>>,
        increment: Option<Box<Expr>>,
        body: Vec<Statement>,
    },
    Foreach {
        array: Expr,
        key: Option<String>,   // 可选的键变量
        value: String,          // 值变量
        body: Vec<Statement>,
    },
    Function {
        name: String,
        params: Vec<Parameter>,
        body: Vec<Statement>,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    Class {
        name: String,
        parent: Option<String>,  // 父类名称
        properties: Vec<Property>,
        methods: Vec<Method>,
    },
}

/// 语句
#[derive(Debug, Clone)]
pub struct Statement {
    pub kind: StatementKind,
    pub line: u32,
    pub column: u32,
}

/// 类属性
#[derive(Debug, Clone)]
pub struct Property {
    pub visibility: Visibility,
    pub name: String,
    pub default_value: Option<Expr>,
}

/// 类方法
#[derive(Debug, Clone)]
pub struct Method {
    pub visibility: Visibility,
    pub name: String,
    pub params: Vec<Parameter>,
    pub body: Vec<Statement>,
}

/// 可见性修饰符
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Visibility {
    Public,
    Private,
    Protected,
}

/// 函数参数
#[derive(Debug, Clone)]
pub struct Parameter {
    pub name: String,
    pub default_value: Option<Expr>,
}

/// 表达式类型
#[derive(Debug, Clone)]
pub enum ExprKind {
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
        callee: String,
        args: Vec<Expr>,
    },
    Ternary {
        condition: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    // 数组字面量 [1, 2, 3] 或 ['a' => 1, 'b' => 2]
    ArrayLiteral {
        elements: Vec<ArrayElement>,
    },
    // 数组访问 $arr[0] 或 $arr['key']
    ArrayAccess {
        array: Box<Expr>,
        index: Box<Expr>,
    },
    // 对象创建 new ClassName()
    New {
        class_name: String,
        args: Vec<Expr>,
    },
    // 属性访问 $obj->property
    PropertyAccess {
        object: Box<Expr>,
        property: String,
    },
    // 方法调用 $obj->method()
    MethodCall {
        object: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },
}

/// 表达式
#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub line: u32,
    pub column: u32,
}

/// 数组元素
#[derive(Debug, Clone)]
pub enum ArrayElement {
    // 值元素 [1, 2, 3]
    Value(Expr),
    // 键值对元素 ['key' => 'value']
    KeyValue { key: Expr, value: Expr },
}

/// 字面量
#[derive(Debug, Clone)]
pub enum Literal {
    Null,
    Bool(bool),
    Long(i64),
    Double(f64),
    String(String),
}

/// 二元操作符
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    NotEq,
    Identical,
    NotIdentical,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    Concat,
}

/// 一元操作符
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnaryOp {
    Not,
    Minus,
    Plus,
}
