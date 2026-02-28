use std::fmt;

/// 词法分析错误
#[derive(Debug, Clone)]
pub enum LexerError {
    UnexpectedChar(char),
    UnterminatedString,
    InvalidNumber(String),
    InvalidEscapeSequence(String),
}

impl fmt::Display for LexerError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            LexerError::UnexpectedChar(ch) => write!(f, "Unexpected character: '{}'", ch),
            LexerError::UnterminatedString => write!(f, "Unterminated string"),
            LexerError::InvalidNumber(s) => write!(f, "Invalid number: {}", s),
            LexerError::InvalidEscapeSequence(s) => write!(f, "Invalid escape sequence: {}", s),
        }
    }
}

impl std::error::Error for LexerError {}

/// 语法分析错误
#[derive(Debug, Clone)]
pub enum ParseError {
    UnexpectedToken {
        expected: String,
        found: String,
        line: usize,
        column: usize,
    },
    UnexpectedEof,
    InvalidSyntax(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ParseError::UnexpectedToken {
                expected,
                found,
                line,
                column,
            } => write!(
                f,
                "Parse error at line {}, column {}: expected {}, found {}",
                line, column, expected, found
            ),
            ParseError::UnexpectedEof => write!(f, "Unexpected end of file"),
            ParseError::InvalidSyntax(msg) => write!(f, "Syntax error: {}", msg),
        }
    }
}

impl std::error::Error for ParseError {}

/// 编译错误
#[derive(Debug, Clone)]
pub enum CompileError {
    UndefinedVariable(String),
    DuplicateFunction(String),
    DuplicateClass(String),
    InvalidBreak,
    InvalidContinue,
    TooManyArguments,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            CompileError::UndefinedVariable(name) => write!(f, "Undefined variable: ${}", name),
            CompileError::DuplicateFunction(name) => {
                write!(f, "Cannot redeclare function {}", name)
            }
            CompileError::DuplicateClass(name) => write!(f, "Cannot redeclare class {}", name),
            CompileError::InvalidBreak => write!(f, "'break' not in loop or switch context"),
            CompileError::InvalidContinue => write!(f, "'continue' not in loop context"),
            CompileError::TooManyArguments => write!(f, "Too many arguments"),
        }
    }
}

impl std::error::Error for CompileError {}

/// 运行时错误
#[derive(Debug, Clone)]
pub enum RuntimeError {
    UndefinedVariable(String),
    UndefinedFunction(String),
    UndefinedClass(String),
    TypeError { expected: String, found: String },
    ArgumentError(String),
    InvalidArgument(String),
    DivisionByZero,
    InvalidArrayKey,
    InvalidTempVar(u32),
    UnimplementedOpcode(String),
    StackOverflow,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            RuntimeError::UndefinedVariable(name) => write!(f, "Undefined variable: ${}", name),
            RuntimeError::UndefinedFunction(name) => {
                write!(f, "Call to undefined function {}()", name)
            }
            RuntimeError::UndefinedClass(name) => write!(f, "Class '{}' not found", name),
            RuntimeError::TypeError { expected, found } => {
                write!(f, "Type error: expected {}, found {}", expected, found)
            }
            RuntimeError::ArgumentError(msg) => write!(f, "Argument error: {}", msg),
            RuntimeError::InvalidArgument(msg) => write!(f, "Invalid argument: {}", msg),
            RuntimeError::DivisionByZero => write!(f, "Division by zero"),
            RuntimeError::InvalidArrayKey => write!(f, "Invalid array key"),
            RuntimeError::InvalidTempVar(idx) => write!(f, "Invalid temporary variable: T{}", idx),
            RuntimeError::UnimplementedOpcode(op) => write!(f, "Unimplemented opcode: {}", op),
            RuntimeError::StackOverflow => write!(f, "Stack overflow"),
        }
    }
}

impl std::error::Error for RuntimeError {}
