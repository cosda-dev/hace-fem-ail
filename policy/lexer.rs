//! Lexer for AIL Policy DSL

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Ident(String),
    Number(i64),
    Str(String),
    And,
    Or,
    Eq,
    Ne,
    Gt,
    Lt,
    Ge,
    Le,
    LParen,
    RParen,
    Eof,
}

pub struct Lexer<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }
    
    pub fn tokenize(&mut self) -> Vec<Token> {
        let mut tokens = Vec::new();
        
        while self.pos < self.input.len() {
            if let Some(token) = self.next_token() {
                tokens.push(token);
            }
        }
        
        tokens.push(Token::Eof);
        tokens
    }
    
    fn next_token(&mut self) -> Option<Token> {
        self.skip_whitespace();
        
        if self.pos >= self.input.len() {
            return None;
        }
        
        let current_char = self.current_char();
        
        match current_char {
            '(' => {
                self.pos += 1;
                Some(Token::LParen)
            }
            ')' => {
                self.pos += 1;
                Some(Token::RParen)
            }
            '&' if self.peek_char() == Some('&') => {
                self.pos += 2;
                Some(Token::And)
            }
            '|' if self.peek_char() == Some('|') => {
                self.pos += 2;
                Some(Token::Or)
            }
            '=' if self.peek_char() == Some('=') => {
                self.pos += 2;
                Some(Token::Eq)
            }
            '!' if self.peek_char() == Some('=') => {
                self.pos += 2;
                Some(Token::Ne)
            }
            '>' if self.peek_char() == Some('=') => {
                self.pos += 2;
                Some(Token::Ge)
            }
            '>' => {
                self.pos += 1;
                Some(Token::Gt)
            }
            '<' if self.peek_char() == Some('=') => {
                self.pos += 2;
                Some(Token::Le)
            }
            '<' => {
                self.pos += 1;
                Some(Token::Lt)
            }
            '\'' | '"' => {
                let string_token = self.read_string();
                Some(string_token)
            }
            c if c.is_ascii_digit() => {
                let number_token = self.read_number();
                Some(number_token)
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let ident_token = self.read_identifier();
                Some(ident_token)
            }
            _ => {
                self.pos += 1;
                self.next_token()
            }
        }
    }
    
    fn read_identifier(&mut self) -> Token {
        let start = self.pos;
        
        while self.pos < self.input.len() {
            let c = self.current_char();
            if c.is_ascii_alphanumeric() || c == '_' || c == '.' {
                self.pos += 1;
            } else {
                break;
            }
        }
        
        let ident = &self.input[start..self.pos];
        Token::Ident(ident.to_string())
    }
    
    fn read_number(&mut self) -> Token {
        let start = self.pos;
        
        while self.pos < self.input.len() {
            let c = self.current_char();
            if c.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        
        let num_str = &self.input[start..self.pos];
        Token::Number(num_str.parse().unwrap())
    }
    
    fn read_string(&mut self) -> Token {
        let quote_char = self.current_char();
        self.pos += 1;
        
        let start = self.pos;
        
        while self.pos < self.input.len() {
            if self.current_char() == quote_char {
                break;
            }
            self.pos += 1;
        }
        
        let string_content = &self.input[start..self.pos];
        self.pos += 1; // Skip closing quote
        
        Token::Str(string_content.to_string())
    }
    
    fn skip_whitespace(&mut self) {
        while self.pos < self.input.len() {
            let c = self.current_char();
            if c.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }
    
    fn current_char(&self) -> char {
        self.input[self.pos..].chars().next().unwrap()
    }
    
    fn peek_char(&self) -> Option<char> {
        if self.pos + 1 < self.input.len() {
            self.input[self.pos + 1..].chars().next()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_basic() {
        let input = "actor.authority_level >= 5";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();
        
        assert_eq!(tokens, vec![
            Token::Ident("actor.authority_level".to_string()),
            Token::Ge,
            Token::Number(5),
            Token::Eof
        ]);
    }
    
    #[test]
    fn test_tokenize_complex() {
        let input = "actor.authority_level >= 5 && tenant.quota > 0";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize();
        
        assert_eq!(tokens, vec![
            Token::Ident("actor.authority_level".to_string()),
            Token::Ge,
            Token::Number(5),
            Token::And,
            Token::Ident("tenant.quota".to_string()),
            Token::Gt,
            Token::Number(0),
            Token::Eof
        ]);
    }
}