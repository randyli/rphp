//! Lexical analysis: tokenizes PHP source code into a stream of tokens.

pub mod token;

use crate::error::LexerError;
pub use token::{Token, TokenType};

pub struct Lexer {
    input: Vec<char>,
    position: usize,
    line: usize,
    column: usize,
    in_php: bool, // true = PHP mode (normal tokenization), false = HTML mode
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Lexer {
            input: source.chars().collect(),
            position: 0,
            line: 1,
            column: 1,
            in_php: false,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, LexerError> {
        let mut tokens = Vec::new();

        loop {
            if self.in_php {
                // === PHP mode: normal token scanning ===
                let token = self.next_token()?;
                match &token.token_type {
                    TokenType::PhpClose => {
                        // Switch to HTML mode; swallow one trailing newline per PHP spec
                        self.in_php = false;
                        if !self.is_at_end() && self.current_char() == '\n' {
                            self.advance();
                        } else if !self.is_at_end() && self.current_char() == '\r' {
                            self.advance();
                            if !self.is_at_end() && self.current_char() == '\n' {
                                self.advance();
                            }
                        }
                        // PhpClose token is not emitted to the parser
                    }
                    TokenType::Eof => {
                        tokens.push(token);
                        break;
                    }
                    _ => tokens.push(token),
                }
            } else {
                // === HTML mode: collect raw text until <?php or EOF ===
                let start_line = self.line;
                let start_col = self.column;
                let html = self.scan_html();

                if !html.is_empty() {
                    // Emit as: InlineHtml("...") — parser treats this as echo
                    tokens.push(Token::new(
                        TokenType::InlineHtml(html),
                        start_line,
                        start_col,
                    ));
                }

                if self.is_at_end() {
                    tokens.push(Token::new(TokenType::Eof, self.line, self.column));
                    break;
                }
                // scan_html() stopped at <?php and consumed it; now in_php = true
            }
        }

        Ok(tokens)
    }

    /// Scan raw HTML content until `<?php` or EOF.
    /// If `<?php` is found, consumes it and sets `in_php = true`.
    fn scan_html(&mut self) -> String {
        let mut html = String::new();

        while !self.is_at_end() {
            if self.peek_str(5) == "<?php" {
                self.advance_n(5);
                // Skip one whitespace character after <?php (PHP behavior)
                if !self.is_at_end() {
                    let ch = self.current_char();
                    if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' {
                        if ch == '\r' && self.peek() == Some('\n') {
                            self.advance();
                        }
                        self.advance();
                    }
                }
                self.in_php = true;
                return html;
            }
            html.push(self.current_char());
            self.advance();
        }

        html
    }

