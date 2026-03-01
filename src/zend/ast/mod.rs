/// Program (top-level)
#[derive(Debug, Clone)]
pub struct Program {
    pub statements: Vec<Statement>,
}

/// Statement types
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
        key: Option<String>,   // Optional key variable
        value: String,          // Value variable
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
        parent: Option<String>,  // Parent class name
        properties: Vec<Property>,
        methods: Vec<Method>,
    },
}

/// Statement
#[derive(Debug, Clone)]
pub struct Statement {
    pub kind: StatementKind,
    pub line: u32,
    pub column: u32,
}

/// Class property
#[derive(Debug, Clone)]
pub struct Property {
    pub visibility: Visibility,
    pub is_static: bool,
    pub name: String,
    pub default_value: Option<Expr>,
}

/// Class method
#[derive(Debug, Clone)]
pub struct Method {
    pub visibility: Visibility,
    pub is_static: bool,
    pub name: String,
    pub params: Vec<Parameter>,
    pub body: Vec<Statement>,
}

/// Visibility modifier
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Visibility {
    Public,
    Private,
    Protected,
}

/// Function parameter
#[derive(Debug, Clone)]
pub struct Parameter {
    pub name: String,
    pub default_value: Option<Expr>,
}

/// Expression types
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
    // Array literal: [1, 2, 3] or ['a' => 1, 'b' => 2]
    ArrayLiteral {
        elements: Vec<ArrayElement>,
    },
    // Array access: $arr[0] or $arr['key']
    ArrayAccess {
        array: Box<Expr>,
        index: Box<Expr>,
    },
    // Object creation: new ClassName()
    New {
        class_name: String,
        args: Vec<Expr>,
    },
    // Property access: $obj->property
    PropertyAccess {
        object: Box<Expr>,
        property: String,
    },
    // Method call: $obj->method()
    MethodCall {
        object: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },
    // Static property access: ClassName::$property or self::$property
    StaticPropertyAccess {
        class_name: String,
        property: String,
    },
    // Static method call: ClassName::method() or self::method()
    StaticMethodCall {
        class_name: String,
        method: String,
        args: Vec<Expr>,
    },
}

/// Expression
#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub line: u32,
    pub column: u32,
}

/// Array element
#[derive(Debug, Clone)]
pub enum ArrayElement {
    // Value element: [1, 2, 3]
    Value(Expr),
    // Key-value pair element: ['key' => 'value']
    KeyValue { key: Expr, value: Expr },
}

/// Literal
#[derive(Debug, Clone)]
pub enum Literal {
    Null,
    Bool(bool),
    Long(i64),
    Double(f64),
    String(String),
}

/// Binary operator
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

/// Unary operator
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnaryOp {
    Not,
    Minus,
    Plus,
}
