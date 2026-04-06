//! Error types for each pipeline stage: LexerError, ParseError, CompileError, and RuntimeError.

use std::fmt;

/// Lexical analysis error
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

/// Syntax analysis error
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

/// Compilation error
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

/// Runtime error
#[derive(Debug, Clone)]
pub struct RuntimeError {
    pub message: String,
    pub line: u32,
    pub file: Option<String>,
}

impl RuntimeError {
    pub fn new(message: String, line: u32) -> Self {
        Self {
            message,
            line,
            file: None,
        }
    }

    pub fn with_file(mut self, file: String) -> Self {
        self.file = Some(file);
        self
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(
                f,
                "Runtime error in {} at line {}: {}",
                file, self.line, self.message
            )
        } else {
            write!(f, "Runtime error at line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for RuntimeError {}