    pub fn next_token(&mut self) -> Result<Token, LexerError> {
        self.skip_whitespace();

        if self.is_at_end() {
            return Ok(Token::new(TokenType::Eof, self.line, self.column));
        }

        let start_line = self.line;
        let start_column = self.column;
        let ch = self.current_char();

        let token_type = match ch {
            '<' => {
                if self.peek_str(5) == "<?php" {
                    self.advance_n(5);
                    TokenType::PhpOpen
                } else if self.peek() == Some('<') {
                    self.advance();
                    self.advance();
                    return Err(LexerError::UnexpectedChar('<'));
                } else {
                    self.advance();
                    if self.current_char() == '=' {
                        self.advance();
                        if self.current_char() == '>' {
                            self.advance();
                            TokenType::Spaceship
                        } else {
                            TokenType::Le
                        }
                    } else {
                        TokenType::Lt
                    }
                }
            }
            '>' => {
                self.advance();
                if self.current_char() == '=' {
                    self.advance();
                    TokenType::Ge
                } else {
                    TokenType::Gt
                }
            }
            '?' => {
                self.advance();
                if self.current_char() == '>' {
                    self.advance();
                    TokenType::PhpClose
                } else if self.current_char() == '?' {
                    self.advance();
                    TokenType::NullCoalesce
                } else {
                    TokenType::Question
                }
            }
            '+' => {
                self.advance();
                if self.current_char() == '+' {
                    self.advance();
                    TokenType::Inc
                } else if self.current_char() == '=' {
                    self.advance();
                    TokenType::PlusAssign
                } else {
                    TokenType::Plus
                }
            }
            '-' => {
                self.advance();
                if self.current_char() == '-' {
                    self.advance();
                    TokenType::Dec
                } else if self.current_char() == '>' {
                    self.advance();
                    TokenType::ObjectOperator
                } else if self.current_char() == '=' {
                    self.advance();
                    TokenType::MinusAssign
                } else {
                    TokenType::Minus
                }
            }
            '*' => {
                self.advance();
                if self.current_char() == '=' {
                    self.advance();
                    TokenType::MulAssign
                } else {
                    TokenType::Mul
                }
            }
            '/' => {
                self.advance();
                if self.current_char() == '/' {
                    // Single-line comment
                    self.skip_line_comment();
                    return self.next_token();
                } else if self.current_char() == '*' {
                    // Multi-line comment
                    self.skip_block_comment();
                    return self.next_token();
                } else if self.current_char() == '=' {
                    self.advance();
                    TokenType::DivAssign
                } else {
                    TokenType::Div
                }
            }
            '%' => {
                self.advance();
                if self.current_char() == '=' {
                    self.advance();
                    TokenType::ModAssign
                } else {
                    TokenType::Mod
                }
            }
            '=' => {
                self.advance();
                if self.current_char() == '=' {
                    self.advance();
                    if self.current_char() == '=' {
                        self.advance();
                        TokenType::Identical
                    } else {
                        TokenType::Eq
                    }
                } else if self.current_char() == '>' {
                    self.advance();
                    TokenType::DoubleArrow
                } else {
                    TokenType::Assign
                }
            }
            '!' => {
                self.advance();
                if self.current_char() == '=' {
                    self.advance();
                    if self.current_char() == '=' {
                        self.advance();
                        TokenType::NotIdentical
                    } else {
                        TokenType::NotEq
                    }
                } else {
                    TokenType::Not
                }
            }
            '&' => {
                self.advance();
                if self.current_char() == '&' {
                    self.advance();
                    TokenType::And
                } else {
                    return Err(LexerError::UnexpectedChar('&'));
                }
            }
            '|' => {
                self.advance();
                if self.current_char() == '|' {
                    self.advance();
                    TokenType::Or
                } else {
                    // Single pipe for union types: int|string
                    TokenType::Pipe
                }
            }
            '.' => {
                self.advance();
                if self.current_char() == '=' {
                    self.advance();
                    TokenType::ConcatAssign
                } else {
                    TokenType::Concat
                }
            }
            '(' => {
                self.advance();
                TokenType::OpenParen
            }
            ')' => {
                self.advance();
                TokenType::CloseParen
            }
            '{' => {
                self.advance();
                TokenType::OpenBrace
            }
            '}' => {
                self.advance();
                TokenType::CloseBrace
            }
            '[' => {
                self.advance();
                TokenType::OpenBracket
            }
            ']' => {
                self.advance();
                TokenType::CloseBracket
            }
            ';' => {
                self.advance();
                TokenType::Semicolon
            }
            ',' => {
                self.advance();
                TokenType::Comma
            }
            ':' => {
                self.advance();
                if self.current_char() == ':' {
                    self.advance();
                    TokenType::DoubleColon
                } else {
                    TokenType::Colon
                }
            }
            '$' => {
                self.advance();
                let var_name = self.scan_identifier()?;
                TokenType::Variable(var_name)
            }
            '"' => self.scan_string()?,
            '\'' => self.scan_single_quoted_string()?,
            '0'..='9' => self.scan_number()?,
            'a'..='z' | 'A'..='Z' | '_' => self.scan_identifier_or_keyword()?,
            '#' => {
                self.advance();
                // Check for attribute syntax: #[
                if !self.is_at_end() && self.peek_char() == '[' {
                    self.advance();
                    TokenType::HashOpen
                } else {
                    self.skip_line_comment();
                    return self.next_token();
                }
            }
            '\\' => {
                self.advance();
                TokenType::Backslash
            }
            _ => return Err(LexerError::UnexpectedChar(ch)),
        };

        Ok(Token::new(token_type, start_line, start_column))
    }

    fn current_char(&self) -> char {
        if self.is_at_end() {
            '\0'
        } else {
            self.input[self.position]
        }
    }

