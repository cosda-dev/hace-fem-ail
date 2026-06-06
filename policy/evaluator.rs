//! Evaluator for AIL Policy DSL with context binding

use super::ast::{Expr, Op};

#[derive(Debug, Clone)]
pub struct EvalContext {
    pub actor_authority: i64,
    pub actor_class: String,
    pub tenant_quota: i64,
}

pub fn eval(expr: &Expr, ctx: &EvalContext) -> Result<bool, String> {
    match expr {
        Expr::Binary { op, left, right } => {
            let left_val = eval(left, ctx)?;
            let right_val = eval(right, ctx)?;
            
            match op {
                Op::And => Ok(left_val && right_val),
                Op::Or => Ok(left_val || right_val),
                _ => compare_values(op, left, right, ctx),
            }
        }
        Expr::Identifier(ident) => {
            let value = resolve_identifier(ident, ctx)?;
            Ok(value != 0)
        }
        Expr::Number(n) => Ok(*n != 0),
        Expr::String(s) => Ok(!s.is_empty()),
        Expr::Boolean(b) => Ok(*b),
    }
}

fn compare_values(
    op: &Op,
    left: &Expr,
    right: &Expr,
    ctx: &EvalContext,
) -> Result<bool, String> {
    let left_val = get_numeric_value(left, ctx)?;
    let right_val = get_numeric_value(right, ctx)?;
    
    let result = match op {
        Op::Eq => left_val == right_val,
        Op::Ne => left_val != right_val,
        Op::Gt => left_val > right_val,
        Op::Lt => left_val < right_val,
        Op::Ge => left_val >= right_val,
        Op::Le => left_val <= right_val,
        _ => return Err("Invalid comparison operator".to_string()),
    };
    
    Ok(result)
}

fn get_numeric_value(expr: &Expr, ctx: &EvalContext) -> Result<i64, String> {
    match expr {
        Expr::Identifier(ident) => resolve_identifier(ident, ctx),
        Expr::Number(n) => Ok(*n),
        Expr::String(s) => Ok(s.len() as i64),
        Expr::Boolean(b) => Ok(if *b { 1 } else { 0 }),
        _ => Err("Cannot convert expression to numeric value".to_string()),
    }
}

fn resolve_identifier(ident: &str, ctx: &EvalContext) -> Result<i64, String> {
    match ident {
        "actor.authority_level" => Ok(ctx.actor_authority),
        "actor.authority" => Ok(ctx.actor_authority),
        "tenant.quota" => Ok(ctx.tenant_quota),
        "quota" => Ok(ctx.tenant_quota),
        _ => Err(format!("Unknown identifier: {}", ident)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eval_comparison() {
        let ctx = EvalContext {
            actor_authority: 6,
            actor_class: "Alliag".to_string(),
            tenant_quota: 10,
        };
        
        let expr = Expr::Binary {
            op: Op::Ge,
            left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
            right: Box::new(Expr::Number(5)),
        };
        
        assert!(eval(&expr, &ctx).unwrap());
    }
    
    #[test]
    fn test_eval_and_expression() {
        let ctx = EvalContext {
            actor_authority: 6,
            actor_class: "Alliag".to_string(),
            tenant_quota: 10,
        };
        
        let expr = Expr::Binary {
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
        
        assert!(eval(&expr, &ctx).unwrap());
    }
    
    #[test]
    fn test_eval_or_expression() {
        let ctx = EvalContext {
            actor_authority: 3,
            actor_class: "Alliag".to_string(),
            tenant_quota: 0,
        };
        
        let expr = Expr::Binary {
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
        
        // Both conditions false, should return false
        assert!(!eval(&expr, &ctx).unwrap());
    }
    
    #[test]
    fn test_eval_string_comparison() {
        let ctx = EvalContext {
            actor_authority: 6,
            actor_class: "Alliag".to_string(),
            tenant_quota: 10,
        };
        
        let expr = Expr::Binary {
            op: Op::Eq,
            left: Box::new(Expr::String("Alliag".to_string())),
            right: Box::new(Expr::String("Alliag".to_string())),
        };
        
        assert!(eval(&expr, &ctx).unwrap());
    }
}