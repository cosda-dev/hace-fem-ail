//! Policy Proof System - FEH (Feature Engine Hash) generation and verification

use super::ast::{Expr, Op};

/// Canonicalize AST expression to deterministic string representation
pub fn canonical(expr: &Expr) -> String {
    match expr {
        Expr::Binary { op, left, right } => {
            format!(
                "({} {} {})",
                canonical(left),
                op_str(op),
                canonical(right)
            )
        }
        Expr::Identifier(s) => format!("id:{}", s),
        Expr::Number(n) => format!("num:{}", n),
        Expr::String(s) => format!("str:{}", s),
        Expr::Boolean(b) => format!("bool:{}", b),
    }
}

/// Convert operator to string representation
fn op_str(op: &Op) -> &'static str {
    match op {
        Op::And => "&&",
        Op::Or => "||",
        Op::Eq => "==",
        Op::Ne => "!=",
        Op::Gt => ">",
        Op::Lt => "<",
        Op::Ge => ">=",
        Op::Le => "<=",
    }
}

/// Generate FEH (Feature Engine Hash) from AST expression using BLAKE3
pub fn feh(expr: &Expr) -> String {
    let canon = canonical(expr);
    blake3::hash(canon.as_bytes()).to_hex().to_string()
}

/// Verify that a decision matches the original rule
pub fn verify_decision(expr: &Expr, expected_feh: &str) -> bool {
    let computed_feh = feh(expr);
    computed_feh == expected_feh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canonical_simple() {
        let expr = Expr::Identifier("actor.authority_level".to_string());
        assert_eq!(canonical(&expr), "id:actor.authority_level");
    }

    #[test]
    fn test_canonical_number() {
        let expr = Expr::Number(5);
        assert_eq!(canonical(&expr), "num:5");
    }

    #[test]
    fn test_canonical_binary() {
        let left = Expr::Identifier("actor.authority_level".to_string());
        let right = Expr::Number(5);
        let expr = Expr::Binary {
            op: Op::Ge,
            left: Box::new(left),
            right: Box::new(right),
        };
        assert_eq!(
            canonical(&expr),
            "(id:actor.authority_level >= num:5)"
        );
    }

    #[test]
    fn test_feh_deterministic() {
        let expr = Expr::Binary {
            op: Op::Ge,
            left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
            right: Box::new(Expr::Number(5)),
        };

        let feh1 = feh(&expr);
        let feh2 = feh(&expr);

        assert_eq!(feh1, feh2);
        assert_eq!(feh1.len(), 64); // BLAKE3 hex length
    }

    #[test]
    fn test_feh_different_expressions() {
        let expr1 = Expr::Binary {
            op: Op::Ge,
            left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
            right: Box::new(Expr::Number(5)),
        };

        let expr2 = Expr::Binary {
            op: Op::Ge,
            left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
            right: Box::new(Expr::Number(10)),
        };

        assert_ne!(feh(&expr1), feh(&expr2));
    }

    #[test]
    fn test_verify_decision() {
        let expr = Expr::Binary {
            op: Op::Ge,
            left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
            right: Box::new(Expr::Number(5)),
        };

        let feh = feh(&expr);
        assert!(verify_decision(&expr, &feh));
    }

    #[test]
    fn test_verify_decision_fails_with_wrong_feh() {
        let expr = Expr::Binary {
            op: Op::Ge,
            left: Box::new(Expr::Identifier("actor.authority_level".to_string())),
            right: Box::new(Expr::Number(5)),
        };

        assert!(!verify_decision(&expr, "invalid_feh"));
    }
}