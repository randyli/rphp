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
        init: Vec<Expr>,
        condition: Option<Box<Expr>>,
        increment: Vec<Expr>,
        body: Vec<Statement>,
    },
    Foreach {
        array: Expr,
        key: Option<String>, // Optional key variable
        value: String,       // Value variable
        body: Vec<Statement>,
    },
    Function {
        name: String,
        params: Vec<Parameter>,
        return_type: Option<TypeDeclaration>,
        body: Vec<Statement>,
    },
    Return(Option<Expr>),
    Break,
    Continue,
    TryCatch {
        try_block: Vec<Statement>,
        catches: Vec<CatchClause>,
        finally_block: Option<Vec<Statement>>,
    },
    Throw(Expr),
    Class {
        name: String,
        parent: Option<String>,  // Parent class name
        interfaces: Vec<String>, // Implemented interfaces
        is_abstract: bool,       // Whether this is an abstract class
        traits: Vec<String>,     // Used trait names
        properties: Vec<Property>,
        methods: Vec<Method>,
    },
    Interface {
        name: String,
        extends: Vec<String>, // Parent interfaces
        methods: Vec<InterfaceMethod>,
    },
    Trait {
        name: String,
        properties: Vec<Property>,
        methods: Vec<Method>,
    },
    /// Namespace declaration: namespace App\Models;
    NamespaceDecl {
        name: String, // e.g. "App\\Models"
    },
    /// Use import: use App\Models\User; or use App\Models\User as UserModel;
    UseImport {
        fqn: String,           // Fully qualified name: "App\\Models\\User"
        alias: Option<String>, // Optional alias: "UserModel"
    },
    /// Switch statement: switch($x) { case 1: ... break; default: ... }
    Switch {
        expr: Expr,
        cases: Vec<SwitchCase>,
        default: Option<Vec<Statement>>,
    },
    /// Do-while loop: do { ... } while (condition);
    DoWhile {
        body: Vec<Statement>,
        condition: Expr,
    },
    /// Constant declaration: const FOO = 42;
    ConstDecl {
        name: String,
        value: Expr,
    },
    /// Global variable declaration: global $var1, $var2;
    Global {
        variables: Vec<String>,
    },
    /// Unset statement: unset($var);
    Unset {
        variables: Vec<Expr>,
    },
    /// Enum declaration: enum Name { case A; case B; }
    Enum {
        name: String,
        backing_type: Option<BackedType>, // None for pure enum, Some(Int/String) for backed enum
        cases: Vec<EnumCase>,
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
    pub is_readonly: bool,
    pub name: String,
    pub type_decl: Option<TypeDeclaration>,
    pub default_value: Option<Expr>,
    pub attributes: Vec<Attribute>,
}

/// Class method
#[derive(Debug, Clone)]
pub struct Method {
    pub visibility: Visibility,
    pub is_static: bool,
    pub is_abstract: bool, // Whether this is an abstract method
    pub name: String,
    pub params: Vec<Parameter>,
    pub return_type: Option<TypeDeclaration>,
    pub body: Vec<Statement>, // Empty for abstract methods
    pub attributes: Vec<Attribute>,
}

/// Interface method (always abstract, always public)
#[derive(Debug, Clone)]
pub struct InterfaceMethod {
    pub name: String,
    pub params: Vec<Parameter>,
    pub return_type: Option<TypeDeclaration>,
}

/// Catch clause in try/catch statement
#[derive(Debug, Clone)]
pub struct CatchClause {
    pub types: Vec<String>, // Exception class names (multi-catch: Exception | RuntimeException)
    pub variable: String,   // The $e variable name
    pub body: Vec<Statement>,
}

/// Switch case clause
#[derive(Debug, Clone)]
pub struct SwitchCase {
    pub value: Expr,          // Case expression value
    pub body: Vec<Statement>, // Case body statements
}

/// Visibility modifier
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Visibility {
    Public,
    Private,
    Protected,
}

/// Type declaration
#[derive(Debug, Clone, PartialEq)]
pub enum TypeDeclaration {
    /// Scalar types
    Int,
    Float,
    String,
    Bool,
    /// Special types
    Array,
    Object,
    Void,
    Mixed,
    /// Nullable type: ?int, ?string, etc.
    Nullable(Box<TypeDeclaration>),
    /// Union type: int|string, int|float, etc. (PHP 8.0+)
    Union(Vec<TypeDeclaration>),
    /// Class type: ClassName
    Class(String),
}

/// Function parameter
#[derive(Debug, Clone)]
pub struct Parameter {
    pub name: String,
    pub type_decl: Option<TypeDeclaration>,
    pub default_value: Option<Expr>,
    // For constructor property promotion:
    pub visibility: Option<Visibility>, // Some(...) = promoted property
    pub is_readonly: bool,              // readonly promoted property
    pub attributes: Vec<Attribute>,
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
    /// Include/require expression: include "file.php"
    Include {
        path: Box<Expr>,
        include_type: IncludeType,
    },
    /// Pre-increment: ++$x
    PreIncrement(Box<Expr>),
    /// Pre-decrement: --$x
    PreDecrement(Box<Expr>),
    /// Post-increment: $x++
    PostIncrement(Box<Expr>),
    /// Post-decrement: $x--
    PostDecrement(Box<Expr>),
    /// Null coalescing: $x ?? $default
    NullCoalesce {
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// Array append: $arr[]
    ArrayAppend {
        array: Box<Expr>,
    },
    /// Type cast: (int)$x, (string)$x, etc.
    Cast {
        target_type: CastType,
        expr: Box<Expr>,
    },
    /// Instanceof check: $obj instanceof ClassName
    Instanceof {
        expr: Box<Expr>,
        class_name: String,
    },
    /// isset() language construct
    Isset {
        args: Vec<Expr>,
    },
    /// empty() language construct
    Empty {
        expr: Box<Expr>,
    },
    /// list() destructuring: list($a, $b) = $arr or [$a, $b] = $arr
    /// None entries represent skipped positions: list(, $b) or [, $b]
    List {
        variables: Vec<Option<Box<Expr>>>,
    },
    /// Match expression (PHP 8): match($x) { 1 => 'one', default => 'other' }
    Match {
        expr: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    /// Class constant access: ClassName::CONSTANT or EnumName::Case
    ClassConst {
        class_name: String,
        const_name: String,
    },
    /// Named argument (PHP 8): func(name: $value)
    NamedArg {
        name: String,
        value: Box<Expr>,
    },
}

/// Match arm: patterns (multiple values with comma) => body expression
#[derive(Debug, Clone)]
pub struct MatchArm {
    pub patterns: Vec<Expr>, // Multiple values: 2, 3 => 'two or three'
    pub is_default: bool,    // default => 'other'
    pub body: Expr,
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
    Spaceship,
}

/// Unary operator
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnaryOp {
    Not,
    Minus,
    Plus,
}

/// Include type
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IncludeType {
    Include,
    IncludeOnce,
    Require,
    RequireOnce,
}

/// Cast type for type casting expressions
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CastType {
    Int,
    Float,
    String,
    Bool,
    Array,
}

/// Backed enum type
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BackedType {
    Int,
    String,
}

/// Enum case
#[derive(Debug, Clone)]
pub struct EnumCase {
    pub name: String,
    pub value: Option<Expr>, // None for pure enum case, Some(expr) for backed enum
}

/// Attribute: #[ClassName(args)]
#[derive(Debug, Clone)]
pub struct Attribute {
    pub class_name: String,
    pub args: Vec<Expr>,
}
