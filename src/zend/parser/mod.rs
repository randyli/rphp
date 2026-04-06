//! Recursive descent parser: transforms a token stream into an Abstract Syntax Tree (AST).

use crate::error::ParseError;
use crate::zend::ast::*;
use crate::zend::lexer::{Token, TokenType};

pub struct Parser {
    tokens: Vec<Token>,
    current: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, current: 0 }
    }

    pub fn parse(&mut self) -> Result<Program, ParseError> {
        let mut statements = Vec::new();

        // Skip <?php if present (for backward compatibility with pure PHP files)
        if self.match_token(&TokenType::PhpOpen) {
            self.advance();
        }

        while !self.is_at_end() && !self.check(&TokenType::Eof) {
            statements.push(self.parse_statement()?);
        }

        Ok(Program { statements })
    }

    fn parse_statement(&mut self) -> Result<Statement, ParseError> {
        // Handle InlineHtml token: convert to echo statement
        if let TokenType::InlineHtml(html) = &self.current_token().token_type {
            let html = html.clone();
            let line = self.current_token().line as u32;
            let column = self.current_token().column as u32;
            self.advance();
            return Ok(Statement {
                kind: StatementKind::Echo(vec![Expr {
                    kind: ExprKind::Literal(Literal::String(html)),
                    line,
                    column,
                }]),
                line,
                column,
            });
        }

        match &self.current_token().token_type {
            TokenType::Echo => self.parse_echo_statement(),
            TokenType::If => self.parse_if_statement(),
            TokenType::While => self.parse_while_statement(),
            TokenType::For => self.parse_for_statement(),
            TokenType::Foreach => self.parse_foreach_statement(),
            TokenType::Function => self.parse_function_declaration(),
            TokenType::Class => self.parse_class_declaration(),
            TokenType::Abstract => self.parse_abstract_class_declaration(),
            TokenType::Interface => self.parse_interface_declaration(),
            TokenType::Trait => self.parse_trait_declaration(),
            TokenType::Enum => self.parse_enum_declaration(),
            TokenType::Return => self.parse_return_statement(),
            TokenType::Break => {
                let line = self.current_token().line as u32;
                let column = self.current_token().column as u32;
                self.advance();
                self.consume(&TokenType::Semicolon, "Expected ';' after 'break'")?;
                Ok(Statement {
                    kind: StatementKind::Break,
                    line,
                    column,
                })
            }
            TokenType::Continue => {
                let line = self.current_token().line as u32;
                let column = self.current_token().column as u32;
                self.advance();
                self.consume(&TokenType::Semicolon, "Expected ';' after 'continue'")?;
                Ok(Statement {
                    kind: StatementKind::Continue,
                    line,
                    column,
                })
            }
            TokenType::Try => self.parse_try_catch_statement(),
            TokenType::Throw => self.parse_throw_statement(),
            TokenType::Namespace => self.parse_namespace_declaration(),
            TokenType::Use => self.parse_use_import_statement(),
            TokenType::Switch => self.parse_switch_statement(),
            TokenType::Do => self.parse_do_while_statement(),
            TokenType::Const => self.parse_const_declaration(),
            TokenType::Global => self.parse_global_statement(),
            TokenType::Include
            | TokenType::IncludeOnce
            | TokenType::Require
            | TokenType::RequireOnce => self.parse_expression_statement(),
            _ => self.parse_expression_statement(),
        }
    }

    fn parse_echo_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'echo'
        let mut exprs = vec![self.parse_expression()?];

        while self.match_token(&TokenType::Comma) {
            self.advance();
            exprs.push(self.parse_expression()?);
        }

        self.consume(&TokenType::Semicolon, "Expected ';' after echo statement")?;
        Ok(Statement {
            kind: StatementKind::Echo(exprs),
            line,
            column,
        })
    }

    fn parse_if_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'if'
        self.consume(&TokenType::OpenParen, "Expected '(' after 'if'")?;
        let condition = self.parse_expression()?;
        self.consume(&TokenType::CloseParen, "Expected ')' after condition")?;

        let then_block = self.parse_block()?;

        let mut elseif_blocks = Vec::new();
        while self.match_token(&TokenType::Elseif) {
            self.advance();
            self.consume(&TokenType::OpenParen, "Expected '(' after 'elseif'")?;
            let elseif_condition = self.parse_expression()?;
            self.consume(&TokenType::CloseParen, "Expected ')' after condition")?;
            let elseif_body = self.parse_block()?;
            elseif_blocks.push((elseif_condition, elseif_body));
        }

        let else_block = if self.match_token(&TokenType::Else) {
            self.advance();
            Some(self.parse_block()?)
        } else {
            None
        };

        Ok(Statement {
            kind: StatementKind::If {
                condition,
                then_block,
                elseif_blocks,
                else_block,
            },
            line,
            column,
        })
    }

    fn parse_while_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'while'
        self.consume(&TokenType::OpenParen, "Expected '(' after 'while'")?;
        let condition = self.parse_expression()?;
        self.consume(&TokenType::CloseParen, "Expected ')' after condition")?;

        let body = self.parse_block()?;

        Ok(Statement {
            kind: StatementKind::While { condition, body },
            line,
            column,
        })
    }

    fn parse_for_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'for'
        self.consume(&TokenType::OpenParen, "Expected '(' after 'for'")?;

        // Parse init expressions (comma-separated)
        let mut init = Vec::new();
        if !self.match_token(&TokenType::Semicolon) {
            loop {
                init.push(self.parse_expression()?);
                if self.match_token(&TokenType::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.consume(&TokenType::Semicolon, "Expected ';' after for init")?;

        let condition = if self.match_token(&TokenType::Semicolon) {
            None
        } else {
            Some(Box::new(self.parse_expression()?))
        };
        self.consume(&TokenType::Semicolon, "Expected ';' after for condition")?;

        // Parse increment expressions (comma-separated)
        let mut increment = Vec::new();
        if !self.match_token(&TokenType::CloseParen) {
            loop {
                increment.push(self.parse_expression()?);
                if self.match_token(&TokenType::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.consume(&TokenType::CloseParen, "Expected ')' after for clauses")?;

        let body = self.parse_block()?;

        Ok(Statement {
            kind: StatementKind::For {
                init,
                condition,
                increment,
                body,
            },
            line,
            column,
        })
    }

    fn parse_foreach_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'foreach'
        self.consume(&TokenType::OpenParen, "Expected '(' after 'foreach'")?;

        // Parse array expression
        let array = self.parse_expression()?;

        self.consume(&TokenType::As, "Expected 'as' in foreach")?;

        // Check if it's key => value form
        let first_var = match &self.current_token().token_type {
            TokenType::Variable(name) => {
                let var_name = name.clone();
                self.advance();
                var_name
            }
            _ => return Err(self.error("Expected variable in foreach")),
        };

        let (key, value) = if self.match_token(&TokenType::DoubleArrow) {
            // foreach ($arr as $key => $value)
            self.advance();
            let value_var = match &self.current_token().token_type {
                TokenType::Variable(name) => {
                    let var_name = name.clone();
                    self.advance();
                    var_name
                }
                _ => return Err(self.error("Expected value variable after '=>'")),
            };
            (Some(first_var), value_var)
        } else {
            // foreach ($arr as $value)
            (None, first_var)
        };

        self.consume(
            &TokenType::CloseParen,
            "Expected ')' after foreach variables",
        )?;

        let body = self.parse_block()?;

        Ok(Statement {
            kind: StatementKind::Foreach {
                array,
                key,
                value,
                body,
            },
            line,
            column,
        })
    }

    fn parse_function_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'function'

        let name = match &self.current_token().token_type {
            TokenType::Identifier(n) => {
                let name = n.clone();
                self.advance();
                name
            }
            _ => return Err(self.error("Expected function name")),
        };

        self.consume(&TokenType::OpenParen, "Expected '(' after function name")?;
        let params = self.parse_parameter_list()?;
        let return_type = self.parse_return_type_decl()?;

        let body = self.parse_block()?;

        Ok(Statement {
            kind: StatementKind::Function {
                name,
                params,
                return_type,
                body,
            },
            line,
            column,
        })
    }

    fn parse_class_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        // Parse attributes before the class (they appear before 'class' keyword)
        let attrs = self.parse_optional_attributes()?;
        // Check that class keyword follows
        self.advance(); // consume 'class'
        self.parse_class_declaration_inner(false, line, column, attrs)
    }

    /// Shared class parser for both regular and abstract classes.
    /// Called after 'class' keyword has been consumed.
    fn parse_class_declaration_inner(
        &mut self,
        is_abstract: bool,
        line: u32,
        column: u32,
        _attributes: Vec<Attribute>,
    ) -> Result<Statement, ParseError> {
        let name = match &self.current_token().token_type {
            TokenType::Identifier(n) => {
                let name = n.clone();
                self.advance();
                name
            }
            _ => return Err(self.error("Expected class name")),
        };

        // Check for 'extends' keyword
        let parent = if self.match_token(&TokenType::Extends) {
            self.advance(); // consume 'extends'
            match &self.current_token().token_type {
                TokenType::Identifier(parent_name) => {
                    let parent = parent_name.clone();
                    self.advance();
                    Some(parent)
                }
                _ => return Err(self.error("Expected parent class name after 'extends'")),
            }
        } else {
            None
        };

        // Check for 'implements' keyword
        let mut interfaces = Vec::new();
        if self.match_token(&TokenType::Implements) {
            self.advance();
            loop {
                match &self.current_token().token_type {
                    TokenType::Identifier(interface_name) => {
                        interfaces.push(interface_name.clone());
                        self.advance();
                    }
                    _ => return Err(self.error("Expected interface name after 'implements'")),
                }
                if !self.match_token(&TokenType::Comma) {
                    break;
                }
                self.advance();
            }
        }

        self.consume(&TokenType::OpenBrace, "Expected '{' after class name")?;

        let mut properties = Vec::new();
        let mut methods = Vec::new();
        let mut used_traits: Vec<String> = Vec::new();

        while !self.match_token(&TokenType::CloseBrace) && !self.is_at_end() {
            // Check for trait use statement: use TraitName1, TraitName2;
            if self.check(&TokenType::Use) {
                self.advance(); // consume 'use'
                loop {
                    if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                        used_traits.push(name.clone());
                        self.advance();
                    } else {
                        return Err(ParseError::UnexpectedToken {
                            expected: "trait name".to_string(),
                            found: format!("{:?}", self.current_token().token_type),
                            line: self.current_token().line,
                            column: self.current_token().column,
                        });
                    }
                    if self.check(&TokenType::Comma) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.consume(&TokenType::Semicolon, "Expected ';' after use statement")?;
                continue;
            }

            // Check for 'abstract' modifier first (can come before visibility: abstract public function)
            let is_abstract_prefix = if self.match_token(&TokenType::Abstract) {
                self.advance();
                true
            } else {
                false
            };

            // Parse attributes for this member
            let member_attrs = self.parse_optional_attributes()?;

            let visibility = self.parse_visibility_modifier()?;

            // Check for 'static' modifier
            let is_static = if self.match_token(&TokenType::Static) {
                self.advance();
                true
            } else {
                false
            };

            // Check for 'abstract' modifier for methods (can also come after visibility: public abstract function)
            let is_abstract = is_abstract_prefix
                || if self.match_token(&TokenType::Abstract) {
                    self.advance();
                    true
                } else {
                    false
                };

            // Check for 'readonly' modifier (properties only)
            let is_readonly = if self.match_token(&TokenType::Readonly) {
                self.advance();
                true
            } else {
                false
            };

            self.parse_class_member(
                visibility,
                is_static,
                is_abstract,
                is_readonly,
                member_attrs,
                &mut properties,
                &mut methods,
            )?;
        }

        self.consume(&TokenType::CloseBrace, "Expected '}' after class body")?;

        Ok(Statement {
            kind: StatementKind::Class {
                name,
                parent,
                interfaces,
                is_abstract,
                traits: used_traits,
                properties,
                methods,
            },
            line,
            column,
        })
    }

    fn parse_return_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'return'

        let value = if self.match_token(&TokenType::Semicolon) {
            None
        } else {
            Some(self.parse_expression()?)
        };

        self.consume(&TokenType::Semicolon, "Expected ';' after return statement")?;
        Ok(Statement {
            kind: StatementKind::Return(value),
            line,
            column,
        })
    }

    fn parse_throw_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'throw'

        let expr = self.parse_expression()?;
        self.consume(&TokenType::Semicolon, "Expected ';' after throw expression")?;

        Ok(Statement {
            kind: StatementKind::Throw(expr),
            line,
            column,
        })
    }

    fn parse_expression_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        let expr = self.parse_expression()?;
        self.consume(&TokenType::Semicolon, "Expected ';' after expression")?;
        Ok(Statement {
            kind: StatementKind::Expression(expr),
            line,
            column,
        })
    }

    fn parse_block(&mut self) -> Result<Vec<Statement>, ParseError> {
        if self.match_token(&TokenType::OpenBrace) {
            self.advance();
            let mut statements = Vec::new();

            while !self.match_token(&TokenType::CloseBrace) && !self.is_at_end() {
                statements.push(self.parse_statement()?);
            }

            self.consume(&TokenType::CloseBrace, "Expected '}' after block")?;
            Ok(statements)
        } else {
            // Single statement
            Ok(vec![self.parse_statement()?])
        }
    }

    fn parse_expression(&mut self) -> Result<Expr, ParseError> {
        self.parse_assignment()
    }

    fn parse_assignment(&mut self) -> Result<Expr, ParseError> {
        let expr = self.parse_ternary()?;

        if self.match_token(&TokenType::Assign) {
            let line = expr.line;
            let column = expr.column;
            self.advance();
            let value = self.parse_assignment()?;

            // Convert [$a, $b] = $arr short syntax to List destructuring
            let target = if let ExprKind::ArrayLiteral { elements } = &expr.kind {
                // Check if all elements are simple values (variables)
                let mut variables: Vec<Option<Box<Expr>>> = Vec::new();
                let mut is_list = true;
                for elem in elements {
                    match elem {
                        ArrayElement::Value(e) => {
                            variables.push(Some(Box::new(e.clone())));
                        }
                        ArrayElement::KeyValue { .. } => {
                            is_list = false;
                            break;
                        }
                    }
                }
                if is_list {
                    Box::new(Expr {
                        kind: ExprKind::List { variables },
                        line,
                        column,
                    })
                } else {
                    Box::new(expr)
                }
            } else {
                Box::new(expr)
            };

            return Ok(Expr {
                kind: ExprKind::Assign {
                    target,
                    value: Box::new(value),
                },
                line,
                column,
            });
        }

        // Compound assignment operators: desugar $x += 1 to $x = $x + 1
        let compound_op = match &self.current_token().token_type {
            TokenType::PlusAssign => Some(BinaryOp::Add),
            TokenType::MinusAssign => Some(BinaryOp::Sub),
            TokenType::MulAssign => Some(BinaryOp::Mul),
            TokenType::DivAssign => Some(BinaryOp::Div),
            TokenType::ModAssign => Some(BinaryOp::Mod),
            TokenType::ConcatAssign => Some(BinaryOp::Concat),
            _ => None,
        };

        if let Some(op) = compound_op {
            let line = expr.line;
            let column = expr.column;
            self.advance();
            let rhs = self.parse_assignment()?;
            return Ok(Expr {
                kind: ExprKind::Assign {
                    target: Box::new(expr.clone()),
                    value: Box::new(Expr {
                        kind: ExprKind::Binary {
                            left: Box::new(expr),
                            op,
                            right: Box::new(rhs),
                        },
                        line,
                        column,
                    }),
                },
                line,
                column,
            });
        }

        Ok(expr)
    }

    fn parse_ternary(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_null_coalesce()?;

        if self.match_token(&TokenType::Question) {
            let line = expr.line;
            let column = expr.column;
            self.advance();
            let then_expr = self.parse_expression()?;
            self.consume(&TokenType::Colon, "Expected ':' in ternary expression")?;
            let else_expr = self.parse_expression()?;
            expr = Expr {
                kind: ExprKind::Ternary {
                    condition: Box::new(expr),
                    then_expr: Box::new(then_expr),
                    else_expr: Box::new(else_expr),
                },
                line,
                column,
            };
        }

        Ok(expr)
    }

    fn parse_null_coalesce(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_logical_or()?;

        while self.match_token(&TokenType::NullCoalesce) {
            let line = left.line;
            let column = left.column;
            self.advance();
            let right = self.parse_logical_or()?;
            left = Expr {
                kind: ExprKind::NullCoalesce {
                    left: Box::new(left),
                    right: Box::new(right),
                },
                line,
                column,
            };
        }

        Ok(left)
    }

    fn parse_logical_or(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_logical_and()?;

        while self.match_token(&TokenType::Or) {
            let line = left.line;
            let column = left.column;
            self.advance();
            let right = self.parse_logical_and()?;
            left = Expr {
                kind: ExprKind::Binary {
                    left: Box::new(left),
                    op: BinaryOp::Or,
                    right: Box::new(right),
                },
                line,
                column,
            };
        }

        Ok(left)
    }

    fn parse_logical_and(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_equality()?;

        while self.match_token(&TokenType::And) {
            let line = left.line;
            let column = left.column;
            self.advance();
            let right = self.parse_equality()?;
            left = Expr {
                kind: ExprKind::Binary {
                    left: Box::new(left),
                    op: BinaryOp::And,
                    right: Box::new(right),
                },
                line,
                column,
            };
        }

        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_comparison()?;

        loop {
            let op = match &self.current_token().token_type {
                TokenType::Eq => BinaryOp::Eq,
                TokenType::NotEq => BinaryOp::NotEq,
                TokenType::Identical => BinaryOp::Identical,
                TokenType::NotIdentical => BinaryOp::NotIdentical,
                _ => break,
            };
            let line = left.line;
            let column = left.column;
            self.advance();
            let right = self.parse_comparison()?;
            left = Expr {
                kind: ExprKind::Binary {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                line,
                column,
            };
        }

        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_concat()?;

        loop {
            let op = match &self.current_token().token_type {
                TokenType::Lt => BinaryOp::Lt,
                TokenType::Gt => BinaryOp::Gt,
                TokenType::Le => BinaryOp::Le,
                TokenType::Ge => BinaryOp::Ge,
                TokenType::Spaceship => BinaryOp::Spaceship,
                TokenType::Instanceof => {
                    // instanceof is parsed here: $obj instanceof ClassName
                    let line = left.line;
                    let column = left.column;
                    self.advance();
                    let class_name = match &self.current_token().token_type {
                        TokenType::Identifier(name) => {
                            let name = name.clone();
                            self.advance();
                            name
                        }
                        _ => return Err(self.error("Expected class name after 'instanceof'")),
                    };
                    left = Expr {
                        kind: ExprKind::Instanceof {
                            expr: Box::new(left),
                            class_name,
                        },
                        line,
                        column,
                    };
                    continue;
                }
                _ => break,
            };
            let line = left.line;
            let column = left.column;
            self.advance();
            let right = self.parse_concat()?;
            left = Expr {
                kind: ExprKind::Binary {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                line,
                column,
            };
        }

        Ok(left)
    }

    fn parse_concat(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_additive()?;

        while self.match_token(&TokenType::Concat) {
            let line = left.line;
            let column = left.column;
            self.advance();
            let right = self.parse_additive()?;
            left = Expr {
                kind: ExprKind::Binary {
                    left: Box::new(left),
                    op: BinaryOp::Concat,
                    right: Box::new(right),
                },
                line,
                column,
            };
        }

        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_multiplicative()?;

        loop {
            let op = match &self.current_token().token_type {
                TokenType::Plus => BinaryOp::Add,
                TokenType::Minus => BinaryOp::Sub,
                _ => break,
            };
            let line = left.line;
            let column = left.column;
            self.advance();
            let right = self.parse_multiplicative()?;
            left = Expr {
                kind: ExprKind::Binary {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                line,
                column,
            };
        }

        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;

        loop {
            let op = match &self.current_token().token_type {
                TokenType::Mul => BinaryOp::Mul,
                TokenType::Div => BinaryOp::Div,
                TokenType::Mod => BinaryOp::Mod,
                _ => break,
            };
            let line = left.line;
            let column = left.column;
            self.advance();
            let right = self.parse_unary()?;
            left = Expr {
                kind: ExprKind::Binary {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                line,
                column,
            };
        }

        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        // Handle type casts: (int), (string), (float), (bool), (array)
        if self.match_token(&TokenType::OpenParen) {
            let cast_type = match &self.peek_token().token_type {
                TokenType::Int => Some(CastType::Int),
                TokenType::Float => Some(CastType::Float),
                TokenType::String_ => Some(CastType::String),
                TokenType::Bool => Some(CastType::Bool),
                TokenType::Array_ => Some(CastType::Array),
                _ => None,
            };

            if let Some(target_type) = cast_type {
                // Check if followed by close paren
                if self
                    .peek_token_at(2)
                    .map_or(false, |t| matches!(t.token_type, TokenType::CloseParen))
                {
                    let line = self.current_token().line as u32;
                    let column = self.current_token().column as u32;
                    self.advance(); // consume '('
                    self.advance(); // consume type keyword
                    self.advance(); // consume ')'
                    let expr = self.parse_unary()?;
                    return Ok(Expr {
                        kind: ExprKind::Cast {
                            target_type,
                            expr: Box::new(expr),
                        },
                        line,
                        column,
                    });
                }
            }
        }

        // Handle prefix ++/--
        match &self.current_token().token_type {
            TokenType::Inc => {
                let line = self.current_token().line as u32;
                let column = self.current_token().column as u32;
                self.advance();
                let operand = self.parse_unary()?;
                return Ok(Expr {
                    kind: ExprKind::PreIncrement(Box::new(operand)),
                    line,
                    column,
                });
            }
            TokenType::Dec => {
                let line = self.current_token().line as u32;
                let column = self.current_token().column as u32;
                self.advance();
                let operand = self.parse_unary()?;
                return Ok(Expr {
                    kind: ExprKind::PreDecrement(Box::new(operand)),
                    line,
                    column,
                });
            }
            _ => {}
        }

        let op = match &self.current_token().token_type {
            TokenType::Not => UnaryOp::Not,
            TokenType::Minus => UnaryOp::Minus,
            TokenType::Plus => UnaryOp::Plus,
            _ => return self.parse_postfix(),
        };
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance();
        let operand = self.parse_unary()?;
        Ok(Expr {
            kind: ExprKind::Unary {
                op,
                operand: Box::new(operand),
            },
            line,
            column,
        })
    }

    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;

        loop {
            match &self.current_token().token_type {
                TokenType::OpenParen => {
                    // Function call
                    if let ExprKind::Variable(name) = &expr.kind {
                        let name = name.clone();
                        let line = expr.line;
                        let column = expr.column;
                        self.advance();
                        let mut args = Vec::new();

                        if !self.match_token(&TokenType::CloseParen) {
                            loop {
                                args.push(self.parse_call_arg()?);
                                if !self.match_token(&TokenType::Comma) {
                                    break;
                                }
                                self.advance();
                            }
                        }

                        self.consume(&TokenType::CloseParen, "Expected ')' after arguments")?;
                        expr = Expr {
                            kind: ExprKind::Call { callee: name, args },
                            line,
                            column,
                        };
                    } else {
                        return Err(self.error("Invalid function call"));
                    }
                }
                TokenType::OpenBracket => {
                    // Array access $arr[index] or array append $arr[]
                    let line = expr.line;
                    let column = expr.column;
                    self.advance();
                    if self.match_token(&TokenType::CloseBracket) {
                        // $arr[] — array append marker
                        self.advance();
                        expr = Expr {
                            kind: ExprKind::ArrayAppend {
                                array: Box::new(expr),
                            },
                            line,
                            column,
                        };
                    } else {
                        let index = self.parse_expression()?;
                        self.consume(&TokenType::CloseBracket, "Expected ']' after array index")?;
                        expr = Expr {
                            kind: ExprKind::ArrayAccess {
                                array: Box::new(expr),
                                index: Box::new(index),
                            },
                            line,
                            column,
                        };
                    }
                }
                TokenType::ObjectOperator => {
                    // Object property access or method call: $obj->property or $obj->method()
                    let line = expr.line;
                    let column = expr.column;
                    self.advance();
                    let member_name = match &self.current_token().token_type {
                        TokenType::Identifier(name) => {
                            let name = name.clone();
                            self.advance();
                            name
                        }
                        _ => return Err(self.error("Expected property or method name after '->'")),
                    };

                    // Check if it's a method call (followed by parentheses)
                    if self.match_token(&TokenType::OpenParen) {
                        // Method call $obj->method()
                        self.advance();
                        let mut args = Vec::new();

                        if !self.match_token(&TokenType::CloseParen) {
                            loop {
                                args.push(self.parse_call_arg()?);
                                if !self.match_token(&TokenType::Comma) {
                                    break;
                                }
                                self.advance();
                            }
                        }

                        self.consume(
                            &TokenType::CloseParen,
                            "Expected ')' after method arguments",
                        )?;
                        expr = Expr {
                            kind: ExprKind::MethodCall {
                                object: Box::new(expr),
                                method: member_name,
                                args,
                            },
                            line,
                            column,
                        };
                    } else {
                        // Property access $obj->property
                        expr = Expr {
                            kind: ExprKind::PropertyAccess {
                                object: Box::new(expr),
                                property: member_name,
                            },
                            line,
                            column,
                        };
                    }
                }
                TokenType::DoubleColon => {
                    // Static member access: ClassName::$property or ClassName::method()
                    let line = expr.line;
                    let column = expr.column;

                    // Extract class name from expr
                    let class_name = match &expr.kind {
                        ExprKind::Variable(name) => {
                            // Can be: ClassName::method() or self::method()
                            name.clone()
                        }
                        _ => return Err(self.error("Expected class name before '::'")),
                    };

                    self.advance(); // consume '::'

                    // Check if it's a static property ($) or static method (identifier)
                    if self.match_token(&TokenType::Dollar) {
                        // Static property with explicit $: ClassName::$property
                        self.advance(); // consume '$'
                        let property_name = match &self.current_token().token_type {
                            TokenType::Identifier(name) => {
                                let name = name.clone();
                                self.advance();
                                name
                            }
                            _ => return Err(self.error("Expected property name after '::$'")),
                        };

                        expr = Expr {
                            kind: ExprKind::StaticPropertyAccess {
                                class_name,
                                property: property_name,
                            },
                            line,
                            column,
                        };
                    } else if let TokenType::Variable(prop_name) =
                        &self.current_token().token_type.clone()
                    {
                        // Static property as Variable token: ClassName::$property
                        let property_name = prop_name.clone();
                        self.advance();

                        expr = Expr {
                            kind: ExprKind::StaticPropertyAccess {
                                class_name,
                                property: property_name,
                            },
                            line,
                            column,
                        };
                    } else {
                        // Could be static method: ClassName::method() or class constant/enum case: ClassName::CONST
                        let const_or_method_name = match &self.current_token().token_type {
                            TokenType::Identifier(name) => {
                                let name = name.clone();
                                self.advance();
                                name
                            }
                            _ => {
                                return Err(
                                    self.error("Expected method or constant name after '::'")
                                )
                            }
                        };

                        // Check if followed by '(' - then it's a method call
                        if self.match_token(&TokenType::OpenParen) {
                            self.consume(
                                &TokenType::OpenParen,
                                "Expected '(' after static method name",
                            )?;
                            let mut args = Vec::new();

                            if !self.match_token(&TokenType::CloseParen) {
                                loop {
                                    args.push(self.parse_call_arg()?);
                                    if !self.match_token(&TokenType::Comma) {
                                        break;
                                    }
                                    self.advance();
                                }
                            }

                            self.consume(
                                &TokenType::CloseParen,
                                "Expected ')' after static method arguments",
                            )?;

                            expr = Expr {
                                kind: ExprKind::StaticMethodCall {
                                    class_name,
                                    method: const_or_method_name,
                                    args,
                                },
                                line,
                                column,
                            };
                        } else {
                            // Class constant or enum case access: ClassName::CONST or EnumName::Case
                            expr = Expr {
                                kind: ExprKind::ClassConst {
                                    class_name,
                                    const_name: const_or_method_name,
                                },
                                line,
                                column,
                            };
                        }
                    }
                }
                TokenType::Inc => {
                    // Postfix increment: $x++
                    let line = expr.line;
                    let column = expr.column;
                    self.advance();
                    expr = Expr {
                        kind: ExprKind::PostIncrement(Box::new(expr)),
                        line,
                        column,
                    };
                }
                TokenType::Dec => {
                    // Postfix decrement: $x--
                    let line = expr.line;
                    let column = expr.column;
                    self.advance();
                    expr = Expr {
                        kind: ExprKind::PostDecrement(Box::new(expr)),
                        line,
                        column,
                    };
                }
                _ => break,
            }
        }

        Ok(expr)
    }

    /// Parse a single call argument, detecting named arguments (name: value).
    fn parse_call_arg(&mut self) -> Result<Expr, ParseError> {
        // Peek ahead: if we see an identifier followed by ':' (but not '::'),
        // treat it as a named argument.
        if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
            // Check if next token is ':' but not '::'
            if let Some(next_token) = self.peek_token_at(1) {
                if next_token.token_type == TokenType::Colon {
                    // Check that it's not followed by another ':' (which would be '::')
                    let after_colon = self.peek_token_at(2);
                    if !after_colon.map_or(false, |t| t.token_type == TokenType::Colon) {
                        // It's a named argument: name: value
                        self.advance(); // consume name
                        self.advance(); // consume ':'
                        let value = self.parse_expression()?;
                        return Ok(Expr {
                            kind: ExprKind::NamedArg {
                                name: name.clone(),
                                value: Box::new(value),
                            },
                            line: self.current_token().line as u32,
                            column: self.current_token().column as u32,
                        });
                    }
                }
            }
        }
        // Regular positional argument
        self.parse_expression()
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;

        match &self.current_token().token_type.clone() {
            TokenType::Include
            | TokenType::IncludeOnce
            | TokenType::Require
            | TokenType::RequireOnce => {
                let include_type = match &self.current_token().token_type {
                    TokenType::Include => IncludeType::Include,
                    TokenType::IncludeOnce => IncludeType::IncludeOnce,
                    TokenType::Require => IncludeType::Require,
                    TokenType::RequireOnce => IncludeType::RequireOnce,
                    _ => unreachable!(),
                };
                self.advance(); // consume include/require keyword
                let path_expr = self.parse_expression()?;
                Ok(Expr {
                    kind: ExprKind::Include {
                        path: Box::new(path_expr),
                        include_type,
                    },
                    line,
                    column,
                })
            }
            TokenType::True => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Literal(Literal::Bool(true)),
                    line,
                    column,
                })
            }
            TokenType::False => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Literal(Literal::Bool(false)),
                    line,
                    column,
                })
            }
            TokenType::Null => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Literal(Literal::Null),
                    line,
                    column,
                })
            }
            TokenType::LNumber(n) => {
                let num = *n;
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Literal(Literal::Long(num)),
                    line,
                    column,
                })
            }
            TokenType::DNumber(n) => {
                let num = *n;
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Literal(Literal::Double(num)),
                    line,
                    column,
                })
            }
            TokenType::String(s) => {
                let string = s.clone();
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Literal(Literal::String(string)),
                    line,
                    column,
                })
            }
            TokenType::InterpolatedString(parts) => {
                let parts = parts.clone();
                self.advance();
                // Build a chain of Concat binary expressions
                let mut exprs: Vec<Expr> = Vec::new();
                for (is_var, content) in &parts {
                    if *is_var {
                        exprs.push(Expr {
                            kind: ExprKind::Variable(content.clone()),
                            line,
                            column,
                        });
                    } else {
                        exprs.push(Expr {
                            kind: ExprKind::Literal(Literal::String(content.clone())),
                            line,
                            column,
                        });
                    }
                }
                // Fold into concat chain: a . b . c
                let mut result = exprs.remove(0);
                for expr in exprs {
                    result = Expr {
                        kind: ExprKind::Binary {
                            left: Box::new(result),
                            op: BinaryOp::Concat,
                            right: Box::new(expr),
                        },
                        line,
                        column,
                    };
                }
                Ok(result)
            }
            TokenType::Variable(name) => {
                let var_name = name.clone();
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Variable(var_name),
                    line,
                    column,
                })
            }
            TokenType::Self_ => {
                // Handle 'self' keyword as a special variable for static member access
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Variable("self".to_string()),
                    line,
                    column,
                })
            }
            TokenType::Identifier(name) => {
                let ident = name.clone();

                // Handle language constructs that look like function calls
                if ident == "isset" {
                    self.advance(); // consume 'isset'
                    self.consume(&TokenType::OpenParen, "Expected '(' after 'isset'")?;
                    let mut args = Vec::new();
                    loop {
                        args.push(self.parse_expression()?);
                        if !self.match_token(&TokenType::Comma) {
                            break;
                        }
                        self.advance();
                    }
                    self.consume(&TokenType::CloseParen, "Expected ')' after isset args")?;
                    return Ok(Expr {
                        kind: ExprKind::Isset { args },
                        line,
                        column,
                    });
                }

                if ident == "empty" {
                    self.advance(); // consume 'empty'
                    self.consume(&TokenType::OpenParen, "Expected '(' after 'empty'")?;
                    let expr = self.parse_expression()?;
                    self.consume(&TokenType::CloseParen, "Expected ')' after empty arg")?;
                    return Ok(Expr {
                        kind: ExprKind::Empty {
                            expr: Box::new(expr),
                        },
                        line,
                        column,
                    });
                }

                if ident == "unset" {
                    self.advance(); // consume 'unset'
                    self.consume(&TokenType::OpenParen, "Expected '(' after 'unset'")?;
                    let mut variables = Vec::new();
                    loop {
                        variables.push(self.parse_expression()?);
                        if !self.match_token(&TokenType::Comma) {
                            break;
                        }
                        self.advance();
                    }
                    self.consume(&TokenType::CloseParen, "Expected ')' after unset args")?;
                    // Return as a special expression that will be wrapped in a statement
                    // Actually unset is a statement but we parse it as an expression here
                    // The expression_statement wrapper will handle the semicolon
                    return Ok(Expr {
                        kind: ExprKind::Call {
                            callee: "__unset".to_string(),
                            args: variables,
                        },
                        line,
                        column,
                    });
                }

                if ident == "list" {
                    self.advance(); // consume 'list'
                    self.consume(&TokenType::OpenParen, "Expected '(' after 'list'")?;
                    let mut variables: Vec<Option<Box<Expr>>> = Vec::new();
                    loop {
                        if self.match_token(&TokenType::Comma) {
                            // Skipped position
                            variables.push(None);
                            self.advance();
                            continue;
                        }
                        if self.match_token(&TokenType::CloseParen) {
                            break;
                        }
                        let expr = self.parse_expression()?;
                        variables.push(Some(Box::new(expr)));
                        if self.match_token(&TokenType::Comma) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.consume(&TokenType::CloseParen, "Expected ')' after list args")?;
                    return Ok(Expr {
                        kind: ExprKind::List { variables },
                        line,
                        column,
                    });
                }

                self.advance();
                Ok(Expr {
                    kind: ExprKind::Variable(ident),
                    line,
                    column,
                })
            }
            TokenType::OpenParen => {
                self.advance();
                let expr = self.parse_expression()?;
                self.consume(&TokenType::CloseParen, "Expected ')' after expression")?;
                Ok(expr)
            }
            TokenType::OpenBracket => {
                // Array literal [1, 2, 3] or ['key' => 'value']
                self.parse_array_literal()
            }
            TokenType::New => {
                // Object creation: new ClassName() or new Namespace\ClassName()
                self.advance(); // consume 'new'

                // Parse qualified name (e.g., App\Models\User)
                let class_name = self.parse_qualified_name()?;

                self.consume(&TokenType::OpenParen, "Expected '(' after class name")?;

                let mut args = Vec::new();
                if !self.match_token(&TokenType::CloseParen) {
                    loop {
                        args.push(self.parse_expression()?);
                        if !self.match_token(&TokenType::Comma) {
                            break;
                        }
                        self.advance();
                    }
                }

                self.consume(
                    &TokenType::CloseParen,
                    "Expected ')' after constructor arguments",
                )?;

                Ok(Expr {
                    kind: ExprKind::New { class_name, args },
                    line,
                    column,
                })
            }
            TokenType::Function => {
                // Anonymous function: function($x) use ($y) { ... }
                self.advance(); // consume 'function'
                self.consume(&TokenType::OpenParen, "Expected '(' after 'function'")?;
                let params = self.parse_parameter_list()?;
                let return_type = self.parse_return_type_decl()?;

                // Parse use clause: use ($x, $y)
                let mut use_vars = Vec::new();
                if self.match_token(&TokenType::Use) {
                    self.advance(); // consume 'use'
                    self.consume(&TokenType::OpenParen, "Expected '(' after 'use'")?;
                    loop {
                        match &self.current_token().token_type {
                            TokenType::Variable(var_name) => {
                                use_vars.push(var_name.clone());
                                self.advance();
                            }
                            _ => return Err(self.error("Expected variable name in use clause")),
                        }
                        if !self.match_token(&TokenType::Comma) {
                            break;
                        }
                        self.advance();
                    }
                    self.consume(&TokenType::CloseParen, "Expected ')' after use clause")?;
                }

                let body = self.parse_block()?;

                Ok(Expr {
                    kind: ExprKind::Closure {
                        params,
                        return_type,
                        use_vars,
                        body,
                    },
                    line,
                    column,
                })
            }
            TokenType::Fn => {
                // Arrow function: fn($x) => $x * 2
                self.advance(); // consume 'fn'
                self.consume(&TokenType::OpenParen, "Expected '(' after 'fn'")?;
                let params = self.parse_parameter_list()?;
                let return_type = self.parse_return_type_decl()?;

                self.consume(
                    &TokenType::DoubleArrow,
                    "Expected '=>' after arrow function parameters",
                )?;

                let expr = self.parse_expression()?;

                Ok(Expr {
                    kind: ExprKind::ArrowFunction {
                        params,
                        return_type,
                        expr: Box::new(expr),
                    },
                    line,
                    column,
                })
            }
            TokenType::Match => {
                // Match expression: match($x) { 1 => 'one', default => 'other' }
                self.advance(); // consume 'match'
                self.consume(&TokenType::OpenParen, "Expected '(' after 'match'")?;
                let match_expr = self.parse_expression()?;
                self.consume(
                    &TokenType::CloseParen,
                    "Expected ')' after match expression",
                )?;
                self.consume(&TokenType::OpenBrace, "Expected '{' after match expression")?;

                let mut arms = Vec::new();
                loop {
                    if self.match_token(&TokenType::CloseBrace) {
                        break;
                    }

                    // Check for 'default'
                    let is_default = if self.match_token(&TokenType::Default) {
                        self.advance();
                        true
                    } else {
                        false
                    };

                    // Parse patterns (comma-separated values for multi-match)
                    let mut patterns = Vec::new();
                    if !is_default {
                        loop {
                            patterns.push(self.parse_expression()?);
                            if self.match_token(&TokenType::Comma) {
                                self.advance();
                                // Check if next token is '=>' (end of patterns) or another expression
                                if self.match_token(&TokenType::DoubleArrow) {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                    }

                    self.consume(&TokenType::DoubleArrow, "Expected '=>' in match arm")?;
                    let body = self.parse_expression()?;

                    arms.push(MatchArm {
                        patterns,
                        is_default,
                        body,
                    });

                    // Optional trailing comma
                    if self.match_token(&TokenType::Comma) {
                        self.advance();
                    }
                }

                self.consume(
                    &TokenType::CloseBrace,
                    "Expected '}' after match expression",
                )?;

                Ok(Expr {
                    kind: ExprKind::Match {
                        expr: Box::new(match_expr),
                        arms,
                    },
                    line,
                    column,
                })
            }
            _ => Err(self.error("Expected expression")),
        }
    }

    fn parse_array_literal(&mut self) -> Result<Expr, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.consume(&TokenType::OpenBracket, "Expected '['")?;

        let mut elements = Vec::new();

        if !self.match_token(&TokenType::CloseBracket) {
            loop {
                let first_expr = self.parse_expression()?;

                // Check if it's a key-value pair (key => value)
                if self.match_token(&TokenType::DoubleArrow) {
                    self.advance();
                    let value = self.parse_expression()?;
                    elements.push(crate::zend::ast::ArrayElement::KeyValue {
                        key: first_expr,
                        value,
                    });
                } else {
                    elements.push(crate::zend::ast::ArrayElement::Value(first_expr));
                }

                if !self.match_token(&TokenType::Comma) {
                    break;
                }
                self.advance();

                // Allow trailing comma
                if self.match_token(&TokenType::CloseBracket) {
                    break;
                }
            }
        }

        self.consume(
            &TokenType::CloseBracket,
            "Expected ']' after array elements",
        )?;
        Ok(Expr {
            kind: ExprKind::ArrayLiteral { elements },
            line,
            column,
        })
    }

    // Helper methods
    fn current_token(&self) -> &Token {
        &self.tokens[self.current]
    }

    fn peek_token(&self) -> &Token {
        if self.current + 1 < self.tokens.len() {
            &self.tokens[self.current + 1]
        } else {
            &self.tokens[self.tokens.len() - 1] // EOF
        }
    }

    fn peek_token_at(&self, offset: usize) -> Option<&Token> {
        let idx = self.current + offset;
        if idx < self.tokens.len() {
            Some(&self.tokens[idx])
        } else {
            None
        }
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.tokens.len()
    }

    fn advance(&mut self) {
        if !self.is_at_end() {
            self.current += 1;
        }
    }

    fn check(&self, token_type: &TokenType) -> bool {
        if self.is_at_end() {
            return false;
        }
        std::mem::discriminant(&self.current_token().token_type)
            == std::mem::discriminant(token_type)
    }

    fn match_token(&self, token_type: &TokenType) -> bool {
        self.check(token_type)
    }

    fn consume(&mut self, token_type: &TokenType, message: &str) -> Result<(), ParseError> {
        if self.check(token_type) {
            self.advance();
            Ok(())
        } else {
            Err(self.error(message))
        }
    }

    fn error(&self, message: &str) -> ParseError {
        let token = self.current_token();
        ParseError::UnexpectedToken {
            expected: message.to_string(),
            found: format!("{:?}", token.token_type),
            line: token.line,
            column: token.column,
        }
    }

    /// Parse a parenthesized parameter list: `(type $param, type $param, ...)`
    /// Used by function declarations, class/trait/interface methods, closures, and arrow functions.
    /// The opening `(` must already be consumed. This method consumes through the closing `)`.
    fn parse_parameter_list(&mut self) -> Result<Vec<Parameter>, ParseError> {
        let mut params = Vec::new();
        if !self.match_token(&TokenType::CloseParen) {
            loop {
                // Check for constructor property promotion: visibility [readonly] [type] $name
                let visibility = match &self.current_token().token_type {
                    TokenType::Public => {
                        let vis = Visibility::Public;
                        self.advance();
                        Some(vis)
                    }
                    TokenType::Private => {
                        let vis = Visibility::Private;
                        self.advance();
                        Some(vis)
                    }
                    TokenType::Protected => {
                        let vis = Visibility::Protected;
                        self.advance();
                        Some(vis)
                    }
                    _ => None,
                };

                let is_readonly = if visibility.is_some()
                    && self.current_token().token_type == TokenType::Readonly
                {
                    self.advance();
                    true
                } else {
                    false
                };

                let type_decl = if self.is_type_keyword() {
                    Some(self.parse_type_declaration()?)
                } else {
                    None
                };

                match &self.current_token().token_type {
                    TokenType::Variable(var_name) => {
                        let param_name = var_name.clone();
                        self.advance();

                        // Parse default value
                        let default_value = if self.match_token(&TokenType::Assign) {
                            self.advance();
                            Some(self.parse_expression()?)
                        } else {
                            None
                        };

                        params.push(Parameter {
                            name: param_name,
                            type_decl,
                            default_value,
                            visibility,
                            is_readonly,
                            attributes: Vec::new(), // TODO: parse attributes before params
                        });
                    }
                    _ => return Err(self.error("Expected parameter name")),
                }

                if !self.match_token(&TokenType::Comma) {
                    break;
                }
                self.advance();
            }
        }
        self.consume(&TokenType::CloseParen, "Expected ')' after parameters")?;
        Ok(params)
    }

    /// Parse a single attribute: ClassName(args) or just ClassName
    fn parse_attribute(&mut self) -> Result<Attribute, ParseError> {
        let class_name =
            if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                let n = name.clone();
                self.advance();
                n
            } else {
                return Err(self.error("Expected attribute class name"));
            };

        let mut args = Vec::new();
        if self.match_token(&TokenType::OpenParen) {
            self.advance(); // consume '('
            if !self.match_token(&TokenType::CloseParen) {
                loop {
                    args.push(self.parse_expression()?);
                    if !self.match_token(&TokenType::Comma) {
                        break;
                    }
                    self.advance();
                }
            }
            self.consume(
                &TokenType::CloseParen,
                "Expected ')' after attribute arguments",
            )?;
        }

        Ok(Attribute { class_name, args })
    }

    /// Parse attribute list: #[Attr1, Attr2(args), ...]
    /// Returns Vec of parsed attributes. Consumes through the closing ']'.
    fn parse_attribute_list(&mut self) -> Result<Vec<Attribute>, ParseError> {
        // HashOpen already consumed, now we're at the first attribute
        let mut attrs = Vec::new();
        loop {
            attrs.push(self.parse_attribute()?);
            if self.match_token(&TokenType::Comma) {
                self.advance(); // consume ','
            } else {
                break;
            }
        }
        self.consume(
            &TokenType::CloseBracket,
            "Expected ']' after attribute list",
        )?;
        Ok(attrs)
    }

    /// Parse optional attribute lists before a declaration.
    /// Returns all attributes found (multiple #[...] lines are allowed).
    fn parse_optional_attributes(&mut self) -> Result<Vec<Attribute>, ParseError> {
        let mut attrs = Vec::new();
        while self.match_token(&TokenType::HashOpen) {
            self.advance(); // consume '#['
            attrs.extend(self.parse_attribute_list()?);
        }
        Ok(attrs)
    }

    /// Parse an optional return type declaration after `)`: `: type`
    /// Returns `None` if no colon follows.
    fn parse_return_type_decl(&mut self) -> Result<Option<TypeDeclaration>, ParseError> {
        if self.match_token(&TokenType::Colon) {
            self.advance();
            Ok(Some(self.parse_type_declaration()?))
        } else {
            Ok(None)
        }
    }

    /// Parse a visibility modifier: `public`, `private`, or `protected`.
    /// Returns an error if the current token is not a visibility keyword.
    fn parse_visibility_modifier(&mut self) -> Result<Visibility, ParseError> {
        match &self.current_token().token_type {
            TokenType::Public => {
                self.advance();
                Ok(Visibility::Public)
            }
            TokenType::Private => {
                self.advance();
                Ok(Visibility::Private)
            }
            TokenType::Protected => {
                self.advance();
                Ok(Visibility::Protected)
            }
            _ => Err(self.error("Expected visibility modifier (public, private, protected)")),
        }
    }

    /// Parse a class member (method or property) after visibility/static/abstract/readonly modifiers
    /// have been consumed. Used by both class and abstract class declarations.
    fn parse_class_member(
        &mut self,
        visibility: Visibility,
        is_static: bool,
        is_abstract: bool,
        is_readonly: bool,
        attributes: Vec<Attribute>,
        properties: &mut Vec<Property>,
        methods: &mut Vec<Method>,
    ) -> Result<(), ParseError> {
        // Check for type declaration before variable
        let type_decl = if self.is_type_keyword() {
            Some(self.parse_type_declaration()?)
        } else {
            None
        };

        // Check if it's a method (function keyword) or property ($variable)
        if self.match_token(&TokenType::Function) {
            // Parse method
            self.advance(); // consume 'function'

            let method_name = match &self.current_token().token_type {
                TokenType::Identifier(n) => {
                    let name = n.clone();
                    self.advance();
                    name
                }
                _ => return Err(self.error("Expected method name")),
            };

            self.consume(&TokenType::OpenParen, "Expected '(' after method name")?;
            let params = self.parse_parameter_list()?;
            let return_type = self.parse_return_type_decl()?;

            // Abstract methods have no body (just semicolon)
            let body = if is_abstract {
                self.consume(
                    &TokenType::Semicolon,
                    "Expected ';' after abstract method declaration",
                )?;
                Vec::new()
            } else {
                self.parse_block()?
            };

            methods.push(Method {
                visibility,
                is_static,
                is_abstract,
                name: method_name,
                params,
                return_type,
                body,
                attributes,
            });
        } else if let TokenType::Variable(var_name) = &self.current_token().token_type {
            // Parse property
            let prop_name = var_name.clone();
            self.advance();

            let default_value = if self.match_token(&TokenType::Assign) {
                self.advance();
                Some(self.parse_expression()?)
            } else {
                None
            };

            self.consume(
                &TokenType::Semicolon,
                "Expected ';' after property declaration",
            )?;

            properties.push(Property {
                visibility,
                is_static,
                is_readonly,
                name: prop_name,
                type_decl,
                default_value,
                attributes,
            });
        } else {
            return Err(self.error("Expected method or property declaration"));
        }

        Ok(())
    }

    /// Parse type declaration: int, string, ?int, int|string, etc.
    fn parse_type_declaration(&mut self) -> Result<TypeDeclaration, ParseError> {
        // Handle nullable type: ?int, ?string
        let nullable = if self.match_token(&TokenType::Question) {
            self.advance();
            true
        } else {
            false
        };

        // Parse base type or first type in union
        let base_type = self.parse_simple_type()?;

        // If nullable, wrap in Nullable
        if nullable {
            return Ok(TypeDeclaration::Nullable(Box::new(base_type)));
        }

        // Check for union type: int|string|float
        if self.match_token(&TokenType::Pipe) {
            let mut types = vec![base_type];

            while self.match_token(&TokenType::Pipe) {
                self.advance();
                types.push(self.parse_simple_type()?);
            }

            return Ok(TypeDeclaration::Union(types));
        }

        Ok(base_type)
    }

    /// Parse a simple (non-nullable, non-union) type
    fn parse_simple_type(&mut self) -> Result<TypeDeclaration, ParseError> {
        let type_decl = match &self.current_token().token_type {
            TokenType::Int => TypeDeclaration::Int,
            TokenType::Float => TypeDeclaration::Float,
            TokenType::String_ => TypeDeclaration::String,
            TokenType::Bool => TypeDeclaration::Bool,
            TokenType::Array_ => TypeDeclaration::Array,
            TokenType::Object => TypeDeclaration::Object,
            TokenType::Void => TypeDeclaration::Void,
            TokenType::Mixed => TypeDeclaration::Mixed,
            TokenType::Identifier(name) => {
                // Class type: ClassName
                TypeDeclaration::Class(name.clone())
            }
            _ => {
                return Err(self.error("Expected type declaration"));
            }
        };

        self.advance();
        Ok(type_decl)
    }

    /// Check if current token is a type keyword or class name
    fn is_type_keyword(&self) -> bool {
        matches!(
            &self.current_token().token_type,
            TokenType::Int
                | TokenType::Float
                | TokenType::String_
                | TokenType::Bool
                | TokenType::Array_
                | TokenType::Object
                | TokenType::Void
                | TokenType::Mixed
                | TokenType::Question  // nullable type
                | TokenType::Identifier(_) // class name
        )
    }

    /// Parse abstract class declaration: consumes 'abstract' then delegates to shared class parser
    fn parse_abstract_class_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        let attrs = self.parse_optional_attributes()?;
        self.advance(); // consume 'abstract'
        self.consume(&TokenType::Class, "Expected 'class' after 'abstract'")?;
        self.parse_class_declaration_inner(true, line, column, attrs)
    }

    /// Parse interface declaration
    fn parse_interface_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'interface'

        let name = match &self.current_token().token_type {
            TokenType::Identifier(n) => {
                let name = n.clone();
                self.advance();
                name
            }
            _ => return Err(self.error("Expected interface name")),
        };

        // Check for 'extends' keyword (interfaces can extend multiple interfaces)
        let mut extends = Vec::new();
        if self.match_token(&TokenType::Extends) {
            self.advance();
            loop {
                match &self.current_token().token_type {
                    TokenType::Identifier(parent_name) => {
                        extends.push(parent_name.clone());
                        self.advance();
                    }
                    _ => return Err(self.error("Expected parent interface name after 'extends'")),
                }
                if !self.match_token(&TokenType::Comma) {
                    break;
                }
                self.advance();
            }
        }

        self.consume(&TokenType::OpenBrace, "Expected '{' after interface name")?;

        let mut methods = Vec::new();

        while !self.match_token(&TokenType::CloseBrace) && !self.is_at_end() {
            // Interface methods are always public
            self.consume(&TokenType::Public, "Expected 'public' in interface method")?;
            self.consume(&TokenType::Function, "Expected 'function' in interface")?;

            let method_name = match &self.current_token().token_type {
                TokenType::Identifier(n) => {
                    let name = n.clone();
                    self.advance();
                    name
                }
                _ => return Err(self.error("Expected method name")),
            };

            self.consume(&TokenType::OpenParen, "Expected '(' after method name")?;
            let params = self.parse_parameter_list()?;
            let return_type = self.parse_return_type_decl()?;

            self.consume(
                &TokenType::Semicolon,
                "Expected ';' after interface method declaration",
            )?;

            methods.push(InterfaceMethod {
                name: method_name,
                params,
                return_type,
            });
        }

        self.consume(&TokenType::CloseBrace, "Expected '}' after interface body")?;

        Ok(Statement {
            kind: StatementKind::Interface {
                name,
                extends,
                methods,
            },
            line,
            column,
        })
    }

    fn parse_trait_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'trait'

        // Parse trait name
        let name = if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
            let n = name.clone();
            self.advance();
            n
        } else {
            return Err(ParseError::UnexpectedToken {
                expected: "trait name".to_string(),
                found: format!("{:?}", self.current_token().token_type),
                line: self.current_token().line,
                column: self.current_token().column,
            });
        };

        self.consume(&TokenType::OpenBrace, "Expected '{' after trait name")?;

        let mut properties = Vec::new();
        let mut methods = Vec::new();

        // Parse trait body (same as class body but no abstract methods)
        while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
            let visibility = self.parse_visibility_modifier()?;

            // Check for static
            let is_static = if self.check(&TokenType::Static) {
                self.advance();
                true
            } else {
                false
            };

            // Check for optional type declaration before property or function keyword
            if self.check(&TokenType::Function) {
                // Method
                self.advance(); // consume 'function'
                let method_name =
                    if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                        let n = name.clone();
                        self.advance();
                        n
                    } else {
                        return Err(ParseError::UnexpectedToken {
                            expected: "method name".to_string(),
                            found: format!("{:?}", self.current_token().token_type),
                            line: self.current_token().line,
                            column: self.current_token().column,
                        });
                    };

                self.consume(&TokenType::OpenParen, "Expected '(' after method name")?;
                let params = self.parse_parameter_list()?;
                let return_type = self.parse_return_type_decl()?;

                // Parse method body
                self.consume(&TokenType::OpenBrace, "Expected '{' for method body")?;
                let mut body = Vec::new();
                while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
                    body.push(self.parse_statement()?);
                }
                self.consume(&TokenType::CloseBrace, "Expected '}' after method body")?;

                methods.push(Method {
                    visibility,
                    is_static,
                    is_abstract: false,
                    name: method_name,
                    params,
                    return_type,
                    body,
                    attributes: Vec::new(),
                });
            } else {
                // Property: [type] $name [= default];
                let type_decl = if self.is_type_keyword() {
                    Some(self.parse_type_declaration()?)
                } else {
                    None
                };

                if let TokenType::Variable(var_name) = &self.current_token().token_type.clone() {
                    let prop_name = var_name.clone();
                    self.advance();

                    let default_value = if self.check(&TokenType::Assign) {
                        self.advance();
                        Some(self.parse_expression()?)
                    } else {
                        None
                    };

                    self.consume(&TokenType::Semicolon, "Expected ';' after property")?;

                    properties.push(Property {
                        visibility,
                        is_static,
                        is_readonly: false,
                        name: prop_name,
                        type_decl,
                        default_value,
                        attributes: Vec::new(),
                    });
                } else {
                    return Err(ParseError::UnexpectedToken {
                        expected: "property or method".to_string(),
                        found: format!("{:?}", self.current_token().token_type),
                        line: self.current_token().line,
                        column: self.current_token().column,
                    });
                }
            }
        }

        self.consume(&TokenType::CloseBrace, "Expected '}' after trait body")?;

        Ok(Statement {
            kind: StatementKind::Trait {
                name,
                properties,
                methods,
            },
            line,
            column,
        })
    }

    fn parse_enum_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'enum'

        // Parse enum name
        let name = if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
            let n = name.clone();
            self.advance();
            n
        } else {
            return Err(ParseError::UnexpectedToken {
                expected: "enum name".to_string(),
                found: format!("{:?}", self.current_token().token_type),
                line: self.current_token().line,
                column: self.current_token().column,
            });
        };

        // Optional backed enum: `: int` or `: string`
        let mut backing_type = None;
        if self.match_token(&TokenType::Colon) {
            self.advance(); // consume ':'
            match &self.current_token().token_type {
                TokenType::Int => {
                    backing_type = Some(BackedType::Int);
                    self.advance();
                }
                TokenType::String_ => {
                    backing_type = Some(BackedType::String);
                    self.advance();
                }
                _ => {
                    return Err(ParseError::UnexpectedToken {
                        expected: "int or string".to_string(),
                        found: format!("{:?}", self.current_token().token_type),
                        line: self.current_token().line,
                        column: self.current_token().column,
                    });
                }
            }
        }

        self.consume(&TokenType::OpenBrace, "Expected '{' after enum name")?;

        let mut cases = Vec::new();
        while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
            // Parse 'case' keyword
            if self.match_token(&TokenType::Case) {
                self.advance(); // consume 'case'
            }

            // Parse case name
            let case_name =
                if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                    let n = name.clone();
                    self.advance();
                    n
                } else {
                    return Err(ParseError::UnexpectedToken {
                        expected: "case name".to_string(),
                        found: format!("{:?}", self.current_token().token_type),
                        line: self.current_token().line,
                        column: self.current_token().column,
                    });
                };

            // Optional value for backed enum: `= expr`
            let value = if self.match_token(&TokenType::Assign) {
                self.advance(); // consume '='
                Some(self.parse_expression()?)
            } else {
                None
            };

            cases.push(EnumCase {
                name: case_name,
                value,
            });
            self.consume(&TokenType::Semicolon, "Expected ';' after enum case")?;
        }

        self.consume(&TokenType::CloseBrace, "Expected '}' after enum body")?;

        Ok(Statement {
            kind: StatementKind::Enum {
                name,
                backing_type,
                cases,
            },
            line,
            column,
        })
    }

    fn parse_try_catch_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'try'

        // Parse try block
        self.consume(&TokenType::OpenBrace, "Expected '{' after 'try'")?;
        let mut try_block = Vec::new();
        while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
            try_block.push(self.parse_statement()?);
        }
        self.consume(&TokenType::CloseBrace, "Expected '}' after try block")?;

        // Parse catch clauses
        let mut catches = Vec::new();
        while self.check(&TokenType::Catch) {
            self.advance(); // consume 'catch'
            self.consume(&TokenType::OpenParen, "Expected '(' after 'catch'")?;

            // Parse exception type(s): catch (Exception | RuntimeException $e)
            let mut types = Vec::new();
            // First type name
            if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                types.push(name.clone());
                self.advance();
            } else {
                return Err(ParseError::UnexpectedToken {
                    expected: "exception class name".to_string(),
                    found: format!("{:?}", self.current_token().token_type),
                    line: self.current_token().line,
                    column: self.current_token().column,
                });
            }

            // Additional types with | separator
            while self.check(&TokenType::Pipe) {
                self.advance(); // consume '|'
                if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
                    types.push(name.clone());
                    self.advance();
                } else {
                    return Err(ParseError::UnexpectedToken {
                        expected: "exception class name".to_string(),
                        found: format!("{:?}", self.current_token().token_type),
                        line: self.current_token().line,
                        column: self.current_token().column,
                    });
                }
            }

            // Parse variable name: $e
            let variable =
                if let TokenType::Variable(name) = &self.current_token().token_type.clone() {
                    let v = name.clone();
                    self.advance();
                    v
                } else {
                    return Err(ParseError::UnexpectedToken {
                        expected: "variable".to_string(),
                        found: format!("{:?}", self.current_token().token_type),
                        line: self.current_token().line,
                        column: self.current_token().column,
                    });
                };

            self.consume(
                &TokenType::CloseParen,
                "Expected ')' after catch declaration",
            )?;

            // Parse catch body
            self.consume(
                &TokenType::OpenBrace,
                "Expected '{' after catch declaration",
            )?;
            let mut body = Vec::new();
            while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
                body.push(self.parse_statement()?);
            }
            self.consume(&TokenType::CloseBrace, "Expected '}' after catch block")?;

            catches.push(CatchClause {
                types,
                variable,
                body,
            });
        }

        // Parse optional finally block
        let finally_block = if self.check(&TokenType::Finally) {
            self.advance(); // consume 'finally'
            self.consume(&TokenType::OpenBrace, "Expected '{' after 'finally'")?;
            let mut block = Vec::new();
            while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
                block.push(self.parse_statement()?);
            }
            self.consume(&TokenType::CloseBrace, "Expected '}' after finally block")?;
            Some(block)
        } else {
            None
        };

        // Validate: must have at least one catch or a finally
        if catches.is_empty() && finally_block.is_none() {
            return Err(ParseError::InvalidSyntax(
                "try must have at least one catch or finally block".to_string(),
            ));
        }

        Ok(Statement {
            kind: StatementKind::TryCatch {
                try_block,
                catches,
                finally_block,
            },
            line,
            column,
        })
    }

    fn parse_namespace_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'namespace'

        // Parse qualified name: Foo\Bar\Baz
        let name = self.parse_qualified_name()?;

        self.consume(
            &TokenType::Semicolon,
            "Expected ';' after namespace declaration",
        )?;

        Ok(Statement {
            kind: StatementKind::NamespaceDecl { name },
            line,
            column,
        })
    }

    fn parse_use_import_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'use'

        // Parse the fully qualified name
        let fqn = self.parse_qualified_name()?;

        // Check for 'as Alias'
        let alias = if self.check(&TokenType::As) {
            self.advance(); // consume 'as'
            if let TokenType::Identifier(alias_name) = &self.current_token().token_type.clone() {
                let a = alias_name.clone();
                self.advance();
                Some(a)
            } else {
                return Err(self.error("Expected alias name after 'as'"));
            }
        } else {
            None
        };

        self.consume(&TokenType::Semicolon, "Expected ';' after use statement")?;

        Ok(Statement {
            kind: StatementKind::UseImport { fqn, alias },
            line,
            column,
        })
    }

    fn parse_qualified_name(&mut self) -> Result<String, ParseError> {
        let mut name = String::new();

        // Optional leading backslash for absolute names
        if self.check(&TokenType::Backslash) {
            name.push('\\');
            self.advance();
        }

        // First identifier
        match &self.current_token().token_type {
            TokenType::Identifier(ident) => {
                name.push_str(ident);
                self.advance();
            }
            _ => return Err(self.error("Expected namespace name")),
        }

        // Subsequent \Identifier segments
        while self.check(&TokenType::Backslash) {
            self.advance(); // consume '\'
            name.push('\\');
            match &self.current_token().token_type {
                TokenType::Identifier(ident) => {
                    name.push_str(ident);
                    self.advance();
                }
                _ => return Err(self.error("Expected identifier after '\\'")),
            }
        }

        Ok(name)
    }

    fn parse_switch_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'switch'
        self.consume(&TokenType::OpenParen, "Expected '(' after 'switch'")?;
        let expr = self.parse_expression()?;
        self.consume(
            &TokenType::CloseParen,
            "Expected ')' after switch expression",
        )?;
        self.consume(&TokenType::OpenBrace, "Expected '{' after switch")?;

        let mut cases = Vec::new();
        let mut default = None;

        while !self.match_token(&TokenType::CloseBrace) && !self.match_token(&TokenType::Eof) {
            if self.match_token(&TokenType::Case) {
                self.advance(); // consume 'case'
                let case_value = self.parse_expression()?;
                self.consume(&TokenType::Colon, "Expected ':' after case value")?;

                let mut body = Vec::new();
                while !self.match_token(&TokenType::Case)
                    && !self.match_token(&TokenType::Default)
                    && !self.match_token(&TokenType::CloseBrace)
                {
                    if self.match_token(&TokenType::Break) {
                        // In switch context, break ends the case
                        self.advance();
                        self.consume(&TokenType::Semicolon, "Expected ';' after 'break'")?;
                        break;
                    }
                    body.push(self.parse_statement()?);
                }

                cases.push(SwitchCase {
                    value: case_value,
                    body,
                });
            } else if self.match_token(&TokenType::Default) {
                self.advance(); // consume 'default'
                self.consume(&TokenType::Colon, "Expected ':' after 'default'")?;

                let mut body = Vec::new();
                while !self.match_token(&TokenType::Case)
                    && !self.match_token(&TokenType::CloseBrace)
                {
                    if self.match_token(&TokenType::Break) {
                        self.advance();
                        self.consume(&TokenType::Semicolon, "Expected ';' after 'break'")?;
                        break;
                    }
                    body.push(self.parse_statement()?);
                }

                default = Some(body);
            } else {
                return Err(self.error("Expected 'case' or 'default' in switch body"));
            }
        }

        self.consume(&TokenType::CloseBrace, "Expected '}' after switch body")?;

        Ok(Statement {
            kind: StatementKind::Switch {
                expr,
                cases,
                default,
            },
            line,
            column,
        })
    }

    fn parse_do_while_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'do'

        let body = self.parse_block()?;

        self.consume(&TokenType::While, "Expected 'while' after do block")?;
        self.consume(&TokenType::OpenParen, "Expected '(' after 'while'")?;
        let condition = self.parse_expression()?;
        self.consume(&TokenType::CloseParen, "Expected ')' after condition")?;
        self.consume(
            &TokenType::Semicolon,
            "Expected ';' after do-while condition",
        )?;

        Ok(Statement {
            kind: StatementKind::DoWhile { body, condition },
            line,
            column,
        })
    }

    fn parse_const_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'const'

        let name = match &self.current_token().token_type {
            TokenType::Identifier(n) => {
                let n = n.clone();
                self.advance();
                n
            }
            _ => return Err(self.error("Expected constant name after 'const'")),
        };

        self.consume(&TokenType::Assign, "Expected '=' after constant name")?;
        let value = self.parse_expression()?;
        self.consume(&TokenType::Semicolon, "Expected ';' after constant value")?;

        Ok(Statement {
            kind: StatementKind::ConstDecl { name, value },
            line,
            column,
        })
    }

    fn parse_global_statement(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'global'

        let mut variables = Vec::new();
        loop {
            if let TokenType::Variable(name) = &self.current_token().token_type.clone() {
                variables.push(name.clone());
                self.advance();
            } else {
                return Err(self.error("Expected variable name in global declaration"));
            }

            if !self.match_token(&TokenType::Comma) {
                break;
            }
            self.advance(); // consume ','
        }

        self.consume(
            &TokenType::Semicolon,
            "Expected ';' after global declaration",
        )?;

        Ok(Statement {
            kind: StatementKind::Global { variables },
            line,
            column,
        })
    }
}
