//! Abstract Syntax Tree for AIL Policy DSL

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Binary {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Identifier(String),
    Number(i64),
    String(String),
    Boolean(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    And,
    Or,
    Eq,
    Ne,
    Gt,
    Lt,
    Ge,
    Le,
}

#[derive(Debug, Clone)]
pub struct CompiledRule {
    pub action: String,
    pub resource: String,
    pub effect: Effect,
    pub expr: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Allow,
    Deny,
}

impl Expr {
    pub fn is_boolean(&self) -> bool {
        matches!(self, Expr::Boolean(_))
    }
    
    pub fn is_identifier(&self) -> bool {
        matches!(self, Expr::Identifier(_))
    }
    
    pub fn is_number(&self) -> bool {
        matches!(self, Expr::Number(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expr_types() {
        let ident = Expr::Identifier("actor.authority_level".to_string());
        assert!(ident.is_identifier());
        
        let num = Expr::Number(42);
        assert!(num.is_number());
        
        let boolean = Expr::Boolean(true);
        assert!(boolean.is_boolean());
    }
}