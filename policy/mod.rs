//! AIL Policy DSL module for parsing and evaluating policy conditions

pub mod ast;
pub mod evaluator;
pub mod lexer;
pub mod parser;
pub mod engine;
pub mod proof;
pub mod ledger;
pub mod cogen_streaming;

// Re-export main types for easy access
pub use ast::{CompiledRule, Effect, Expr, Op};
pub use evaluator::{eval, EvalContext};
pub use engine::{PolicyEngine, PolicyRequest};
pub use parser::Parser;
pub use proof::{canonical, feh, verify_decision};
pub use ledger::{hash_context, Ledger, PolicyDecision};

/// Parse a policy condition string into an AST expression
pub fn parse_policy_condition(condition: &str) -> Result<Expr, String> {
    let mut parser = parser::Parser::new(condition);
    parser.parse_expr()
}

/// Evaluate a policy expression with the given context
pub fn evaluate_policy(expr: &Expr, ctx: &EvalContext) -> Result<bool, String> {
    evaluator::eval(expr, ctx)
}

/// Generate FEH (Feature Engine Hash) from a policy condition string
pub fn feh_from_condition(condition: &str) -> Result<String, String> {
    let expr = parse_policy_condition(condition)?;
    Ok(feh(&expr))
}