    fn peek_char(&self) -> char {
        if self.position + 1 >= self.input.len() {
            '\0'
        } else {
            self.input[self.position + 1]
        }
    }

    fn peek(&self) -> Option<char> {
        if self.position + 1 >= self.input.len() {
            None
        } else {
            Some(self.input[self.position + 1])
        }
    }

    fn peek_str(&self, n: usize) -> String {
        let end = (self.position + n).min(self.input.len());
        self.input[self.position..end].iter().collect()
    }

    fn advance(&mut self) {
        if !self.is_at_end() {
            if self.input[self.position] == '\n' {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += 1;
            }
            self.position += 1;
        }
    }

    fn advance_n(&mut self, n: usize) {
        for _ in 0..n {
            self.advance();
        }
    }

    fn is_at_end(&self) -> bool {
        self.position >= self.input.len()
    }

    fn skip_whitespace(&mut self) {
        while !self.is_at_end() {
            match self.current_char() {
                ' ' | '\t' | '\r' | '\n' => self.advance(),
                _ => break,
            }
        }
    }

    fn skip_line_comment(&mut self) {
        while !self.is_at_end() && self.current_char() != '\n' {
            self.advance();
        }
        if !self.is_at_end() {
            self.advance(); // Skip '\n'
        }
    }

    fn skip_block_comment(&mut self) {
        self.advance(); // Skip '/'
        self.advance(); // Skip '*'

        while !self.is_at_end() {
            if self.current_char() == '*' && self.peek() == Some('/') {
                self.advance(); // Skip '*'
                self.advance(); // Skip '/'
                break;
            }
            self.advance();
        }
    }

