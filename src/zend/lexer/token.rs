/// Token types
#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    // Literals
    LNumber(i64),
    DNumber(f64),
    String(String),

    // Keywords
    If,
    Else,
    Elseif,
    While,
    For,
    Foreach,
    As,
    Function,
    Return,
    Echo,
    True,
    False,
    Null,
    Break,
    Continue,
    Class,
    Extends,
    New,
    This,
    Public,
    Private,
    Protected,
    Static,
    Self_,

    // Operators
    Plus,            // +
    Minus,           // -
    Mul,             // *
    Div,             // /
    Mod,             // %
    Assign,          // =
    Eq,              // ==
    NotEq,           // !=
    Identical,       // ===
    NotIdentical,    // !==
    Lt,              // <
    Gt,              // >
    Le,              // <=
    Ge,              // >=
    And,             // &&
    Or,              // ||
    Not,             // !
    Concat,          // .
    DoubleArrow,     // =>
    ObjectOperator,  // ->
    DoubleColon,     // ::
    Inc,             // ++
    Dec,             // --

    // Special symbols
    OpenParen,    // (
    CloseParen,   // )
    OpenBrace,    // {
    CloseBrace,   // }
    OpenBracket,  // [
    CloseBracket, // ]
    Semicolon,    // ;
    Comma,        // ,
    Question,     // ?
    Colon,        // :
    Dollar,       // $

    // Identifiers and variables
    Identifier(String),
    Variable(String), // $varname

    // Other
    PhpOpen,  // <?php
    PhpClose, // ?>
    Eof,
}

/// Token structure
#[derive(Debug, Clone)]
pub struct Token {
    pub token_type: TokenType,
    pub line: usize,
    pub column: usize,
}

impl Token {
    pub fn new(token_type: TokenType, line: usize, column: usize) -> Self {
        Token {
            token_type,
            line,
            column,
        }
    }
}
