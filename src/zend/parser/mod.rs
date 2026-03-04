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

        // Skip <?php if present
        if self.match_token(&TokenType::PhpOpen) {
            self.advance();
        }

        while !self.is_at_end() && !self.check(&TokenType::Eof) {
            statements.push(self.parse_statement()?);
        }

        Ok(Program { statements })
    }

    fn parse_statement(&mut self) -> Result<Statement, ParseError> {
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
            TokenType::Include | TokenType::IncludeOnce |
            TokenType::Require | TokenType::RequireOnce => self.parse_expression_statement(),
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

        let init = if self.match_token(&TokenType::Semicolon) {
            None
        } else {
            Some(Box::new(self.parse_expression()?))
        };
        self.consume(&TokenType::Semicolon, "Expected ';' after for init")?;

        let condition = if self.match_token(&TokenType::Semicolon) {
            None
        } else {
            Some(Box::new(self.parse_expression()?))
        };
        self.consume(&TokenType::Semicolon, "Expected ';' after for condition")?;

        let increment = if self.match_token(&TokenType::CloseParen) {
            None
        } else {
            Some(Box::new(self.parse_expression()?))
        };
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

        self.consume(&TokenType::CloseParen, "Expected ')' after foreach variables")?;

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

        let mut params = Vec::new();
        if !self.match_token(&TokenType::CloseParen) {
            loop {
                // Check if parameter has type declaration
                let type_decl = if self.is_type_keyword() {
                    Some(self.parse_type_declaration()?)
                } else {
                    None
                };

                match &self.current_token().token_type {
                    TokenType::Variable(var_name) => {
                        let param_name = var_name.clone();
                        self.advance();
                        params.push(Parameter {
                            name: param_name,
                            type_decl,
                            default_value: None,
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

        // Parse return type: function foo(): int
        let return_type = if self.match_token(&TokenType::Colon) {
            self.advance();
            Some(self.parse_type_declaration()?)
        } else {
            None
        };

        let body = self.parse_block()?;

        Ok(Statement {
            kind: StatementKind::Function { name, params, return_type, body },
            line,
            column,
        })
    }

    fn parse_class_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'class'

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

            // Parse visibility modifier
            let visibility = match &self.current_token().token_type {
                TokenType::Public => {
                    self.advance();
                    Visibility::Public
                }
                TokenType::Private => {
                    self.advance();
                    Visibility::Private
                }
                TokenType::Protected => {
                    self.advance();
                    Visibility::Protected
                }
                _ => return Err(self.error("Expected visibility modifier (public, private, protected)")),
            };

            // Check for 'static' modifier
            let is_static = if self.match_token(&TokenType::Static) {
                self.advance();
                true
            } else {
                false
            };

            // Check for 'abstract' modifier for methods (can also come after visibility: public abstract function)
            let is_abstract = is_abstract_prefix || if self.match_token(&TokenType::Abstract) {
                self.advance();
                true
            } else {
                false
            };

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

                let mut params = Vec::new();
                if !self.match_token(&TokenType::CloseParen) {
                    loop {
                        // Check if parameter has type declaration
                        let type_decl = if self.is_type_keyword() {
                            Some(self.parse_type_declaration()?)
                        } else {
                            None
                        };

                        match &self.current_token().token_type {
                            TokenType::Variable(var_name) => {
                                let param_name = var_name.clone();
                                self.advance();
                                params.push(Parameter {
                                    name: param_name,
                                    type_decl,
                                    default_value: None,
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

                // Parse return type: method foo(): int
                let return_type = if self.match_token(&TokenType::Colon) {
                    self.advance();
                    Some(self.parse_type_declaration()?)
                } else {
                    None
                };

                // Abstract methods have no body (just semicolon)
                let body = if is_abstract {
                    self.consume(&TokenType::Semicolon, "Expected ';' after abstract method declaration")?;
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

                self.consume(&TokenType::Semicolon, "Expected ';' after property declaration")?;

                properties.push(Property {
                    visibility,
                    is_static,
                    name: prop_name,
                    type_decl,
                    default_value,
                });
            } else {
                return Err(self.error("Expected method or property declaration"));
            }
        }

        self.consume(&TokenType::CloseBrace, "Expected '}' after class body")?;

        Ok(Statement {
            kind: StatementKind::Class {
                name,
                parent,
                interfaces,
                is_abstract: false,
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
            return Ok(Expr {
                kind: ExprKind::Assign {
                    target: Box::new(expr),
                    value: Box::new(value),
                },
                line,
                column,
            });
        }

        Ok(expr)
    }

    fn parse_ternary(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_logical_or()?;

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
                                args.push(self.parse_expression()?);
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
                    // Array access $arr[index]
                    let line = expr.line;
                    let column = expr.column;
                    self.advance();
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
                                args.push(self.parse_expression()?);
                                if !self.match_token(&TokenType::Comma) {
                                    break;
                                }
                                self.advance();
                            }
                        }

                        self.consume(&TokenType::CloseParen, "Expected ')' after method arguments")?;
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
                    } else if let TokenType::Variable(prop_name) = &self.current_token().token_type.clone() {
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
                        // Static method: ClassName::method()
                        let method_name = match &self.current_token().token_type {
                            TokenType::Identifier(name) => {
                                let name = name.clone();
                                self.advance();
                                name
                            }
                            _ => return Err(self.error("Expected method name after '::'")),
                        };

                        // Must be followed by parentheses
                        self.consume(&TokenType::OpenParen, "Expected '(' after static method name")?;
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

                        self.consume(&TokenType::CloseParen, "Expected ')' after static method arguments")?;

                        expr = Expr {
                            kind: ExprKind::StaticMethodCall {
                                class_name,
                                method: method_name,
                                args,
                            },
                            line,
                            column,
                        };
                    }
                }
                _ => break,
            }
        }

        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;

        match &self.current_token().token_type.clone() {
            TokenType::Include | TokenType::IncludeOnce |
            TokenType::Require | TokenType::RequireOnce => {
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
                // Object creation: new ClassName()
                self.advance(); // consume 'new'

                let class_name = match &self.current_token().token_type {
                    TokenType::Identifier(name) => {
                        let name = name.clone();
                        self.advance();
                        name
                    }
                    _ => return Err(self.error("Expected class name after 'new'")),
                };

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

                self.consume(&TokenType::CloseParen, "Expected ')' after constructor arguments")?;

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

                let mut params = Vec::new();
                if !self.match_token(&TokenType::CloseParen) {
                    loop {
                        let type_decl = if self.is_type_keyword() {
                            Some(self.parse_type_declaration()?)
                        } else {
                            None
                        };
                        match &self.current_token().token_type {
                            TokenType::Variable(var_name) => {
                                let param_name = var_name.clone();
                                self.advance();
                                params.push(Parameter {
                                    name: param_name,
                                    type_decl,
                                    default_value: None,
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

                // Parse return type
                let return_type = if self.match_token(&TokenType::Colon) {
                    self.advance();
                    Some(self.parse_type_declaration()?)
                } else {
                    None
                };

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

                let mut params = Vec::new();
                if !self.match_token(&TokenType::CloseParen) {
                    loop {
                        let type_decl = if self.is_type_keyword() {
                            Some(self.parse_type_declaration()?)
                        } else {
                            None
                        };
                        match &self.current_token().token_type {
                            TokenType::Variable(var_name) => {
                                let param_name = var_name.clone();
                                self.advance();
                                params.push(Parameter {
                                    name: param_name,
                                    type_decl,
                                    default_value: None,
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

                // Parse optional return type
                let return_type = if self.match_token(&TokenType::Colon) {
                    self.advance();
                    Some(self.parse_type_declaration()?)
                } else {
                    None
                };

                self.consume(&TokenType::DoubleArrow, "Expected '=>' after arrow function parameters")?;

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

        self.consume(&TokenType::CloseBracket, "Expected ']' after array elements")?;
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
                | TokenType::Identifier(_)  // class name
        )
    }

    /// Parse abstract class declaration
    fn parse_abstract_class_declaration(&mut self) -> Result<Statement, ParseError> {
        let line = self.current_token().line as u32;
        let column = self.current_token().column as u32;
        self.advance(); // consume 'abstract'

        self.consume(&TokenType::Class, "Expected 'class' after 'abstract'")?;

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
            self.advance();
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

            // Parse visibility modifier
            let visibility = match &self.current_token().token_type {
                TokenType::Public => {
                    self.advance();
                    Visibility::Public
                }
                TokenType::Private => {
                    self.advance();
                    Visibility::Private
                }
                TokenType::Protected => {
                    self.advance();
                    Visibility::Protected
                }
                _ => return Err(self.error("Expected visibility modifier (public, private, protected)")),
            };

            // Check for 'static' modifier
            let is_static = if self.match_token(&TokenType::Static) {
                self.advance();
                true
            } else {
                false
            };

            // Check for 'abstract' modifier for methods (can also come after visibility: public abstract function)
            let is_abstract = is_abstract_prefix || if self.match_token(&TokenType::Abstract) {
                self.advance();
                true
            } else {
                false
            };

            // Check for type declaration before variable
            let type_decl = if self.is_type_keyword() {
                Some(self.parse_type_declaration()?)
            } else {
                None
            };

            // Check if it's a method (function keyword) or property ($variable)
            if self.match_token(&TokenType::Function) {
                // Parse method
                self.advance();

                let method_name = match &self.current_token().token_type {
                    TokenType::Identifier(n) => {
                        let name = n.clone();
                        self.advance();
                        name
                    }
                    _ => return Err(self.error("Expected method name")),
                };

                self.consume(&TokenType::OpenParen, "Expected '(' after method name")?;

                let mut params = Vec::new();
                if !self.match_token(&TokenType::CloseParen) {
                    loop {
                        let type_decl = if self.is_type_keyword() {
                            Some(self.parse_type_declaration()?)
                        } else {
                            None
                        };

                        match &self.current_token().token_type {
                            TokenType::Variable(var_name) => {
                                let param_name = var_name.clone();
                                self.advance();
                                params.push(Parameter {
                                    name: param_name,
                                    type_decl,
                                    default_value: None,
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

                // Parse return type
                let return_type = if self.match_token(&TokenType::Colon) {
                    self.advance();
                    Some(self.parse_type_declaration()?)
                } else {
                    None
                };

                // Abstract methods have no body (just semicolon)
                let body = if is_abstract {
                    self.consume(&TokenType::Semicolon, "Expected ';' after abstract method declaration")?;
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

                self.consume(&TokenType::Semicolon, "Expected ';' after property declaration")?;

                properties.push(Property {
                    visibility,
                    is_static,
                    name: prop_name,
                    type_decl,
                    default_value,
                });
            } else {
                return Err(self.error("Expected method or property declaration"));
            }
        }

        self.consume(&TokenType::CloseBrace, "Expected '}' after class body")?;

        Ok(Statement {
            kind: StatementKind::Class {
                name,
                parent,
                interfaces,
                is_abstract: true,
                traits: used_traits,
                properties,
                methods,
            },
            line,
            column,
        })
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

            let mut params = Vec::new();
            if !self.match_token(&TokenType::CloseParen) {
                loop {
                    let type_decl = if self.is_type_keyword() {
                        Some(self.parse_type_declaration()?)
                    } else {
                        None
                    };

                    match &self.current_token().token_type {
                        TokenType::Variable(var_name) => {
                            let param_name = var_name.clone();
                            self.advance();
                            params.push(Parameter {
                                name: param_name,
                                type_decl,
                                default_value: None,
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

            // Parse return type
            let return_type = if self.match_token(&TokenType::Colon) {
                self.advance();
                Some(self.parse_type_declaration()?)
            } else {
                None
            };

            self.consume(&TokenType::Semicolon, "Expected ';' after interface method declaration")?;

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
            // Parse visibility (required)
            let visibility = match &self.current_token().token_type {
                TokenType::Public => {
                    self.advance();
                    Visibility::Public
                }
                TokenType::Private => {
                    self.advance();
                    Visibility::Private
                }
                TokenType::Protected => {
                    self.advance();
                    Visibility::Protected
                }
                _ => return Err(self.error("Expected visibility modifier (public, private, protected)")),
            };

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
                let method_name = if let TokenType::Identifier(name) = &self.current_token().token_type.clone() {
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
                let mut params = Vec::new();
                if !self.match_token(&TokenType::CloseParen) {
                    loop {
                        let type_decl = if self.is_type_keyword() {
                            Some(self.parse_type_declaration()?)
                        } else {
                            None
                        };
                        match &self.current_token().token_type {
                            TokenType::Variable(var_name) => {
                                let param_name = var_name.clone();
                                self.advance();
                                params.push(Parameter {
                                    name: param_name,
                                    type_decl,
                                    default_value: None,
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

                // Parse return type
                let return_type = if self.match_token(&TokenType::Colon) {
                    self.advance();
                    Some(self.parse_type_declaration()?)
                } else {
                    None
                };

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
                        name: prop_name,
                        type_decl,
                        default_value,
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
            let variable = if let TokenType::Variable(name) = &self.current_token().token_type.clone() {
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

            self.consume(&TokenType::CloseParen, "Expected ')' after catch declaration")?;

            // Parse catch body
            self.consume(&TokenType::OpenBrace, "Expected '{' after catch declaration")?;
            let mut body = Vec::new();
            while !self.check(&TokenType::CloseBrace) && !self.is_at_end() {
                body.push(self.parse_statement()?);
            }
            self.consume(&TokenType::CloseBrace, "Expected '}' after catch block")?;

            catches.push(CatchClause { types, variable, body });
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

        self.consume(&TokenType::Semicolon, "Expected ';' after namespace declaration")?;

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
        if let TokenType::Identifier(ident) = &self.current_token().token_type.clone() {
            name.push_str(ident);
            self.advance();
        } else {
            return Err(self.error("Expected namespace name"));
        }

        // Subsequent \Identifier segments
        while self.check(&TokenType::Backslash) {
            self.advance(); // consume '\'
            name.push('\\');
            if let TokenType::Identifier(ident) = &self.current_token().token_type.clone() {
                name.push_str(ident);
                self.advance();
            } else {
                return Err(self.error("Expected identifier after '\\'"));
            }
        }

        Ok(name)
    }
}
