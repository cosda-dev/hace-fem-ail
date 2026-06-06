//! Recursive descent parser for AIL Policy DSL

use super::{ast::{Expr, Op}, lexer::{Lexer, Token}};

pub struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a str) -> Self {
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();
        
        Self {
            tokens,
            pos: 0,
            _marker: std::marker::PhantomData,
        }
    }
    
    pub fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }
    
    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        
        while self.match_token(Token::Or) {
            let right = self.parse_and()?;
            left = Expr::Binary {
                op: Op::Or,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        
        Ok(left)
    }
    
    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_cmp()?;
        
        while self.match_token(Token::And) {
            let right = self.parse_cmp()?;
            left = Expr::Binary {
                op: Op::And,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        
        Ok(left)
    }
    
    fn parse_cmp(&mut self) -> Result<Expr, String> {
        let left = self.parse_value()?;
        
        if let Some(op) = self.match_cmp_op() {
            let right = self.parse_value()?;
            
            return Ok(Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            });
        }
        
        Ok(left)
    }
    
    fn parse_value(&mut self) -> Result<Expr, String> {
        match self.current_token() {
            Token::Ident(ident) => {
                self.consume();
                Ok(Expr::Identifier(ident))
            }
            Token::Number(num) => {
                self.consume();
                Ok(Expr::Number(num))
            }
            Token::Str(s) => {
                self.consume();
                Ok(Expr::String(s))
            }
            Token::LParen => {
                self.consume();
                let expr = self.parse_expr()?;
                self.expect_token(Token::RParen)?;
                Ok(expr)
            }
            _ => Err(format!("Unexpected token: {:?}", self.current_token())),
        }
    }
    
    fn match_token(&mut self, expected: Token) -> bool {
        if self.current_token() == expected {
            self.consume();
            true
        } else {
            false
        }
    }
    
    fn match_cmp_op(&mut self) -> Option<Op> {
        let op = match self.current_token() {
            Token::Eq => Some(Op::Eq),
            Token::Ne => Some(Op::Ne),
            Token::Gt => Some(Op::Gt),
            Token::Lt => Some(Op::Lt),
            Token::Ge => Some(Op::Ge),
            Token::Le => Some(Op::Le),
            _ => None,
        };
        
        if op.is_some() {
            self.consume();
        }
        
        op
    }
    
    fn expect_token(&mut self, expected: Token) -> Result<(), String> {
        if self.current_token() == expected {
            self.consume();
            Ok(())
        } else {
            Err(format!("Expected {:?}, found {:?}", expected, self.current_token()))
        }
    }
    
    fn current_token(&self) -> Token {
        if self.pos < self.tokens.len() {
            self.tokens[self.pos].clone()
        } else {
            Token::Eof
        }
    }
    
    fn consume(&mut self) {
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_comparison() {
        let input = "actor.authority_level >= 5";
        let mut parser = Parser::new(input);
        let expr = parser.parse_expr().unwrap();
        
        let expected = Expr::Binary {
            op: Op::Ge,
            left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
            right: Box::new(Expr::Number(5)),
        };
        
        assert_eq!(expr, expected);
    }
    
    #[test]
    fn test_parse_and_expression() {
        let input = "actor.authority_level >= 5 && tenant.quota > 0";
        let mut parser = Parser::new(input);
        let expr = parser.parse_expr().unwrap();
        
        let expected = Expr::Binary {
            op: Op::And,
            left: Box::new(Expr::Binary {
                op: Op::Ge,
                left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
                right: Box::new(Expr::Number(5)),
            }),
            right: Box::new(Expr::Binary {
                op: Op::Gt,
                left: Box::new(Expr::Identifier("tenant.quota".to_string())),
                right: Box::new(Expr::Number(0)),
            }),
        };
        
        assert_eq!(expr, expected);
    }
    
    #[test]
    fn test_parse_or_expression() {
        let input = "actor.authority_level >= 5 || tenant.quota > 0";
        let mut parser = Parser::new(input);
        let expr = parser.parse_expr().unwrap();
        
        let expected = Expr::Binary {
            op: Op::Or,
            left: Box::new(Expr::Binary {
                op: Op::Ge,
                left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
                right: Box::new(Expr::Number(5)),
            }),
            right: Box::new(Expr::Binary {
                op: Op::Gt,
                left: Box::new(Expr::Identifier("tenant.quota".to_string())),
                right: Box::new(Expr::Number(0)),
            }),
        };
        
        assert_eq!(expr, expected);
    }
    
    #[test]
    fn test_parse_parentheses() {
        let input = "(actor.authority_level >= 5) && (tenant.quota > 0)";
        let mut parser = Parser::new(input);
        let expr = parser.parse_expr().unwrap();
        
        let expected = Expr::Binary {
            op: Op::And,
            left: Box::new(Expr::Binary {
                op: Op::Ge,
                left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
                right: Box::new(Expr::Number(5)),
            }),
            right: Box::new(Expr::Binary {
                op: Op::Gt,
                left: Box::new(Expr::Identifier("tenant.quota".to_string())),
                right: Box::new(Expr::Number(0)),
            }),
        };
        
        assert_eq!(expr, expected);
    }
}