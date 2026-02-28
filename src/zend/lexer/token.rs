/// Token 类型
#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    // 字面量
    LNumber(i64),
    DNumber(f64),
    String(String),

    // 关键字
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

    // 操作符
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
    Inc,             // ++
    Dec,             // --

    // 特殊符号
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

    // 标识符和变量
    Identifier(String),
    Variable(String), // $varname

    // 其他
    PhpOpen,  // <?php
    PhpClose, // ?>
    Eof,
}

/// Token 结构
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