    fn scan_number(&mut self) -> Result<TokenType, LexerError> {
        let mut num_str = String::new();
        let mut is_float = false;

        while !self.is_at_end() {
            let ch = self.current_char();
            if ch.is_ascii_digit() {
                num_str.push(ch);
                self.advance();
            } else if ch == '.' && !is_float {
                is_float = true;
                num_str.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        if is_float {
            num_str
                .parse::<f64>()
                .map(TokenType::DNumber)
                .map_err(|_| LexerError::InvalidNumber(num_str))
        } else {
            num_str
                .parse::<i64>()
                .map(TokenType::LNumber)
                .map_err(|_| LexerError::InvalidNumber(num_str))
        }
    }

    fn scan_identifier(&mut self) -> Result<String, LexerError> {
        let mut ident = String::new();

        while !self.is_at_end() {
            let ch = self.current_char();
            if ch.is_alphanumeric() || ch == '_' {
                ident.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        Ok(ident)
    }

    fn scan_identifier_or_keyword(&mut self) -> Result<TokenType, LexerError> {
        let ident = self.scan_identifier()?;

        let token_type = match ident.as_str() {
            "if" => TokenType::If,
            "else" => TokenType::Else,
            "elseif" => TokenType::Elseif,
            "while" => TokenType::While,
            "for" => TokenType::For,
            "foreach" => TokenType::Foreach,
            "as" => TokenType::As,
            "function" => TokenType::Function,
            "return" => TokenType::Return,
            "echo" => TokenType::Echo,
            "true" => TokenType::True,
            "false" => TokenType::False,
            "null" => TokenType::Null,
            "break" => TokenType::Break,
            "continue" => TokenType::Continue,
            "class" => TokenType::Class,
            "extends" => TokenType::Extends,
            "new" => TokenType::New,
            "this" => TokenType::This,
            "public" => TokenType::Public,
            "private" => TokenType::Private,
            "protected" => TokenType::Protected,
            "static" => TokenType::Static,
            "self" => TokenType::Self_,
            "abstract" => TokenType::Abstract,
            "interface" => TokenType::Interface,
            "implements" => TokenType::Implements,
            "try" => TokenType::Try,
            "catch" => TokenType::Catch,
            "finally" => TokenType::Finally,
            "throw" => TokenType::Throw,
            "fn" => TokenType::Fn,
            "use" => TokenType::Use,
            "trait" => TokenType::Trait,
            "include" => TokenType::Include,
            "include_once" => TokenType::IncludeOnce,
            "require" => TokenType::Require,
            "require_once" => TokenType::RequireOnce,
            "namespace" => TokenType::Namespace,
            "switch" => TokenType::Switch,
            "case" => TokenType::Case,
            "default" => TokenType::Default,
            "do" => TokenType::Do,
            "instanceof" => TokenType::Instanceof,
            "const" => TokenType::Const,
            "global" => TokenType::Global,
            "match" => TokenType::Match,
            "enum" => TokenType::Enum,
            "readonly" => TokenType::Readonly,
            "attribute" => TokenType::Attribute,
            "isset" => TokenType::Identifier("isset".to_string()),
            "empty" => TokenType::Identifier("empty".to_string()),
            "unset" => TokenType::Identifier("unset".to_string()),
            // Type keywords
            "int" => TokenType::Int,
            "float" => TokenType::Float,
            "string" => TokenType::String_,
            "bool" => TokenType::Bool,
            "array" => TokenType::Array_,
            "object" => TokenType::Object,
            "void" => TokenType::Void,
            "mixed" => TokenType::Mixed,
            _ => TokenType::Identifier(ident),
        };

        Ok(token_type)
    }

    fn scan_string(&mut self) -> Result<TokenType, LexerError> {
        self.advance(); // Skip opening "
        let mut parts: Vec<(bool, String)> = Vec::new();
        let mut current_str = String::new();
        let mut has_interpolation = false;

        while !self.is_at_end() {
            let ch = self.current_char();
            if ch == '"' {
                self.advance();
                if !has_interpolation {
                    return Ok(TokenType::String(current_str));
                }
                // Push remaining string part
                if !current_str.is_empty() {
                    parts.push((false, current_str));
                }
                return Ok(TokenType::InterpolatedString(parts));
            } else if ch == '\\' {
                self.advance();
                if self.is_at_end() {
                    return Err(LexerError::UnterminatedString);
                }
                let escaped = match self.current_char() {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '\\' => '\\',
                    '"' => '"',
                    '$' => '$',
                    c => {
                        // Unrecognized escape: preserve backslash (PHP behavior)
                        current_str.push('\\');
                        c
                    }
                };
                current_str.push(escaped);
                self.advance();
            } else if ch == '$' && !self.is_at_end() {
                // Check for variable interpolation: $varname
                let next = self.peek();
                if let Some(nc) = next {
                    if nc.is_alphabetic() || nc == '_' {
                        has_interpolation = true;
                        // Push accumulated string
                        if !current_str.is_empty() {
                            parts.push((false, std::mem::take(&mut current_str)));
                        }
                        // Skip $
                        self.advance();
                        // Scan variable name
                        let var_name = self.scan_identifier()?;
                        parts.push((true, var_name));
                        continue;
                    }
                }
                // Not a variable, just a literal $
                current_str.push(ch);
                self.advance();
            } else if ch == '{' && !self.is_at_end() {
                // Check for {$var} interpolation
                let next = self.peek();
                if let Some('$') = next {
                    has_interpolation = true;
                    // Push accumulated string
                    if !current_str.is_empty() {
                        parts.push((false, std::mem::take(&mut current_str)));
                    }
                    self.advance(); // skip {
                    self.advance(); // skip $
                    let var_name = self.scan_identifier()?;
                    // Expect closing }
                    if self.current_char() == '}' {
                        self.advance();
                    }
                    parts.push((true, var_name));
                    continue;
                }
                current_str.push(ch);
                self.advance();
            } else {
                current_str.push(ch);
                self.advance();
            }
        }

        Err(LexerError::UnterminatedString)
    }

    fn scan_single_quoted_string(&mut self) -> Result<TokenType, LexerError> {
        self.advance(); // Skip opening '
        let mut string = String::new();

        while !self.is_at_end() {
            let ch = self.current_char();
            if ch == '\'' {
                self.advance();
                return Ok(TokenType::String(string));
            } else if ch == '\\' {
                self.advance();
                if self.is_at_end() {
                    return Err(LexerError::UnterminatedString);
                }
                let escaped = match self.current_char() {
                    '\'' => '\'',
                    '\\' => '\\',
                    c => {
                        string.push('\\');
                        c
                    }
                };
                string.push(escaped);
                self.advance();
            } else {
                string.push(ch);
                self.advance();
            }
        }

        Err(LexerError::UnterminatedString)
    }
}
